//! The turn and the step of a conversation, read from its record: what the agent wrote in the turn, and what a close
//! of the turn already bounced in the step. The record is a file of lines of JSON that the platform writes as the
//! session goes; it is read from its end, a line that cannot be read is skipped, and nothing in it is run.

use crate::bounce_keys::keys_of;
use crate::terminal_reader::{self, Order};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::transcript_forms::{flag, is_person, kind, plug_in_order, worth_reading};
use crate::transcript_lines::LinesFromEnd;

/// What the record says about the step, up to the close of the turn.
#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct Span {
    /// The files written in the turn, as clean absolute paths.
    pub(crate) writes: Vec<PathBuf>,
    /// The folders where a commit was made in the turn.
    pub(crate) commits: Vec<PathBuf>,
    /// The keys that the closes of the step already bounced.
    pub(crate) bounced: BTreeSet<String>,
}

/// Where a line of the record leaves the reading.
enum Flow {
    Next,
    /// The step begins before this line: nothing older counts.
    Done,
    /// An order that moves the ladder was given in the turn: there is nothing to bounce.
    Moved,
}

/// The tools of the platform that write a file, with the field of their input that names it.
const WRITERS: [(&str, &str); 4] = [
    ("Write", "file_path"),
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

struct Scan<'a> {
    dir: Option<&'a Path>,
    env: &'a dyn Fn(&str) -> Option<String>,
    in_turn: bool,
    took: bool,
    failed: HashSet<String>,
    span: Span,
}

/// Reads the record at `path` from its end: the turn, which is what follows the last line of the person, and the step,
/// which goes back to the last order that moved the ladder, the last `kioku take` or the last compact. `dir` is the
/// folder of the call, for the lines that do not say theirs, and `env` gives the variables of the environment. `None`
/// when the record cannot be read or an order that moves the ladder was given in the turn.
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
        if !self.in_turn && !worth_reading(bytes) {
            return Flow::Next;
        }
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(bytes) else {
            return Flow::Next;
        };
        if is_person(&object) {
            let was_in_turn = std::mem::replace(&mut self.in_turn, false);
            return if was_in_turn && self.took {
                Flow::Done
            } else {
                Flow::Next
            };
        }
        match kind(&object) {
            Some("system")
                if object.get("subtype").and_then(Value::as_str) == Some("compact_boundary") =>
            {
                Flow::Done
            }
            Some("user") => {
                self.note_failures(&object);
                Flow::Next
            }
            Some("attachment") => {
                self.note_notice(&object);
                Flow::Next
            }
            Some("assistant") if !flag(&object, "isSidechain") => self.calls(&object),
            _ => Flow::Next,
        }
    }

    /// The results that say they failed: the lines that hold their calls come before them in the record, and are read
    /// after them.
    fn note_failures(&mut self, object: &Map<String, Value>) {
        let Some(blocks) = object
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
        else {
            return;
        };
        for block in blocks {
            let failed = block.get("is_error") == Some(&Value::Bool(true));
            if failed
                && block.get("type").and_then(Value::as_str) == Some("tool_result")
                && let Some(id) = block.get("tool_use_id").and_then(Value::as_str)
            {
                self.failed.insert(id.to_owned());
            }
        }
    }

    /// What a close of the turn said, which the platform keeps in the record as an attachment of its own event.
    fn note_notice(&mut self, object: &Map<String, Value>) {
        if self.took {
            return;
        }
        let Some(attachment) = object.get("attachment").and_then(Value::as_object) else {
            return;
        };
        let ours = attachment.get("type").and_then(Value::as_str)
            == Some("hook_additional_context")
            && attachment.get("hookEvent").and_then(Value::as_str) == Some("Stop");
        if !ours {
            return;
        }
        let texts: Vec<&str> = match attachment.get("content") {
            Some(Value::String(text)) => vec![text.as_str()],
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        for text in texts {
            self.span.bounced.extend(keys_of(text));
        }
    }

    fn calls(&mut self, object: &Map<String, Value>) -> Flow {
        let line_dir = object
            .get("cwd")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| self.dir.map(Path::to_path_buf));
        let Some(blocks) = object
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
        else {
            return Flow::Next;
        };
        for block in blocks {
            if block.get("type").and_then(Value::as_str) != Some("tool_use") {
                continue;
            }
            let flow = self.call(block, line_dir.as_deref());
            if !matches!(flow, Flow::Next) {
                return flow;
            }
        }
        Flow::Next
    }

    fn call(&mut self, block: &Value, line_dir: Option<&Path>) -> Flow {
        let name = block
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let id = block.get("id").and_then(Value::as_str).unwrap_or_default();
        let failed = self.failed.contains(id);
        let input = block.get("input");
        if let Some(order) = plug_in_order(name, input) {
            return if failed {
                Flow::Next
            } else {
                self.order(order)
            };
        }
        if let Some((_, field)) = WRITERS.iter().find(|(tool, _)| *tool == name) {
            if self.in_turn && !failed {
                self.write(input, field, line_dir);
            }
            return Flow::Next;
        }
        if name != "Bash" {
            return Flow::Next;
        }
        let command = input
            .and_then(|i| i.get("command"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let reading = terminal_reader::read(command, line_dir.map(Path::to_path_buf), self.env);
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

    fn write(&mut self, input: Option<&Value>, field: &str, line_dir: Option<&Path>) {
        let Some(given) = input.and_then(|i| i.get(field)).and_then(Value::as_str) else {
            return;
        };
        let path = Path::new(given);
        let full = if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(dir) = line_dir {
            dir.join(path)
        } else {
            return;
        };
        self.span.writes.push(terminal_reader::clean(&full));
    }
}
