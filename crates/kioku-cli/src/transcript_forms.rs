//! The forms of the lines of a record that the reading of the turn tells apart: which are worth parsing, which come from
//! the person, and which call the plug-in of Kioku.

use crate::terminal_reader::{Order, classify, saves};
use serde_json::{Map, Value};

/// Whether a line is worth parsing when it is not of the turn: it can only matter if it is a compact, a notice of the
/// close, a failed result or a call that holds an order of Kioku.
pub(crate) fn worth_reading(line: &[u8]) -> bool {
    [
        &b"compact_boundary"[..],
        crate::bounce_keys::TAIL_OPEN.trim().as_bytes(),
        b"is_error",
        b"kioku",
    ]
    .iter()
    .any(|needle| line.windows(needle.len()).any(|window| window == *needle))
}

pub(crate) fn flag(object: &Map<String, Value>, name: &str) -> bool {
    object.get(name) == Some(&Value::Bool(true))
}

pub(crate) fn kind(object: &Map<String, Value>) -> Option<&str> {
    object.get("type").and_then(Value::as_str)
}

/// Whether a line is a message of the person: a `user` line with a text that is not blank, or blocks with no tool
/// result, that is not meta, a summary of a compact or of a subagent, and that does not say it comes from something
/// that is not a person.
pub(crate) fn is_person(object: &Map<String, Value>) -> bool {
    if kind(object) != Some("user")
        || flag(object, "isMeta")
        || flag(object, "isCompactSummary")
        || flag(object, "isSidechain")
    {
        return false;
    }
    let from_a_person = match object.get("origin") {
        None | Some(Value::Null) => true,
        Some(Value::Object(origin)) => origin.get("kind").and_then(Value::as_str) == Some("human"),
        Some(_) => false,
    };
    let content = object.get("message").and_then(|m| m.get("content"));
    from_a_person
        && match content {
            Some(Value::String(text)) => !text.trim().is_empty(),
            Some(Value::Array(blocks)) => {
                !blocks.is_empty()
                    && !blocks.iter().any(|block| {
                        block.get("type").and_then(Value::as_str) == Some("tool_result")
                    })
            }
            _ => false,
        }
}

/// The order of Kioku that a call to the tool of the plug-in holds: a tool called `mcp__<server>__kioku` whose
/// `args` start with the word of the order.
pub(crate) fn plug_in_order(name: &str, input: Option<&Value>) -> Option<Order> {
    let first = plug_in_words(name, input)?.first()?.as_str()?;
    Some(classify(first))
}

/// Whether a call to the tool of the plug-in holds an order of Kioku that saves something.
pub(crate) fn plug_in_saves(name: &str, input: Option<&Value>) -> bool {
    let Some(words) = plug_in_words(name, input) else {
        return false;
    };
    let word = |at: usize| words.get(at).and_then(Value::as_str);
    word(0).is_some_and(|first| saves(first, word(1)))
}

/// The words of the order that a call to the tool of the plug-in holds.
fn plug_in_words<'a>(name: &str, input: Option<&'a Value>) -> Option<&'a Vec<Value>> {
    if !(name.starts_with("mcp__") && name.ends_with("__kioku")) {
        return None;
    }
    input?.get("args")?.as_array()
}
