//! The turn and the step of an Antigravity chat, read from its record for the close of the turn: what the agent wrote in
//! the turn, and what a close already bounced in the step. The record has one step of JSON in each line, each with a
//! `type`; the calls to tools are in the `tool_calls` of a `PLANNER_RESPONSE`, each with a `name` and its `args`. It is
//! read from its end, a line that cannot be read is skipped, and nothing in it is run. The record does not tie a result to
//! its call, so a call counts whether it worked or not.

use crate::bounce_keys::{TAIL_OPEN, keys_of};
use crate::hook_stop_text::HEAD;
use crate::terminal_reader::{self, Order};
use crate::transcript::Span;
use crate::transcript_forms::plug_in_order;
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The tools of the platform that write a file, with the field of their arguments that names it.
const WRITERS: [(&str, &str); 5] = [
    ("write_file", "Path"),
    ("edit_file", "Path"),
    ("write_to_file", "TargetFile"),
    ("replace_file_content", "TargetFile"),
    ("multi_replace_file_content", "TargetFile"),
];
/// The tool that runs a terminal command, and the fields of its arguments with the line and its folder.
const TERMINAL: (&str, &str, &str) = ("run_command", "CommandLine", "Cwd");
/// The tool that calls a tool of a server, and the fields of its arguments with the server, the tool and what it gets.
const SERVER_CALL: (&str, &str, &str, &str) =
    ("call_mcp_tool", "ServerName", "ToolName", "Arguments");

/// The words that a line has to hold to matter when it is not of the turn.
const NEEDLES: [&str; 4] = ["USER_INPUT", "CHECKPOINT", "kioku", TAIL_OPEN];

/// Where a step of the record leaves the reading.
enum Flow {
    Next,
    /// The step begins before this line: nothing older counts.
    Done,
    /// An order that moves the ladder was given in the turn: there is nothing to bounce.
    Moved,
}

struct Scan<'a> {
    dir: Option<&'a Path>,
    env: &'a dyn Fn(&str) -> Option<String>,
    in_turn: bool,
    took: bool,
    span: Span,
}

/// Reads the record at `path` from its end: the turn, which is what follows the last message of the person, and the step,
/// which goes back to the last order that moved the ladder, the last `kioku take` or the last summary. `dir` is the
/// folder of the call, for a command or a file that does not say its own, and `env` gives the variables of the
/// environment. `None` when the record cannot be read or an order that moves the ladder was given in the turn.
pub(crate) fn read_turn(
    path: &Path,
    dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<Span> {
    let mut scan = Scan {
        dir,
        env,
        in_turn: true,
        took: false,
        span: Span::default(),
    };
    for line in LinesFromEnd::open(path)? {
        match scan.line(&line) {
            Flow::Next => {}
            Flow::Done => break,
            Flow::Moved => return None,
        }
    }
    Some(scan.span)
}

fn holds(line: &[u8], word: &str) -> bool {
    line.windows(word.len())
        .any(|window| window == word.as_bytes())
}

impl Scan<'_> {
    fn line(&mut self, bytes: &[u8]) -> Flow {
        if !self.in_turn && !NEEDLES.iter().any(|word| holds(bytes, word)) {
            return Flow::Next;
        }
        let Ok(Value::Object(step)) = serde_json::from_slice::<Value>(bytes) else {
            return Flow::Next;
        };
        match step.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") if is_message(&step) => {
                let was_in_turn = std::mem::replace(&mut self.in_turn, false);
                if was_in_turn && self.took {
                    Flow::Done
                } else {
                    Flow::Next
                }
            }
            Some("CHECKPOINT") => Flow::Done,
            Some("SYSTEM_MESSAGE" | "EPHEMERAL_MESSAGE") => {
                self.note_notice(&step);
                Flow::Next
            }
            Some("PLANNER_RESPONSE") => self.calls(&step),
            _ => Flow::Next,
        }
    }

    /// What a close of the turn said, which the platform keeps in the record as a message of the system.
    fn note_notice(&mut self, step: &Map<String, Value>) {
        if self.took {
            return;
        }
        if let Some(text) = step.get("content").and_then(Value::as_str) {
            self.span.bounced.extend(notice_keys(text));
        }
    }

    fn calls(&mut self, step: &Map<String, Value>) -> Flow {
        let Some(calls) = step.get("tool_calls").and_then(Value::as_array) else {
            return Flow::Next;
        };
        for call in calls {
            let name = call.get("name").and_then(Value::as_str).unwrap_or_default();
            let Some(args) = call.get("args").and_then(Value::as_object) else {
                continue;
            };
            let flow = self.call(name, args);
            if !matches!(flow, Flow::Next) {
                return flow;
            }
        }
        Flow::Next
    }

    fn call(&mut self, name: &str, args: &Map<String, Value>) -> Flow {
        if name == SERVER_CALL.0 {
            return server_order(args).map_or(Flow::Next, |order| self.order(order));
        }
        if let Some((_, field)) = WRITERS.iter().find(|(tool, _)| *tool == name) {
            if self.in_turn {
                self.write(args.get(*field));
            }
            return Flow::Next;
        }
        if name != TERMINAL.0 {
            return Flow::Next;
        }
        let command = args
            .get(TERMINAL.1)
            .and_then(Value::as_str)
            .unwrap_or_default();
        let folder = absolute(args.get(TERMINAL.2)).or_else(|| self.dir.map(Path::to_path_buf));
        let reading = terminal_reader::read(command, folder, self.env);
        if reading.moves {
            return self.order(Order::Moves);
        }
        if reading.takes {
            return self.order(Order::Takes);
        }
        if self.in_turn {
            self.span.writes.extend(reading.writes);
            self.span.commits.extend(reading.commits);
        }
        Flow::Next
    }

    /// An order of Kioku that was given: in the turn it covers the notice or opens a new step, and before the turn it
    /// is where the step began.
    fn order(&mut self, order: Order) -> Flow {
        match (order, self.in_turn) {
            (Order::Moves, true) => Flow::Moved,
            (Order::Moves | Order::Takes, false) => Flow::Done,
            (Order::Takes, true) => {
                self.took = true;
                Flow::Next
            }
            (Order::Other, _) => Flow::Next,
        }
    }

    fn write(&mut self, given: Option<&Value>) {
        let Some(given) = given.and_then(Value::as_str) else {
            return;
        };
        let path = Path::new(given);
        let full = if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(dir) = self.dir {
            dir.join(path)
        } else {
            return;
        };
        self.span.writes.push(terminal_reader::clean(&full));
    }
}

