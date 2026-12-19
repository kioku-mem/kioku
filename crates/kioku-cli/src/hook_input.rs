//! Reading what a platform sends to a hook: one JSON object, read with tolerance. An input that is broken is an input
//! with no fields, and no field is believed unless it is good.

use kioku_core::task_session::is_session;
use serde_json::{Map, Value};
use std::io::Read;
use std::path::PathBuf;

/// The deepest nesting an input may have; the object on the outside counts as 1.
pub(crate) const MAX_DEPTH: usize = 100;

/// The names a platform gives to the fields of its input that the hook uses.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldNames {
    /// The field with the folder of the work.
    pub(crate) dir: &'static str,
    /// The field with the session of the conversation.
    pub(crate) session: &'static str,
}

/// What the input told, each field only when it is good.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Fields {
    /// The folder of the work: an absolute path of a folder that exists.
    pub(crate) dir: Option<PathBuf>,
    /// The session: 1 to 128 letters, digits, `-` and `_`.
    pub(crate) session: Option<String>,
    /// The fields of the first level that the moment asked for by name, as they came, and no other. The others are
    /// dropped, which keeps a field that can be enormous (the last message of the model) out of memory.
    pub(crate) own: Map<String, Value>,
}

impl Fields {
    /// The text of a field of the moment; `None` when it was not there or is not a text.
    pub(crate) fn own_text(&self, name: &str) -> Option<&str> {
        self.own.get(name).and_then(Value::as_str)
    }
}

/// Reads the fields of the input, which may not pass `cap` bytes, and keeps the fields of the first level named in
/// `own` besides the folder and the session. Whatever is wrong with the input, the answer is the fields of an empty one.
pub(crate) fn read_fields(
    source: &mut dyn Read,
    cap: usize,
    names: FieldNames,
    own: &[&str],
) -> Fields {
    read_object(source, cap).map_or_else(Fields::default, |object| fields_of(&object, names, own))
}

