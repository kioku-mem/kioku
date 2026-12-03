//! The record of the conversation, read from its end for the watch: the messages of the owner of the house since the last
//! thing that was saved, and where the look back stopped.

use super::figures::{HOOK_KIND, WATCH_EVENTS, WATCH_LINE, WATCH_REACH, WATCH_REST};
use super::tail::parse;
use super::watch::START;
use super::watch_message::text_of;
use crate::terminal_reader;
use crate::transcript_forms::{kind, plug_in_saves};
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

/// What the look back found.
#[derive(Debug, Default)]
pub(super) struct Looked {
    /// The messages of the owner that count, the newest first.
    pub(super) messages: Vec<String>,
    /// Whether the look stopped at a line of the watch that is too near to speak again.
    pub(super) rested: bool,
    /// Whether an order that saves in the batch of the input, which the record may not hold yet, covers everything.
    pub(super) covered: bool,
}

/// The kinds of lines that the look reads; any other line is not parsed.
const NEEDLES: [&[u8]; 5] = [
    b"\"user\"",
    b"\"assistant\"",
    b"compact_boundary",
    b"queued_command",
    b"hook_additional_context",
];

/// How a line of the agent says what it is, and that it is a subagent's, and how a result names its call, in the bytes of
/// a line that is not parsed.
const ASSISTANT: &str = "\"type\":\"assistant\"";
const SIDE: &str = "\"isSidechain\":true";
const RESULT_OF: &str = "\"tool_use_id\":\"";

/// Whether a call of a tool is an order of Kioku that saves, by the name of the tool and its input: a command of the
/// terminal that holds one, or a call to the tool of the plug-in with one.
pub(super) fn saves(name: &str, input: Option<&Value>) -> bool {
    if plug_in_saves(name, input) {
        return true;
    }
    let command = input
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str);
    match (name, command) {
        ("Bash", Some(command)) if command.contains("kioku") => {
            terminal_reader::read(command, None, &|_| None).saves
        }
        _ => false,
    }
}

/// Reads the record at `path` from its end. `batch` holds the ids of the calls that save in the batch of the input. `None`
/// when the record cannot be opened or when `until` comes before the look is over.
pub(super) fn look(path: &Path, batch: &[String], until: Instant) -> Option<Looked> {
    let mut scan = Scan::default();
    for bytes in LinesFromEnd::open(path)? {
        if Instant::now() >= until {
            return None;
        }
        if bytes.len() > WATCH_LINE {
            scan.skipped(&bytes);
            continue;
        }
        if !NEEDLES
            .iter()
            .any(|needle| bytes.windows(needle.len()).any(|window| window == *needle))
        {
            continue;
        }
        let Some(object) = parse(&bytes) else {
            continue;
        };
        if scan.line(&object) {
            break;
        }
    }
    let covered = batch.iter().any(|id| !scan.failed.contains(id));
    Some(Looked {
        messages: scan.messages,
        rested: scan.rested,
        covered,
    })
}

#[derive(Default)]
struct Scan {
    /// The ids of the calls whose result says they failed.
    failed: HashSet<String>,
    /// Whether a line of the agent, that is not a subagent's, was seen: the messages before it had their turn.
    answered: bool,
    messages: Vec<String>,
    rested: bool,
}

impl Scan {
    /// Takes in a line that is too long to read, without reading it: it is not loaded into a value. The results that it
    /// holds are taken as failed, because what they say is not known (the safe side is the line of the watch), and a line
    /// of the agent that is not a subagent's is an answer.
    fn skipped(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        if text.contains(ASSISTANT) && !text.contains(SIDE) {
            self.answered = true;
        }
        for (at, _) in text.match_indices(RESULT_OF) {
            let rest = text
                .get(at.saturating_add(RESULT_OF.len())..)
                .unwrap_or_default();
            if let Some(end) = rest.find('"') {
                self.failed
                    .insert(rest.get(..end).unwrap_or_default().to_owned());
            }
        }
    }

    /// Reads one line; `true` when the look back stops here.
    fn line(&mut self, object: &Map<String, Value>) -> bool {
        if object.get("isSidechain") == Some(&Value::Bool(true)) {
            return false;
        }
        match kind(object) {
            Some("system")
                if object.get("subtype").and_then(Value::as_str) == Some("compact_boundary") =>
            {
                true
            }
            Some("assistant") => {
                self.answered = true;
                self.saved(object)
            }
            Some("attachment") if is_its_own(object) => {
                self.rested = self.messages.len() < WATCH_REST;
                true
            }
            Some("user" | "attachment") => {
                self.note_failures(object);
                self.message(object)
            }
            _ => false,
        }
    }

    /// Whether the line of the agent holds a call that saves and did not fail.
    fn saved(&self, object: &Map<String, Value>) -> bool {
        let blocks = object
            .get("message")
            .and_then(|message| message.get("content"))
            .and_then(Value::as_array);
        blocks.into_iter().flatten().any(|block| {
            let id = block.get("id").and_then(Value::as_str).unwrap_or_default();
            let name = block
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            block.get("type").and_then(Value::as_str) == Some("tool_use")
                && saves(name, block.get("input"))
                && !self.failed.contains(id)
        })
    }

    /// Notes the results that say they failed: they come after their calls in the record, so they are read before them.
    fn note_failures(&mut self, object: &Map<String, Value>) {
        let blocks = object
            .get("message")
            .and_then(|message| message.get("content"))
            .and_then(Value::as_array);
        for block in blocks.into_iter().flatten() {
            let failed = block.get("is_error") == Some(&Value::Bool(true));
            let result = block.get("type").and_then(Value::as_str) == Some("tool_result");
            if let (true, true, Some(id)) = (
                failed,
                result,
                block.get("tool_use_id").and_then(Value::as_str),
            ) {
                self.failed.insert(id.to_owned());
            }
        }
    }

    /// Counts the line when it is a message of the owner that had its turn; `true` when the reach is full.
    fn message(&mut self, object: &Map<String, Value>) -> bool {
        if !self.answered {
            return false;
        }
        if let Some(text) = text_of(object) {
            self.messages.push(text);
        }
        self.messages.len() >= WATCH_REACH
    }
}

/// Whether a line is a line that the watch itself left: an attachment of a hook, of one of the two events of the watch,
/// whose content (a text or a list of texts) holds the fixed beginning of its line.
fn is_its_own(object: &Map<String, Value>) -> bool {
    let Some(attachment) = object.get("attachment").and_then(Value::as_object) else {
        return false;
    };
    let event = attachment.get("hookEvent").and_then(Value::as_str);
    if kind(attachment) != Some(HOOK_KIND)
        || !event.is_some_and(|name| WATCH_EVENTS.contains(&name))
    {
        return false;
    }
    match attachment.get("content") {
        Some(Value::String(text)) => text.contains(START),
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(Value::as_str)
            .any(|text| text.contains(START)),
        _ => false,
    }
}
