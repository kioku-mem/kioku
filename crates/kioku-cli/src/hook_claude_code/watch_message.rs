//! The messages of the owner of the house in the record of the conversation, for the watch: which lines are one, and the
//! text that is left of them once it is cleaned.

use super::figures::{PASTED_CLOSE, PASTED_OPEN, QUEUED_KIND};
use crate::transcript_forms::{flag, is_person, kind};
use serde_json::{Map, Value};

/// The text of a line of the record when the line is a message of the owner, cleaned; `None` when it is not one or the
/// text is blank. A line is a message of the owner when the close of a turn takes it for one (a `user` line), or when it
/// is a message queued in the middle of a turn that came from a person and is not meta.
pub(super) fn text_of(object: &Map<String, Value>) -> Option<String> {
    match kind(object)? {
        "user" if is_person(object) => user_text(object),
        "attachment" if !flag(object, "isMeta") => clean(queued_prompt(object)?),
        _ => None,
    }
}

/// The text of a `user` line: the text itself, or the text blocks of a list, each one cleaned and judged alone and the
/// ones that are the owner's joined with a blank. A block that is not the owner's is dropped, not the whole message.
fn user_text(object: &Map<String, Value>) -> Option<String> {
    match object.get("message")?.get("content")? {
        Value::String(text) => clean(text),
        Value::Array(blocks) => {
            let kept: Vec<String> = blocks
                .iter()
                .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|block| block.get("text").and_then(Value::as_str))
                .filter_map(clean)
                .collect();
            (!kept.is_empty()).then(|| kept.join(" "))
        }
        _ => None,
    }
}

/// The prompt of an attachment that is a message queued by a person: a text, in the mode of a prompt (or with no mode),
/// from a person (or with no origin).
fn queued_prompt(object: &Map<String, Value>) -> Option<&str> {
    let attachment = object.get("attachment")?.as_object()?;
    if kind(attachment) != Some(QUEUED_KIND) {
        return None;
    }
    let prompt_mode = match attachment.get("commandMode") {
        None | Some(Value::Null) => true,
        Some(mode) => mode.as_str() == Some("prompt"),
    };
    let from_a_person = match attachment.get("origin") {
        None | Some(Value::Null) => true,
        Some(origin) => origin.get("kind").and_then(Value::as_str) == Some("human"),
    };
    if !(prompt_mode && from_a_person) {
        return None;
    }
    attachment.get("prompt")?.as_str()
}

/// The text that the owner said: what is inside a block of pasted text, the text as it is when it does not begin with
/// `<`, and nothing when it begins with `<` for any other reason (a local command, a notice of the system) or is blank.
pub(crate) fn clean(raw: &str) -> Option<String> {
    let text = raw.trim();
    let inside = match text.strip_prefix(PASTED_OPEN) {
        Some(rest) => {
            let after = rest.get(rest.find('>')?.saturating_add(1)..)?;
            without_closing_tag(after.trim_end())
        }
        None if text.starts_with('<') => return None,
        None => text,
    };
    let inside = inside.trim();
    (!inside.is_empty()).then(|| inside.to_owned())
}

/// The text without the tag that closes a block of pasted text, when it ends with one.
fn without_closing_tag(text: &str) -> &str {
    let Some(at) = text.rfind(PASTED_CLOSE) else {
        return text;
    };
    match text.get(at..) {
        Some(tail) if tail.ends_with('>') && tail.matches('>').count() == 1 => {
            text.get(..at).unwrap_or(text)
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: &Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    // a pasted block gives what is inside, with or without its closing tag; any other text with a `<` in front is not the
    // owner; a blank is nothing.
    #[test]
    fn the_text_is_cleaned() {
        assert_eq!(clean("  hello  ").as_deref(), Some("hello"));
        assert_eq!(
            clean("<pasted_content id=\"1\">a b</pasted_content>").as_deref(),
            Some("a b")
        );
        assert_eq!(
            clean("<pasted_content>a</pasted_content_x>").as_deref(),
            Some("a")
        );
        assert_eq!(clean("<pasted_content>a").as_deref(), Some("a"));
        assert_eq!(
            clean("<pasted_content><b>x</b></pasted_content>").as_deref(),
            Some("<b>x</b>")
        );
        for bad in [
            "",
            "   ",
            "<x>a</x>",
            "<pasted_content a",
            "<pasted_content></pasted_content>",
            "<pasted_content> </pasted_content>",
        ] {
            assert_eq!(clean(bad), None, "{bad}");
        }
    }

    // a queued message needs the kind, a text, a mode of prompt or none, and a person or no origin.
    #[test]
    fn a_queued_message_is_read_with_its_conditions() {
        let line =
            |attachment: Value| object(&json!({"type": "attachment", "attachment": attachment}));
        let good = line(json!({"type": "queued_command", "prompt": "a"}));
        assert_eq!(text_of(&good).as_deref(), Some("a"));
        for bad in [
            json!({"type": "queued_command", "prompt": 5}),
            json!({"type": "queued_command", "prompt": "a", "commandMode": "bash"}),
            json!({"type": "queued_command", "prompt": "a", "origin": {"kind": "task-notification"}}),
            json!({"type": "other", "prompt": "a"}),
        ] {
            assert_eq!(text_of(&line(bad)), None);
        }
    }
}
