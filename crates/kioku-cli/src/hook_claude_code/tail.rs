//! The record of the conversation, read from its end: what the last real message of the assistant says is used, the
//! model it names, the last automatic cut of a compact, and an estimate of what entered after the usage.

use super::estimate::Estimate;
use super::figures::{ATTACHMENT_FIELDS, ATTACHMENT_KINDS, USAGE_FIELDS};
use crate::hook_input::MAX_DEPTH;
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::Path;

/// What the tail of a record says.
#[derive(Debug, Default)]
pub(super) struct Tail {
    /// The tokens that the last real usage adds up to; zero after a compact that has no answer yet.
    pub(super) base: u64,
    /// The model of the message that gave the usage.
    pub(super) model: Option<String>,
    /// The tokens at which the last automatic compact cut, when the record says it in a way that can be believed.
    pub(super) cut: Option<u64>,
    /// The ids of the tool calls whose result is among the lines that were estimated.
    pub(super) ids: HashSet<String>,
    /// What entered after the usage.
    pub(super) estimate: Estimate,
}

impl Tail {
    /// The tokens that the context holds by this reading.
    pub(super) fn used(&self) -> u64 {
        self.base.saturating_add(self.estimate.tokens())
    }
}

const BOUNDARY: &[u8] = b"compact_boundary";

fn is_true(object: &Map<String, Value>, name: &str) -> bool {
    object.get(name) == Some(&Value::Bool(true))
}

fn kind(object: &Map<String, Value>) -> Option<&str> {
    object.get("type").and_then(Value::as_str)
}

/// How many levels of objects and lists a value nests.
fn depth(value: &Value) -> usize {
    let below = match value {
        Value::Object(object) => object.values().map(depth).max(),
        Value::Array(items) => items.iter().map(depth).max(),
        _ => return 0,
    };
    below.unwrap_or(0).saturating_add(1)
}

