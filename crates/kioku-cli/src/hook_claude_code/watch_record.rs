//! The record of the conversation, read from its end for the watch: the messages of the person since the last write of
//! the caller, and where the look back stopped. The record says nothing here of what was written: the house does.

use super::figures::{HOOK_KIND, WATCH_EVENTS, WATCH_LINE, WATCH_REACH, WATCH_REST};
use super::tail::parse;
use super::watch::START;
use super::watch_message::text_of;
use crate::transcript_forms::kind;
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value};
use std::path::Path;
use std::time::Instant;

/// What the look back found.
#[derive(Debug, Default)]
pub(super) struct Looked {
    /// The messages of the person that count, the newest first.
    pub(super) messages: Vec<String>,
    /// Whether the look stopped at a line of the watch that is too near to speak again.
    pub(super) rested: bool,
}

/// The kinds of lines that the look reads; any other line is not parsed.
const NEEDLES: [&[u8]; 5] = [
    b"\"user\"",
    b"\"assistant\"",
    b"compact_boundary",
    b"queued_command",
    b"hook_additional_context",
];

/// How a line of the agent says what it is, and that it is a subagent's, in the bytes of a line that is not parsed.
const ASSISTANT: &str = "\"type\":\"assistant\"";
const SIDE: &str = "\"isSidechain\":true";

/// Reads the record at `path` from its end. `after` is the time of the last write of the caller, when there is one: a
/// message from then or before it, or with no time that can be read, ends the look. `None` when the record cannot be
/// opened or when `until` comes before the look is over.
pub(super) fn look(path: &Path, after: Option<&str>, until: Instant) -> Option<Looked> {
    let mut scan = Scan {
        after,
        ..Scan::default()
    };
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
    Some(Looked {
        messages: scan.messages,
        rested: scan.rested,
    })
}

#[derive(Default)]
struct Scan<'a> {
    after: Option<&'a str>,
    /// Whether a line of the agent, that is not a subagent's, was seen: the messages before it had their turn.
    answered: bool,
    messages: Vec<String>,
    rested: bool,
}

impl Scan<'_> {
    /// Takes in a line that is too long to read, without reading it: it is not loaded into a value. A line of the agent
    /// that is not a subagent's is an answer.
    fn skipped(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        if text.contains(ASSISTANT) && !text.contains(SIDE) {
            self.answered = true;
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
                false
            }
            Some("attachment") if is_its_own(object) => {
                self.rested = self.messages.len() < WATCH_REST;
                true
            }
            Some("user" | "attachment") => self.message(object),
            _ => false,
        }
    }

    /// Counts the line when it is a message of the person that had its turn and came after the last write; `true` when
    /// the reach is full or the message is not newer than the write.
    fn message(&mut self, object: &Map<String, Value>) -> bool {
        if !self.answered {
            return false;
        }
        let Some(text) = text_of(object) else {
            return false;
        };
        if let Some(write) = self.after {
            let at = object.get("timestamp").and_then(Value::as_str);
            if at.is_none_or(|at| at <= write) {
                return true;
            }
        }
        self.messages.push(text);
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
