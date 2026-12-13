//! The forms of the lines of a record that the reading of the turn tells apart: which are worth parsing, which come from
//! the person, and which call the plug-in of Kioku.

use crate::terminal_reader::{Order, classify};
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

/// The first word of the command in a call to the generic tool, read as the server reads it: its `words`, a list or one
/// line, or the one other field that the call gives in their place. `input` is what a command reads, never its words.
fn generic_first(input: &Value) -> Option<String> {
    let object = input.as_object()?;
    let words = match object.get("words") {
        None | Some(Value::Null) => {
            let mut others = object
                .iter()
                .filter(|(name, _)| !matches!(name.as_str(), "words" | "input"));
            match (others.next(), others.next()) {
                (Some((_, value)), None) => value,
                _ => return None,
            }
        }
        Some(words) => words,
    };
    match words {
        Value::Array(items) => items.first()?.as_str().map(str::to_owned),
        Value::String(line) => crate::tool_line::split(line).ok()?.into_iter().next(),
        _ => None,
    }
}

/// The order of Kioku that a call to a tool of the plug-in holds: a tool called `mcp__<server>__kioku` whose `args`
/// start with the word of the order; or, on a server whose name holds `kioku`, the generic tool of the table of names
/// whose words start with it, or a named tool of that table, which is the order of its command.
pub(crate) fn plug_in_order(name: &str, input: Option<&Value>) -> Option<Order> {
    let (server, tool) = name.strip_prefix("mcp__")?.rsplit_once("__")?;
    if tool == "kioku" {
        let first = input?.get("args")?.as_array()?.first()?.as_str()?;
        return Some(classify(first));
    }
    if !server.contains("kioku") {
        return None;
    }
    if tool == crate::tool_names::GENERIC {
        return Some(classify(&generic_first(input?)?));
    }
    // `memory_session` and `memory_close_session` are the order `session`, whatever the word of `do`: none of its
    // words moves the ladder or takes a task.
    let command = crate::tool_names::command_of(tool)?;
    Some(classify(command.split(' ').next().unwrap_or(command)))
}