fn read_object(source: &mut dyn Read, cap: usize) -> Option<Map<String, Value>> {
    let limit = u64::try_from(cap).ok()?.saturating_add(1);
    let mut bytes = Vec::new();
    source.take(limit).read_to_end(&mut bytes).ok()?;
    if bytes.len() > cap {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    if deepest(&bytes) > MAX_DEPTH {
        return None;
    }
    match serde_json::from_str::<Value>(text).ok()? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// How many levels of objects and lists the text opens at most, not counting the brackets inside texts.
fn deepest(bytes: &[u8]) -> usize {
    let (mut depth, mut most) = (0_usize, 0_usize);
    let (mut in_text, mut escaped) = (false, false);
    for &byte in bytes {
        if in_text {
            match (escaped, byte) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_text = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_text = true,
            b'{' | b'[' => {
                depth = depth.saturating_add(1);
                most = most.max(depth);
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    most
}

fn fields_of(object: &Map<String, Value>, names: FieldNames, own: &[&str]) -> Fields {
    let dir = object
        .get(names.dir)
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir());
    let session = object
        .get(names.session)
        .and_then(Value::as_str)
        .filter(|text| is_session(text))
        .map(str::to_owned);
    let own = own
        .iter()
        .filter_map(|name| {
            object
                .get(*name)
                .map(|value| ((*name).to_owned(), value.clone()))
        })
        .collect();
    Fields { dir, session, own }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAUDE: FieldNames = FieldNames {
        dir: "cwd",
        session: "session_id",
    };
    const OTHER: FieldNames = FieldNames {
        dir: "workdir",
        session: "conversationId",
    };

    fn dir_text() -> String {
        std::env::temp_dir().display().to_string()
    }

    fn read(text: &str, cap: usize, names: FieldNames) -> Fields {
        read_fields(&mut text.as_bytes(), cap, names, &[])
    }

    // the limit is a parameter: the same good input of 3 MiB counts with a limit of 4 MiB and is an empty one with 1 MiB.
    #[test]
    fn the_limit_is_a_parameter() {
        let quoted = serde_json::to_string(&dir_text()).unwrap_or_default();
        let text = format!(
            "{{\"cwd\":{quoted},\"pad\":\"{}\"}}",
            "x".repeat(3 * 1_048_576)
        );
        let big = read(&text, 4 * 1_048_576, CLAUDE);
        assert_eq!(big.dir, Some(PathBuf::from(dir_text())));
        assert_eq!(read(&text, 1_048_576, CLAUDE), Fields::default());
        let exact = text.len();
        assert_eq!(read(&text, exact, CLAUDE).dir, big.dir);
        assert_eq!(
            read(&text, exact.saturating_sub(1), CLAUDE),
            Fields::default()
        );
    }

    // the names of the fields are the table's: two tables with other names give what each one says.
    #[test]
    fn the_names_of_the_fields_come_from_the_table() {
        let quoted = serde_json::to_string(&dir_text()).unwrap_or_default();
        let text = format!(
            "{{\"cwd\":\"/nowhere\",\"session_id\":\"one\",\"workdir\":{quoted},\"conversationId\":\"two-2\"}}"
        );
        let claude = read(&text, 1_000_000, CLAUDE);
        assert_eq!((claude.dir, claude.session), (None, Some("one".to_owned())));
        let other = read(&text, 1_000_000, OTHER);
        assert_eq!(other.dir, Some(PathBuf::from(dir_text())));
        assert_eq!(other.session, Some("two-2".to_owned()));
    }

    // a session that is not a session name is the same as none.
    #[test]
    fn a_session_that_is_not_good_is_none() {
        let long = "a".repeat(129);
        for bad in ["", "a b", "../x", "x/y", long.as_str(), "ni\u{f1}o"] {
            let text = serde_json::json!({ "session_id": bad }).to_string();
            assert_eq!(read(&text, 1_000_000, CLAUDE).session, None, "{bad:?}");
        }
        let longest = "a".repeat(128);
        for good in ["a", "run-1_a", longest.as_str()] {
            let text = serde_json::json!({ "session_id": good }).to_string();
            assert_eq!(
                read(&text, 1_000_000, CLAUDE).session.as_deref(),
                Some(good)
            );
        }
        let number = serde_json::json!({ "session_id": 5 }).to_string();
        assert_eq!(read(&number, 1_000_000, CLAUDE).session, None);
    }

    // the object on the outside counts as one level, and brackets inside a text count for none.
    #[test]
    fn the_depth_counts_levels_and_not_brackets_in_texts() {
        let nested = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
        assert_eq!(deepest(b"{}"), 1);
        assert_eq!(deepest(format!("{{\"x\":{}}}", nested(98)).as_bytes()), 99);
        assert_eq!(deepest(b"{\"x\":\"[[[[\\\"[[\"}"), 1);
        let quoted = serde_json::to_string(&dir_text()).unwrap_or_default();
        for (levels, counts) in [(98_usize, true), (99, true), (100, false), (127, false)] {
            let text = format!("{{\"cwd\":{quoted},\"x\":{}}}", nested(levels));
            let found = read(&text, 1_000_000, CLAUDE).dir.is_some();
            assert_eq!(found, counts, "{levels} levels");
        }
    }

    // a source that fails to be read gives an empty input.
    #[test]
    fn a_source_that_cannot_be_read_gives_no_fields() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("cannot read"))
            }
        }
        assert_eq!(
            read_fields(&mut Broken, 100, CLAUDE, &[]),
            Fields::default()
        );
    }

    // the fields that a moment asks for come as they were and only those; a broken input gives none of them.
    #[test]
    fn the_fields_of_the_moment_are_kept_by_name() {
        let text = "{\"source\":\"compact\",\"reason\":5,\"other\":\"x\"}";
        let got = read_fields(
            &mut text.as_bytes(),
            1_000_000,
            CLAUDE,
            &["source", "reason", "none"],
        );
        assert_eq!(got.own_text("source"), Some("compact"));
        assert_eq!(got.own_text("reason"), None);
        assert_eq!(got.own.get("reason"), Some(&Value::from(5)));
        assert!(!got.own.contains_key("other") && !got.own.contains_key("none"));
        let broken = read_fields(&mut "[1]".as_bytes(), 1_000_000, CLAUDE, &["source"]);
        assert_eq!(broken, Fields::default());
        let none = read_fields(&mut text.as_bytes(), 1_000_000, CLAUDE, &[]);
        assert!(none.own.is_empty());
    }

    // the fields a moment asks to keep are kept as they came and the others are dropped; a broken input keeps none.
    #[test]
    fn only_the_fields_asked_for_are_kept() {
        let text = serde_json::json!({
            "cwd": dir_text(),
            "transcript_path": "/t.jsonl",
            "stop_hook_active": true,
            "last_assistant_message": "x".repeat(1000),
        })
        .to_string();
        let kept = |names: &[&str], text: &str| {
            read_fields(&mut text.as_bytes(), 1_000_000, CLAUDE, names).own
        };
        let some = kept(&["transcript_path", "stop_hook_active", "agent_id"], &text);
        assert_eq!(some.len(), 2);
        assert_eq!(some.get("transcript_path"), Some(&Value::from("/t.jsonl")));
        assert_eq!(some.get("stop_hook_active"), Some(&Value::Bool(true)));
        assert!(kept(&[], &text).is_empty());
        assert!(kept(&["transcript_path"], "not json").is_empty());
        assert!(kept(&["transcript_path"], &format!("{text} x")).is_empty());
    }
}
