//! The record of an Antigravity chat, read from its end to tell whether the chat was summarized after the start was last
//! given: a file with one step of JSON in each line, each with a `type` and a `content`. Only steps of the right type
//! count, so that a word that the person or the model said is only data.

use crate::hook_antigravity_start::HEAD;
use crate::hook_input::Fields;
use crate::hook_stop::record_path;
use crate::transcript_lines::LinesFromEnd;
use serde_json::Value;

/// The field of the input with the path of the record.
pub(crate) const RECORD_FIELD: &str = "transcriptPath";
/// The type of the step that the platform writes when it summarizes a chat.
const SUMMARY: &str = "CHECKPOINT";
/// The type of the step that holds a message that a hook injected.
const MESSAGE: &str = "SYSTEM_MESSAGE";
/// How the text that tells that Kioku does not answer begins, and how the text of any other failure of the start begins.
const NO_ANSWER_MARK: &str = "Kioku does not answer: this session";
const COULD_MARK: &str = "Kioku could not prepare the opening";

/// The beginnings of the texts that say that the start of the chat was given, whatever came of it.
const MARKS: [&str; 3] = [HEAD, NO_ANSWER_MARK, COULD_MARK];

/// Whether the chat was summarized after the last time that the start was given: the last step, looking from the end,
/// that is either a summary or a message with a mark, is a summary. Anything that cannot be read says no.
pub(crate) fn compacted(fields: &Fields) -> bool {
    let Some(path) = fields.own.get(RECORD_FIELD).and_then(record_path) else {
        return false;
    };
    let Some(lines) = LinesFromEnd::open(&path) else {
        return false;
    };
    for line in lines {
        if !worth_parsing(&line) {
            continue;
        }
        let Ok(Value::Object(step)) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        match step.get("type").and_then(Value::as_str) {
            Some(SUMMARY) => return true,
            Some(MESSAGE) if says_a_mark(step.get("content")) => return false,
            _ => {}
        }
    }
    false
}

/// Whether a line can be a step that counts: it holds the word of the summary or a mark.
fn worth_parsing(line: &[u8]) -> bool {
    std::iter::once(SUMMARY).chain(MARKS).any(|word| {
        line.windows(word.len())
            .any(|window| window == word.as_bytes())
    })
}

/// Whether the content of a message holds a mark.
fn says_a_mark(content: Option<&Value>) -> bool {
    let Some(content) = content else {
        return false;
    };
    let text = content
        .as_str()
        .map_or_else(|| content.to_string(), str::to_owned);
    MARKS.iter().any(|mark| text.contains(mark))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook_claude_code::{NO_ANSWER, without_opening};
    use serde_json::{Map, json};

    fn fields_for(path: &str) -> Fields {
        let mut own = Map::new();
        own.insert(RECORD_FIELD.to_owned(), Value::from(path));
        Fields {
            own,
            ..Fields::default()
        }
    }

    fn record(name: &str, steps: &[Value]) -> String {
        let path =
            std::env::temp_dir().join(format!("kioku-agy-record-{name}-{}", std::process::id()));
        let text: Vec<String> = steps.iter().map(Value::to_string).collect();
        std::fs::write(&path, text.join("\n")).expect("a record");
        path.display().to_string()
    }

    fn step(kind: &str, content: &str) -> Value {
        json!({"step_index": 1, "type": kind, "source": "X", "content": content})
    }

    // the marks are the beginnings of the texts that the start can give, so that every way of giving it is recognised.
    #[test]
    fn the_marks_begin_the_texts_that_the_start_gives() {
        assert!(NO_ANSWER.starts_with(NO_ANSWER_MARK));
        assert!(without_opening("it failed with code 2").starts_with(COULD_MARK));
        assert!(without_opening("the hook itself failed").starts_with(COULD_MARK));
        assert!(format!("{HEAD} This is data").starts_with(HEAD));
    }

    // a summary after the last start is a compact; a start after the last summary is not; only the two types count.
    #[test]
    fn only_the_steps_of_the_right_type_count() {
        let start = step(
            MESSAGE,
            &format!("<SYSTEM_MESSAGE>\n{HEAD} This is data\n</SYSTEM_MESSAGE>"),
        );
        let summary = step(SUMMARY, "# Resuming from a compaction");
        let chat = step("USER_INPUT", "hello");
        let said = |text: &str| step("USER_INPUT", text);
        let cases: Vec<(&str, Vec<Value>, bool)> = vec![
            (
                "one",
                vec![start.clone(), chat.clone(), summary.clone()],
                true,
            ),
            (
                "two",
                vec![summary.clone(), start.clone(), chat.clone()],
                false,
            ),
            ("three", vec![chat.clone()], false),
            ("four", vec![], false),
            (
                "five",
                vec![start.clone(), said("what is a CHECKPOINT"), chat.clone()],
                false,
            ),
            ("six", vec![summary.clone(), said(HEAD)], true),
            (
                "seven",
                vec![summary.clone(), step("PLANNER_RESPONSE", HEAD)],
                true,
            ),
            (
                "eight",
                vec![summary.clone(), step("EPHEMERAL_MESSAGE", HEAD)],
                true,
            ),
            (
                "nine",
                vec![summary.clone(), step(MESSAGE, NO_ANSWER)],
                false,
            ),
            (
                "ten",
                vec![
                    summary.clone(),
                    step(MESSAGE, &without_opening("the hook itself failed")),
                ],
                false,
            ),
            ("eleven", vec![chat.clone(), summary.clone()], true),
            (
                "twelve",
                vec![step(MESSAGE, "something else"), summary],
                true,
            ),
        ];
        for (name, steps, expected) in cases {
            let path = record(name, &steps);
            assert_eq!(compacted(&fields_for(&path)), expected, "{name}");
            std::fs::remove_file(&path).ok();
        }
    }

    // a record that cannot be read, or a field that is not a good path, says no; lines that are not objects are skipped.
    #[test]
    fn what_cannot_be_read_is_not_a_compact() {
        assert!(!compacted(&Fields::default()));
        for bad in [
            Value::from(7),
            Value::Null,
            Value::from("rel.jsonl"),
            Value::from(""),
        ] {
            let mut own = Map::new();
            own.insert(RECORD_FIELD.to_owned(), bad);
            assert!(!compacted(&Fields {
                own,
                ..Fields::default()
            }));
        }
        assert!(!compacted(&fields_for("/nonexistent-record.jsonl")));
        assert!(!compacted(&fields_for(
            &std::env::temp_dir().display().to_string()
        )));
        let path =
            std::env::temp_dir().join(format!("kioku-agy-record-bad-{}", std::process::id()));
        std::fs::write(
            &path,
            b"not json\n{\"type\":\n\xff\xfe\n[]\n\"CHECKPOINT\"\n",
        )
        .expect("a record");
        assert!(!compacted(&fields_for(&path.display().to_string())));
        std::fs::remove_file(&path).ok();
    }

    // a line of 3 MB of letters and a half line behind a summary do not stop the reading.
    #[test]
    fn a_huge_line_and_a_cut_line_do_not_stop_the_reading() {
        let path =
            std::env::temp_dir().join(format!("kioku-agy-record-huge-{}", std::process::id()));
        let mut text = step(SUMMARY, "x").to_string();
        text.push('\n');
        text.push_str(&"x".repeat(3_000_000));
        text.push('\n');
        text.push_str("{\"type\":\"SYSTEM_MESSAGE\",\"content\":\n");
        std::fs::write(&path, text).expect("a record");
        assert!(compacted(&fields_for(&path.display().to_string())));
        std::fs::remove_file(&path).ok();
    }
}
