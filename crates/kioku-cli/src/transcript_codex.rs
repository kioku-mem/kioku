//! The turn and the step of a conversation of Codex, read from its record: the file of lines of JSON that Codex keeps for
//! each session. Each line has a `type` and a `payload`: a message of the person or of the agent, a call of a tool and
//! its output, or the mark of a compact. What the agent wrote in the turn comes from the patches it applied and from the
//! commands it ran, read by the same reader of commands as the record of Claude Code; an order of Kioku comes from a
//! command or from a tool of the server `kioku`. The record is read from its end, a line that cannot be read is skipped,
//! and nothing in it is run.

mod items;

use crate::bounce_keys::keys_of;
use crate::terminal_reader::{self, Order};
use crate::transcript::Span;
use crate::transcript_forms::plug_in_order;
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) use items::person_texts;
use items::{command_of, failed, notices, output_text, patched};

/// The kind of line that holds a message or a call.
const ITEM: &str = "response_item";
/// The kind of line that marks a compact.
const COMPACTED: &str = "compacted";
/// The tool that applies a patch.
const PATCH: &str = "apply_patch";
/// The words that make a line worth parsing when it is not of the turn.
const NEEDLES: [&str; 5] = [
    "\"compacted\"",
    "kioku",
    "exited with code",
    "Exit code",
    "(bounce: ",
];

/// Where a line of the record leaves the reading.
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
    failed: HashSet<String>,
    span: Span,
}