/// Whether a step of the person is a message: its content is a text that is not blank.
fn is_message(step: &Map<String, Value>) -> bool {
    step.get("content")
        .and_then(Value::as_str)
        .is_some_and(|text| !text.trim().is_empty())
}

/// A text that is an absolute path.
fn absolute(value: Option<&Value>) -> Option<PathBuf> {
    value
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// The order of Kioku that a call to a tool of a server holds, read as the plug-in of Claude Code is read: the server
/// and the tool make its name, and what the tool gets is a text of JSON or an object.
fn server_order(args: &Map<String, Value>) -> Option<Order> {
    let server = args.get(SERVER_CALL.1)?.as_str()?;
    let tool = args.get(SERVER_CALL.2)?.as_str()?;
    let input = match args.get(SERVER_CALL.3) {
        Some(Value::String(text)) => serde_json::from_str::<Value>(text).ok(),
        other => other.cloned(),
    };
    plug_in_order(&format!("mcp__{server}__{tool}"), input.as_ref())
}

/// The keys of a notice of a close inside a message of the system, which the platform may wrap in words of its own:
/// only a text with the head of the notice counts, and its tail is read up to the parenthesis that closes it.
fn notice_keys(text: &str) -> Vec<String> {
    let Some(start) = text.find(HEAD) else {
        return Vec::new();
    };
    let notice = &text[start..];
    let Some(open) = notice.rfind(TAIL_OPEN) else {
        return Vec::new();
    };
    let Some(close) = notice[open..].find(')') else {
        return Vec::new();
    };
    keys_of(&notice[..open.saturating_add(close).saturating_add(1)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounce_keys::{commit_key, tail};
    use serde_json::json;

    const HERE: &str = "/work/app";

    fn person(text: &str) -> Value {
        json!({"step_index": 1, "source": "USER_EXPLICIT", "type": "USER_INPUT", "status": "DONE", "content": text})
    }

    fn calls(list: &[Value]) -> Value {
        json!({"step_index": 2, "source": "MODEL", "type": "PLANNER_RESPONSE", "status": "DONE", "tool_calls": list})
    }

    fn tool(name: &str, args: &Value) -> Value {
        calls(&[json!({"name": name, "args": args})])
    }

    fn command(line: &str) -> Value {
        tool(
            "run_command",
            &json!({"CommandLine": line, "Cwd": HERE, "WaitMsBeforeAsync": 500}),
        )
    }

    fn server(name: &str, tool_name: &str, arguments: &str) -> Value {
        tool(
            "call_mcp_tool",
            &json!({"ServerName": name, "ToolName": tool_name, "Arguments": arguments}),
        )
    }

    fn message(kind: &str, text: &str) -> Value {
        json!({"step_index": 3, "source": "SYSTEM_SDK", "type": kind, "status": "DONE", "content": text})
    }

    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn read(name: &str, steps: &[Value]) -> Option<Span> {
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "kioku-agy-turn-{name}-{}-{count}.jsonl",
            std::process::id()
        ));
        let text: Vec<String> = steps.iter().map(Value::to_string).collect();
        std::fs::write(&path, text.join("\n")).expect("a record");
        let span = read_turn(&path, Some(Path::new(HERE)), &|_| None);
        std::fs::remove_file(&path).ok();
        span
    }

    /// The paths, newest first, as the record is read from its end.
    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().rev().map(PathBuf::from).collect()
    }

    // each tool that writes a file gives its path (newest first), from the field that names it; a relative path is taken
    // from the folder of the call; a call of another tool, or with no text in its field, writes nothing.
    #[test]
    fn the_tools_that_write_give_their_paths() {
        let span = read(
            "writes",
            &[
                person("build it"),
                tool(
                    "write_file",
                    &json!({"Path": "/work/app/a.rs", "Content": "x"}),
                ),
                tool(
                    "edit_file",
                    &json!({"Path": "b.rs", "Target": "x", "Replacement": "y"}),
                ),
                tool(
                    "write_to_file",
                    &json!({"TargetFile": "/work/app/c.rs", "CodeContent": "x"}),
                ),
                tool(
                    "replace_file_content",
                    &json!({"TargetFile": "/work/app/d.rs"}),
                ),
                tool(
                    "multi_replace_file_content",
                    &json!({"TargetFile": "/work/app/e.rs"}),
                ),
                tool("read_file", &json!({"Path": "/work/app/f.rs"})),
                tool("write_file", &json!({"Path": 5})),
                tool("view_file", &json!({"AbsolutePath": "/work/app/g.rs"})),
            ],
        )
        .expect("a span");
        assert_eq!(
            span.writes,
            paths(&[
                "/work/app/a.rs",
                "/work/app/b.rs",
                "/work/app/c.rs",
                "/work/app/d.rs",
                "/work/app/e.rs"
            ])
        );
        assert!(span.commits.is_empty());
    }

    // a commit in a terminal command is a commit in its folder, or in the folder of the call when it gives none; and a
    // file that a command writes counts as a write.
    #[test]
    fn a_command_gives_its_commits_and_its_writes() {
        let span = read(
            "commits",
            &[
                person("commit it"),
                command("git commit -m 'gate'"),
                tool(
                    "run_command",
                    &json!({"CommandLine": "git commit -am x", "Cwd": "/work/other"}),
                ),
                tool(
                    "run_command",
                    &json!({"CommandLine": "echo x > notes.md", "Cwd": null}),
                ),
            ],
        )
        .expect("a span");
        assert_eq!(span.commits, paths(&["/work/app", "/work/other"]));
        assert_eq!(span.writes, paths(&["/work/app/notes.md"]));
    }

    // what was written before the last message of the person is not of the turn.
    #[test]
    fn only_the_turn_counts() {
        let span = read(
            "turn",
            &[
                person("first"),
                tool("write_file", &json!({"Path": "/work/app/old.rs"})),
                command("git commit -m old"),
                person("second"),
                tool("write_file", &json!({"Path": "/work/app/new.rs"})),
                person("   "),
            ],
        )
        .expect("a span");
        assert_eq!(span.writes, paths(&["/work/app/new.rs"]));
        assert!(span.commits.is_empty());
    }

    // an order of Kioku that moves the ladder in the turn, from the terminal or from a tool of a server of Kioku, leaves
    // nothing to bounce; an order that reads, and a tool of the same name on another server, do not.
    #[test]
    fn an_order_that_moves_the_ladder_in_the_turn_covers_it() {
        let work = |order: Value| {
            vec![
                person("build it"),
                tool("write_file", &json!({"Path": "/work/app/a.rs"})),
                tool("write_file", &json!({"Path": "/work/app/b.rs"})),
                order,
            ]
        };
        for (name, order) in [
            (
                "save",
                command("kioku save --drawer app --kind lesson 'T' 'B'"),
            ),
            ("note", command("cd /work/app && kioku note app-1 'done'")),
            (
                "mcp-save",
                server("kioku", "memory_save", "{\"title\": \"T\"}"),
            ),
            ("mcp-other", server("kioku-test", "memory_supersede", "{}")),
            (
                "generic",
                server(
                    "kioku",
                    "memory_command",
                    "{\"words\": [\"edit\", \"app-1\"]}",
                ),
            ),
        ] {
            assert_eq!(read(name, &work(order)), None, "{name}");
        }
        for (name, order) in [
            ("search", command("kioku search gate")),
            (
                "mcp-search",
                server("kioku", "memory_search", "{\"words\": \"gate\"}"),
            ),
            ("elsewhere", server("navegador", "memory_save", "{}")),
            ("echo", command("echo kioku save")),
            (
                "bad-arguments",
                server("kioku", "memory_command", "not json"),
            ),
        ] {
            let span = read(name, &work(order)).expect("a span");
            assert_eq!(span.writes.len(), 2, "{name}");
        }
    }

    // the step begins at the last order that moved the ladder, the last take or the last summary: the notices of the
    // closes after it are kept, wrapped or not, and the ones before it are not; a message without the head of the notice
    // is not a notice.
    #[test]
    fn the_notices_of_the_step_are_kept() {
        let key = commit_key("app");
        let notice = format!(
            "{HEAD}you made a commit in drawer app. Note it.{}",
            tail(std::slice::from_ref(&key))
        );
        let wrapped = format!(
            "The following is a <SYSTEM_MESSAGE> not sent by the user.\n{notice}\n</SYSTEM_MESSAGE>"
        );
        let other = commit_key("forge");
        let old = format!("{HEAD}x{}", tail(std::slice::from_ref(&other)));
        for (name, before) in [
            (
                "save",
                command("kioku save --drawer app --kind lesson 'T' 'B'"),
            ),
            ("take", command("kioku take app-1")),
            ("summary", message("CHECKPOINT", "# Resuming")),
        ] {
            let span = read(
                name,
                &[
                    message("SYSTEM_MESSAGE", &old),
                    before,
                    person("first"),
                    message("SYSTEM_MESSAGE", &wrapped),
                    message(
                        "EPHEMERAL_MESSAGE",
                        &format!("x{}", tail(std::slice::from_ref(&other))),
                    ),
                    person("second"),
                    command("git commit -m x"),
                ],
            )
            .expect("a span");
            assert_eq!(span.bounced.iter().collect::<Vec<_>>(), [&key], "{name}");
            assert_eq!(span.commits, paths(&[HERE]), "{name}");
        }
    }

    // a take in the turn opens a new step: what the closes said before it is not kept, and what was written is.
    #[test]
    fn a_take_in_the_turn_opens_a_new_step() {
        let notice = format!("{HEAD}x{}", tail(&[commit_key("app")]));
        let span = read(
            "take-in-turn",
            &[
                message("SYSTEM_MESSAGE", &notice),
                person("go"),
                command("kioku take app-2"),
                command("git commit -m x"),
            ],
        )
        .expect("a span");
        assert!(span.bounced.is_empty());
        assert_eq!(span.commits, paths(&[HERE]));
    }

    // a record that cannot be read is no span; lines that are not steps are skipped.
    #[test]
    fn what_cannot_be_read_is_skipped_or_nothing() {
        assert_eq!(
            read_turn(Path::new("/nonexistent/record.jsonl"), None, &|_| None),
            None
        );
        let path =
            std::env::temp_dir().join(format!("kioku-agy-turn-noise-{}", std::process::id()));
        let good = tool("write_file", &json!({"Path": "/work/app/a.rs"}));
        std::fs::write(
            &path,
            format!(
                "not json\n[]\n{good}\n{{\"type\":\n\"x\"\n{}",
                json!({"type": "PLANNER_RESPONSE", "tool_calls": 5})
            ),
        )
        .expect("a record");
        let span = read_turn(&path, None, &|_| None).expect("a span");
        assert_eq!(span.writes, paths(&["/work/app/a.rs"]));
        std::fs::remove_file(&path).ok();
    }
}