/// A line that is an object that does not nest more than the input of a hook may. A line that is not is skipped.
fn parse(bytes: &[u8]) -> Option<Map<String, Value>> {
    let value = serde_json::from_slice::<Value>(bytes).ok()?;
    if depth(&value) > MAX_DEPTH {
        return None;
    }
    match value {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// The sum of the four counts of the usage of a message and its model; `None` when the line does not count or its usage
/// cannot be believed.
fn usage_of(object: &Map<String, Value>) -> Option<(u64, Option<String>)> {
    if is_true(object, "isSidechain") {
        return None;
    }
    let message = object.get("message")?.as_object()?;
    let model = message.get("model").and_then(Value::as_str);
    if model == Some("<synthetic>") {
        return None;
    }
    let usage = message.get("usage")?.as_object()?;
    let mut total = 0_u64;
    for name in USAGE_FIELDS {
        let count = match usage.get(name) {
            None | Some(Value::Null) => 0,
            Some(value) => value.as_u64()?,
        };
        total = total.checked_add(count)?;
    }
    Some((total, model.map(str::to_owned)))
}

/// Whether a cut was made by the platform on its own and not asked for by the person.
fn is_automatic(object: &Map<String, Value>) -> bool {
    let meta = object.get("compactMetadata").and_then(Value::as_object);
    meta.and_then(|meta| meta.get("trigger"))
        .and_then(Value::as_str)
        == Some("auto")
}

/// The tokens at which a cut says that the session compacts, when it says it as a whole number of one or more.
fn cut_tokens(object: &Map<String, Value>) -> Option<u64> {
    let meta = object.get("compactMetadata")?.as_object()?;
    meta.get("preTokens")
        .and_then(Value::as_u64)
        .filter(|n| *n > 0)
}

impl Tail {
    /// Estimates a line of the person or a result of a tool, and notes the ids of the results.
    fn take_message(&mut self, object: &Map<String, Value>) {
        let Some(content) = object.get("message").and_then(|m| m.get("content")) else {
            return;
        };
        self.estimate.count(content);
        for block in content.as_array().into_iter().flatten() {
            let result = block.get("type").and_then(Value::as_str) == Some("tool_result");
            let id = block.get("tool_use_id").and_then(Value::as_str);
            if let (true, Some(id)) = (result, id.filter(|id| !id.is_empty())) {
                self.ids.insert(id.to_owned());
            }
        }
    }

    /// Estimates an attachment that reaches the model.
    fn take_attachment(&mut self, object: &Map<String, Value>) {
        let Some(attachment) = object.get("attachment").and_then(Value::as_object) else {
            return;
        };
        if !kind(attachment).is_some_and(|name| ATTACHMENT_KINDS.contains(&name)) {
            return;
        }
        for name in ATTACHMENT_FIELDS {
            attachment
                .get(name)
                .into_iter()
                .for_each(|field| self.estimate.count(field));
        }
    }
}

/// Reads the record at `path` from its end. `None` when it cannot be opened, or when neither a usage nor the cut of a
/// compact is found within the reach of the tail.
pub(super) fn read(path: &Path) -> Option<Tail> {
    let mut tail = Tail::default();
    let mut found = false;
    for bytes in LinesFromEnd::open(path)? {
        if found
            && !bytes
                .windows(BOUNDARY.len())
                .any(|window| window == BOUNDARY)
        {
            continue;
        }
        let Some(object) = parse(&bytes) else {
            continue;
        };
        match kind(&object) {
            Some("system")
                if object.get("subtype").and_then(Value::as_str) == Some("compact_boundary") =>
            {
                found = true;
                if is_automatic(&object) {
                    tail.cut = cut_tokens(&object);
                    break;
                }
            }
            _ if found || is_true(&object, "isSidechain") => {}
            Some("assistant") => {
                if let Some((used, model)) = usage_of(&object) {
                    (tail.base, tail.model, found) = (used, model, true);
                }
            }
            Some("user") => tail.take_message(&object),
            Some("attachment") => tail.take_attachment(&object),
            _ => {}
        }
    }
    found.then_some(tail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn written(name: &str, lines: &[Value]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("kioku-tail-{name}-{}", std::process::id()));
        let text: Vec<String> = lines.iter().map(Value::to_string).collect();
        std::fs::write(&path, text.join("\n")).expect("a file");
        path
    }

    fn assistant(total: u64) -> Value {
        json!({"type": "assistant", "message": {"model": "m", "usage": {"input_tokens": total}}})
    }

    // the last usage is the base, with the model of its message, and what follows it is estimated.
    #[test]
    fn the_base_is_the_last_usage_and_what_follows_is_estimated() {
        let path = written(
            "base",
            &[
                assistant(10),
                assistant(100),
                json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "abcd"}]}}),
            ],
        );
        let tail = read(&path).expect("a tail");
        assert_eq!((tail.base, tail.model.as_deref()), (100, Some("m")));
        assert_eq!(tail.used(), 100 + 2 + 2_000);
        assert!(tail.ids.contains("t1"));
        std::fs::remove_file(&path).ok();
    }

    // a compact before any usage makes the base zero, and the last automatic cut is found behind the usage as well.
    #[test]
    fn a_cut_makes_the_base_zero_and_the_last_automatic_cut_is_found() {
        let cut = |trigger: &str, tokens: Value| json!({"type": "system", "subtype": "compact_boundary", "compactMetadata": {"trigger": trigger, "preTokens": tokens}});
        let path = written(
            "cut",
            &[
                cut("auto", json!(50)),
                assistant(7),
                cut("manual", json!(9)),
                assistant(8),
            ],
        );
        let tail = read(&path).expect("a tail");
        assert_eq!((tail.base, tail.cut), (8, Some(50)));
        let after = written("after", &[assistant(7), cut("auto", json!(60))]);
        let tail = read(&after).expect("a tail");
        assert_eq!((tail.base, tail.cut), (0, Some(60)));
        let bad = written(
            "bad",
            &[
                cut("auto", json!(60)),
                assistant(7),
                cut("auto", json!("x")),
            ],
        );
        assert_eq!(read(&bad).expect("a tail").cut, None);
        for file in [path, after, bad] {
            std::fs::remove_file(&file).ok();
        }
    }

    // a record with no usage and no cut says nothing, and a file that cannot be opened neither.
    #[test]
    fn no_usage_and_no_cut_is_unknown() {
        let path = written(
            "none",
            &[
                json!({"type": "user", "message": {"content": "x"}}),
                json!([1]),
            ],
        );
        assert!(read(&path).is_none());
        assert!(read(&path.with_extension("missing")).is_none());
        std::fs::remove_file(&path).ok();
    }

    // the depth of a value is the number of levels of objects and lists, and a line of more than 100 is skipped.
    #[test]
    fn a_line_nests_at_most_a_hundred_levels() {
        assert_eq!(depth(&json!(5)), 0);
        assert_eq!(depth(&json!({})), 1);
        assert_eq!(depth(&json!({"a": [[1]]})), 3);
        let nested = |levels: usize| {
            format!(
                "{}1{}",
                "[".repeat(levels.saturating_sub(1)),
                "]".repeat(levels.saturating_sub(1))
            )
        };
        let line = |levels: usize| format!(r#"{{"x":{}}}"#, nested(levels));
        assert!(parse(line(100).as_bytes()).is_some());
        assert!(parse(line(101).as_bytes()).is_none());
        assert!(parse(b"[1]").is_none() && parse(b"not json").is_none());
    }

    // a usage is the sum of four counts, each a whole number of zero or more that fits; anything else is not believed.
    #[test]
    fn a_usage_is_four_counts_that_can_be_believed() {
        let line =
            |usage: Value| json!({"type": "assistant", "message": {"model": "m", "usage": usage}});
        let total =
            |usage: Value| usage_of(line(usage).as_object().expect("an object")).map(|u| u.0);
        assert_eq!(
            total(json!({"input_tokens": 1, "output_tokens": 2, "cache_read_input_tokens": null})),
            Some(3)
        );
        assert_eq!(total(json!({})), Some(0));
        for bad in [
            json!("x"),
            json!(-1),
            json!(1.5),
            json!(true),
            json!([1]),
            json!({"a": 1}),
        ] {
            assert_eq!(total(json!({"output_tokens": bad.clone()})), None, "{bad}");
        }
        assert_eq!(
            total(json!({"input_tokens": u64::MAX, "output_tokens": 1})),
            None
        );
        assert_eq!(total(json!({"input_tokens": u64::MAX})), Some(u64::MAX));
        assert_eq!(
            usage_of(json!({"type": "assistant"}).as_object().expect("an object")),
            None
        );
    }
}