/// Reads the record of Codex at `path` from its end: the turn, which is what follows the last message of the person, and
/// the step, which goes back to the last order that moved the ladder, the last `kioku take` or the last compact. `dir` is
/// the folder of the call, for the calls that do not say theirs, and `env` gives the variables of the environment.
/// `None` when the record cannot be read or an order that moves the ladder was given in the turn.
pub(crate) fn read_span(
    path: &Path,
    dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<Span> {
    let mut scan = Scan {
        dir,
        env,
        in_turn: true,
        took: false,
        failed: HashSet::new(),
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

impl Scan<'_> {
    fn line(&mut self, bytes: &[u8]) -> Flow {
        let worth = |needle: &&str| bytes.windows(needle.len()).any(|w| w == needle.as_bytes());
        if !self.in_turn && !NEEDLES.iter().any(worth) {
            return Flow::Next;
        }
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(bytes) else {
            return Flow::Next;
        };
        match object.get("type").and_then(Value::as_str) {
            Some(COMPACTED) => return Flow::Done,
            Some(ITEM) => {}
            _ => return Flow::Next,
        }
        let Some(payload) = object.get("payload").and_then(Value::as_object) else {
            return Flow::Next;
        };
        if !person_texts(payload).is_empty() {
            let was_in_turn = std::mem::replace(&mut self.in_turn, false);
            return if was_in_turn && self.took {
                Flow::Done
            } else {
                Flow::Next
            };
        }
        match payload.get("type").and_then(Value::as_str) {
            Some("message") => self.note_notice(payload),
            Some("function_call_output" | "custom_tool_call_output") => {
                if failed(&output_text(payload.get("output")))
                    && let Some(id) = payload.get("call_id").and_then(Value::as_str)
                {
                    self.failed.insert(id.to_owned());
                }
                Flow::Next
            }
            Some("function_call" | "custom_tool_call") => self.call(payload),
            _ => Flow::Next,
        }
    }

    /// What a close of the turn said, when Codex keeps it in the record as a message.
    fn note_notice(&mut self, payload: &Map<String, Value>) -> Flow {
        if !self.took {
            for text in notices(payload) {
                self.span.bounced.extend(keys_of(text));
            }
        }
        Flow::Next
    }

    fn call(&mut self, payload: &Map<String, Value>) -> Flow {
        let text = |name: &str| {
            payload
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let failed = self.failed.contains(text("call_id"));
        let name = text("name");
        // A call of a function gives its input as a text of JSON; a custom call gives it as it is.
        let args = match payload.get("arguments").and_then(Value::as_str) {
            Some(json) => serde_json::from_str(json).unwrap_or(Value::Null),
            None => payload.get("input").cloned().unwrap_or(Value::Null),
        };
        let full = format!("{}{name}", text("namespace"));
        if let Some(order) = plug_in_order(&full, Some(&args)) {
            return if failed {
                Flow::Next
            } else {
                self.order(order)
            };
        }
        let dir = args
            .get("workdir")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| self.dir.map(Path::to_path_buf));
        if name == PATCH {
            let patch = args
                .as_str()
                .or_else(|| args.get("input").and_then(Value::as_str));
            if self.in_turn && !failed {
                self.span
                    .writes
                    .extend(patched(patch.unwrap_or_default(), dir.as_deref()));
            }
            return Flow::Next;
        }
        let Some(command) = command_of(name, &args) else {
            return Flow::Next;
        };
        let reading = terminal_reader::read(&command, dir, self.env);
        if !failed {
            if reading.moves {
                return self.order(Order::Moves);
            }
            if reading.takes {
                return self.order(Order::Takes);
            }
        }
        if self.in_turn {
            self.span.writes.extend(reading.writes);
            self.span.commits.extend(reading.commits);
        }
        Flow::Next
    }

    /// An order of Kioku that was given: in the turn it covers the notice or opens a new step, and before the turn it is
    /// where the step began.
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounce_keys::TAIL_OPEN;
    use serde_json::json;

    fn item(payload: &Value) -> Value {
        json!({"timestamp": "2026-12-20T10:00:00.000Z", "type": ITEM, "payload": payload})
    }

    fn person(text: &str) -> Value {
        item(
            &json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]}),
        )
    }

    fn assistant(text: &str) -> Value {
        item(
            &json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": text}]}),
        )
    }

    fn run(id: &str, cmd: &str) -> Value {
        let args = json!({"cmd": cmd, "workdir": "/w"}).to_string();
        item(
            &json!({"type": "function_call", "name": "exec_command", "arguments": args, "call_id": id}),
        )
    }

    fn ended(id: &str, code: u32) -> Value {
        let output = format!(
            "Chunk ID: 1\nWall time: 0.1 seconds\nProcess exited with code {code}\nOutput:\n"
        );
        item(&json!({"type": "function_call_output", "call_id": id, "output": output}))
    }

    fn patch(id: &str, files: &[&str]) -> Value {
        let mut input = String::from("*** Begin Patch\n");
        for file in files {
            input.push_str(&["*** Update File: ", file, "\n@@\n-a\n+b\n"].concat());
        }
        input.push_str("*** End Patch\n");
        item(
            &json!({"type": "custom_tool_call", "status": "completed", "call_id": id, "name": PATCH, "input": input}),
        )
    }

    fn kioku(id: &str, tool: &str) -> Value {
        item(
            &json!({"type": "function_call", "namespace": "mcp__kioku__", "name": tool, "arguments": "{}", "call_id": id}),
        )
    }

    fn span_of(name: &str, lines: &[Value]) -> Option<Span> {
        let path = std::env::temp_dir().join(format!(
            "kioku-codex-span-{}-{name}.jsonl",
            std::process::id()
        ));
        let text: String = lines.iter().map(|line| line.to_string() + "\n").collect();
        std::fs::write(&path, text).expect("a record");
        let span = read_span(&path, Some(Path::new("/w")), &|_| None);
        std::fs::remove_file(&path).ok();
        span
    }

    // the files of the patches and of the commands of the turn are what was written; a patch that failed wrote nothing,
    // while a command that failed may have written before it failed, as in the record of Claude Code; and what was written
    // before the last message of the person is not of the turn.
    #[test]
    fn the_turn_has_the_patches_and_the_commands() {
        let span = span_of(
            "turn",
            &[
                person("first"),
                patch("p0", &["old.txt"]),
                assistant("done"),
                person("now the notes"),
                patch("p1", &["a.txt", "/abs/b.txt"]),
                item(&json!({"type": "custom_tool_call_output", "call_id": "p1", "output": "Exit code: 0\nOutput:\nSuccess."})),
                patch("p2", &["broken.txt"]),
                item(&json!({"type": "custom_tool_call_output", "call_id": "p2", "output": "Exit code: 1\nOutput:\nbad patch"})),
                run("c1", "printf x > notes.txt"),
                ended("c1", 0),
                run("c2", "printf y > half.txt"),
                ended("c2", 1),
                assistant("done"),
            ],
        )
        .expect("a span");
        let names: Vec<PathBuf> = ["/w/a.txt", "/abs/b.txt", "/w/notes.txt", "/w/half.txt"]
            .iter()
            .map(PathBuf::from)
            .collect();
        for name in &names {
            assert!(span.writes.contains(name), "{name:?} in {:?}", span.writes);
        }
        assert_eq!(span.writes.len(), 4, "{:?}", span.writes);
    }

    // an order of the server kioku that moves the ladder in the turn leaves nothing to bounce, and one before the turn is
    // where the step began; a compact is a beginning too.
    #[test]
    fn an_order_of_kioku_in_the_turn_leaves_nothing_to_bounce() {
        let moved = span_of(
            "moved",
            &[
                person("go"),
                patch("p1", &["a.txt"]),
                kioku("k1", "memory_save"),
            ],
        );
        assert_eq!(moved, None);
        let failed = span_of(
            "failed",
            &[
                person("go"),
                kioku("k1", "memory_save"),
                item(&json!({"type": "function_call_output", "call_id": "k1", "output": "Exit code: 1"})),
                patch("p1", &["a.txt"]),
            ],
        )
        .expect("a span");
        assert_eq!(failed.writes.len(), 1);
        let before = span_of(
            "before",
            &[
                json!({"type": COMPACTED, "payload": {"message": ""}}),
                person("go"),
                kioku("k1", "memory_save"),
                person("next"),
                patch("p1", &["a.txt"]),
            ],
        )
        .expect("a span");
        assert_eq!(before.writes, vec![PathBuf::from("/w/a.txt")]);
    }

    // a notice that a close of the turn left as a message is not a message of the person, and its keys are kept.
    #[test]
    fn a_notice_in_the_record_is_kept_and_is_not_the_person() {
        let key = "ab".repeat(8);
        let notice = format!("Kioku: you wrote work.{TAIL_OPEN}{key})");
        let span = span_of(
            "notice",
            &[
                person("go"),
                patch("p1", &["a.txt"]),
                person(&notice),
                patch("p2", &["b.txt"]),
            ],
        )
        .expect("a span");
        assert_eq!(span.bounced.iter().collect::<Vec<_>>(), vec![&key]);
        assert_eq!(span.writes.len(), 2, "{:?}", span.writes);
    }

    // the texts of the person are the blocks that Codex marks as the user's, or, with no mark, those that are not a
    // context of the harness nor the instructions of AGENTS.md.
    #[test]
    fn the_texts_of_the_person_leave_out_the_harness() {
        let marked = json!({"type": "message", "role": "user",
            "content": [{"type": "input_text", "text": "<environment_context>x"}, {"type": "input_text", "text": "hello"}, {"type": "input_text", "text": "a hook"}],
            "internal_chat_message_metadata_passthrough": {"content_item_metadata": [
                {"provenance": {"type": "harness", "hook": false}}, {"provenance": {"type": "user"}}, {"provenance": {"type": "harness", "hook": true}}]}});
        let object = marked.as_object().cloned().unwrap_or_default();
        assert_eq!(person_texts(&object), vec!["hello"]);
        let plain = json!({"type": "message", "role": "user", "content": [
            {"type": "input_text", "text": "# AGENTS.md instructions for /w"}, {"type": "input_text", "text": "<turn_aborted>"},
            {"type": "input_text", "text": "  "}, {"type": "input_text", "text": "fix it"}]});
        let object = plain.as_object().cloned().unwrap_or_default();
        assert_eq!(person_texts(&object), vec!["fix it"]);
        let developer = json!({"type": "message", "role": "developer", "content": [{"type": "input_text", "text": "hi"}]});
        let object = developer.as_object().cloned().unwrap_or_default();
        assert!(person_texts(&object).is_empty());
    }

    // the status of an output is the first one it says: 0 is a call that worked, any other number or a hook that stopped
    // it is a call that failed, and an output with no status did not fail.
    #[test]
    fn the_status_of_an_output_is_the_first_it_says() {
        assert!(!failed("Process exited with code 0\nOutput:\nExit code: 3"));
        assert!(failed("Chunk ID: 1\nProcess exited with code 2\n"));
        assert!(failed("Exit code: 1\nWall time: 0 seconds"));
        assert!(failed("Command blocked by PreToolUse hook: no"));
        assert!(!failed("Wall time: 0.1 seconds\nOutput:\nok"));
        assert!(!failed("Process running with session ID 7"));
    }

    // a list of words that starts a shell with -c gives its script, and any other list its words joined.
    #[test]
    fn the_command_of_a_list_is_the_script_of_its_shell() {
        let shell = json!({"command": ["bash", "-lc", "printf a > b"]});
        assert_eq!(command_of("shell", &shell).as_deref(), Some("printf a > b"));
        let words = json!({"command": ["touch", "x"]});
        assert_eq!(command_of("shell", &words).as_deref(), Some("touch x"));
        assert_eq!(command_of("view_image", &shell), None);
    }
}
