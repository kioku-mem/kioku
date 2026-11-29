//! The estimate of what entered the context after the last usage that the record states: letters of text, a flat count
//! for an image or a document, and some slack. It counts more rather than less.

use super::figures::{IMAGE_TOKENS, LETTERS_PER_TOKEN, SLACK_TOKENS};
use serde_json::Value;

/// What has been counted so far: the letters of the texts and the tokens of the images and documents.
#[derive(Debug, Default, Eq, PartialEq)]
pub(super) struct Estimate {
    letters: u64,
    tokens: u64,
}

impl Estimate {
    /// Counts the letters of a text: a letter is a character and not a byte.
    pub(super) fn add_text(&mut self, text: &str) {
        let count = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
        self.letters = self.letters.saturating_add(count);
    }

    /// Counts a value the way the model reads it. A text counts by its letters, a list counts its elements, an image or
    /// a document counts its flat figure, an object with `content` or `text` counts those two fields and any other
    /// object counts all its values.
    pub(super) fn count(&mut self, value: &Value) {
        match value {
            Value::String(text) => self.add_text(text),
            Value::Array(items) => items.iter().for_each(|item| self.count(item)),
            Value::Object(object) => {
                let kind = object.get("type").and_then(Value::as_str);
                if matches!(kind, Some("image" | "document")) {
                    self.tokens = self.tokens.saturating_add(IMAGE_TOKENS);
                } else if object.contains_key("content") || object.contains_key("text") {
                    for name in ["content", "text"] {
                        object
                            .get(name)
                            .into_iter()
                            .for_each(|field| self.count(field));
                    }
                } else {
                    object.values().for_each(|field| self.count(field));
                }
            }
            _ => {}
        }
    }

    /// The tokens estimated: the letters at so many to a token plus the flat counts, and the slack when anything was
    /// estimated.
    pub(super) fn tokens(&self) -> u64 {
        let from_letters = self.letters.checked_div(LETTERS_PER_TOKEN).unwrap_or(0);
        let counted = from_letters.saturating_add(self.tokens);
        if counted > 0 {
            counted.saturating_add(SLACK_TOKENS)
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(value: &Value) -> Estimate {
        let mut estimate = Estimate::default();
        estimate.count(value);
        estimate
    }

    // two letters make a token, the slack is added once and only when something was counted.
    #[test]
    fn two_letters_make_a_token_and_the_slack_is_added_once() {
        assert_eq!(of(&json!("")).tokens(), 0);
        assert_eq!(of(&json!("a")).tokens(), 0);
        assert_eq!(of(&json!("ab")).tokens(), 1 + SLACK_TOKENS);
        let mut two = Estimate::default();
        two.add_text(&"a".repeat(10));
        two.add_text(&"b".repeat(10));
        assert_eq!(two.tokens(), 10 + SLACK_TOKENS);
    }

    // a letter is a character, not a byte.
    #[test]
    fn a_letter_is_not_a_byte() {
        let text = "\u{e9}".repeat(10);
        assert_eq!(of(&Value::String(text)).tokens(), 5 + SLACK_TOKENS);
    }

    // an image or a document is a flat figure wherever it is, and its letters are not counted.
    #[test]
    fn an_image_or_a_document_is_a_flat_figure() {
        let block = |kind: &str| json!({"type": kind, "source": {"data": "x".repeat(10_000)}});
        for kind in ["image", "document"] {
            assert_eq!(
                of(&block(kind)).tokens(),
                IMAGE_TOKENS + SLACK_TOKENS,
                "{kind}"
            );
            let nested = json!([{"content": [block(kind), block(kind)]}]);
            assert_eq!(
                of(&nested).tokens(),
                2 * IMAGE_TOKENS + SLACK_TOKENS,
                "{kind}"
            );
        }
    }

    // an object with `content` or `text` counts those two fields; any other object counts every value; numbers and
    // booleans count nothing.
    #[test]
    fn an_object_counts_its_content_or_all_of_its_values() {
        let block = json!({"type": "tool_result", "tool_use_id": "abcdefgh", "content": "xxxx", "text": "yy"});
        assert_eq!(of(&block).tokens(), 3 + SLACK_TOKENS);
        let other = json!({"stdout": "xxxx", "stderr": "yy", "code": 5, "ok": true, "none": null});
        assert_eq!(of(&other).tokens(), 3 + SLACK_TOKENS);
    }
}
