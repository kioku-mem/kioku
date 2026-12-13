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

/// The tools of the server that are named after an order of Kioku: a call to one of them is that order.
const NAMED: [&str; 14] = [
    "brief",
    "search",
    "show",
    "thing",
    "save",
    "supersede",
    "jot",
    "open",
    "take",
    "note",
    "park",
    "close",
    "session",
    "session_close",
];

/// The order of Kioku that a call to a tool of the plug-in holds: a tool called `mcp__<server>__kioku` whose `args`
/// start with the word of the order, or a tool called `mcp__<server>__<order>` named after one.
pub(crate) fn plug_in_order(name: &str, input: Option<&Value>) -> Option<Order> {
    let words = plug_in_words(name, input)?;
    Some(classify(words.first()?))
}

/// Whether a call to a tool of the plug-in holds an order of Kioku that saves something.
pub(crate) fn plug_in_saves(name: &str, input: Option<&Value>) -> bool {
    let Some(words) = plug_in_words(name, input) else {
        return false;
    };
    let word = |at: usize| words.get(at).map(String::as_str);
    word(0).is_some_and(|first| saves(first, word(1)))
}

/// The words of the order that a call to a tool of the plug-in holds: the `args` of the generic tool, or the name of a
/// named tool, with the word of its field `do` for `session` and the word `close` for `session_close`.
fn plug_in_words(name: &str, input: Option<&Value>) -> Option<Vec<String>> {
    let (_, tool) = name.strip_prefix("mcp__")?.rsplit_once("__")?;
    if tool == "kioku" {
        let args = input?.get("args")?.as_array()?;
        let words = args.iter().map_while(Value::as_str).map(str::to_owned);
        return Some(words.collect());
    }
    if !NAMED.contains(&tool) {
        return None;
    }
    let second = match tool {
        "session" => input
            .and_then(|given| given.get("do"))
            .and_then(Value::as_str),
        "session_close" => Some("close"),
        _ => None,
    };
    let first = tool.strip_suffix("_close").unwrap_or(tool);
    Some(
        std::iter::once(first)
            .chain(second)
            .map(str::to_owned)
            .collect(),
    )
}
