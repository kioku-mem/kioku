//! The watch of Codex. When the person says something that sounds like a correction or a decision, or many messages of
//! the person pass, and the caller wrote nothing in the house since then, the answer of `user-prompt-submit` carries one
//! line for the model alone. It follows the rules of the watch of Claude Code and shares its pieces: whether something
//! was written is asked to the house, and the record of Codex is read only to count the messages of the person. The
//! message that has just arrived comes in the input as `prompt`, and it counts first. It writes only the mark of when its
//! count began, and every failure of it is silence.

use crate::hook::Outcome;
use crate::hook_claude_code::shared::{
    CORRECTIONS, DECISIONS, Looked, START, WATCH_LINE, WATCH_REACH, WATCH_REST, clean, count,
    cutoff, last, load, parse, speaks, text_with,
};
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::hook_stop::{record_path, writer};
use crate::nucleus_disk::Folder;
use crate::session::{declared_agent, declared_session, locate_home};
use crate::transcript_codex::person_texts;
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Instant;

/// The fields of the input that the moment reads besides the folder and the session.
pub(super) const FIELDS: &[&str] = &["transcript_path", "prompt"];
/// The sentence that goes before the quotes: the phrases of the house are of corrections and of decisions.
pub(super) const QUOTES_HEAD: &str = " These may hold a correction or a decision: ";
/// The words that make a line of the record worth parsing.
const NEEDLES: [&[u8]; 2] = [b"\"message\"", b"\"compacted\""];
/// How a line of the agent says what it is, in the bytes of a line that is too long to parse.
const ASSISTANT: &[u8] = b"\"role\":\"assistant\"";

/// The work of the moment: the context with the line of the watch, or an empty object.
pub(super) fn work(given: &Work<'_>) -> Outcome {
    let line = line(given.fields, cutoff(given), given.ends);
    Outcome::Made(line.map_or_else(
        || Value::Object(Map::new()),
        |text| json!({ "hookSpecificOutput": { "additionalContext": text } }),
    ))
}

/// The line of the watch for a call with `fields`, or `None` when the watch has nothing to say or cannot work. The look
/// back ends at `stop`, and nothing is said once the deadline of the moment is over, at `ends`.
fn line(fields: &Fields, stop: Instant, ends: Instant) -> Option<String> {
    let name = declared_agent().ok()??;
    let (store, _) = writer(&name)?;
    let record = record_path(fields.own.get("transcript_path")?)?;
    let home = locate_home().ok()?;
    let folder = Folder::of(&home).ok()?;
    let session = declared_session()?;
    let began = count(&folder, &session, &store)?;
    let written = last(&store, &name, &began, &folder, &session).ok()?;
    let after = written.as_ref().map(|write| write.at.as_str());
    let mut looked = look(&record, after, stop)?;
    if let Some(prompt) = fields.own_text("prompt").and_then(clean) {
        looked.messages.insert(0, prompt);
    }
    let phrases = load(&home, CORRECTIONS).with(load(&home, DECISIONS));
    let (said, quotes) = speaks(&looked, &phrases)?;
    if Instant::now() >= ends {
        return None;
    }
    Some(text_with(
        START,
        QUOTES_HEAD,
        said,
        written.as_ref(),
        ("session", &began.began),
        &quotes,
    ))
}

/// The text of a message of the person in a line of the record: its blocks, each cleaned, joined with a blank.
fn message_of(payload: &Map<String, Value>) -> Option<String> {
    let kept: Vec<String> = person_texts(payload)
        .into_iter()
        .filter_map(clean)
        .collect();
    (!kept.is_empty()).then(|| kept.join(" "))
}

/// Whether a message that is not of the agent holds the beginning of a line of the watch: Codex keeps what a hook added
/// as a message of its own.
fn is_its_own(payload: &Map<String, Value>) -> bool {
    payload.get("role").and_then(Value::as_str) != Some("assistant")
        && payload
            .get("content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .any(|text| text.contains(START))
}

/// Reads the record of Codex at `path` from its end. A message of the person counts when the agent answered after it,
/// so that the message of this turn, if the record already holds it, is not counted twice. `after` is the time of the
/// last write of the caller: a message from then or before it, or with no time, ends the look; a compact ends it too, and
/// a line of the watch ends it as one that rests when it is too near. `None` when the record cannot be opened or `until`
/// comes before the look is over.
fn look(path: &Path, after: Option<&str>, until: Instant) -> Option<Looked> {
    let mut found = Looked::default();
    let mut answered = false;
    for bytes in LinesFromEnd::open(path)? {
        if Instant::now() >= until {
            return None;
        }
        let has = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
        if bytes.len() > WATCH_LINE {
            answered |= has(ASSISTANT);
            continue;
        }
        if !NEEDLES.iter().any(|needle| has(needle)) {
            continue;
        }
        let Some(object) = parse(&bytes) else {
            continue;
        };
        if object.get("type").and_then(Value::as_str) == Some("compacted") {
            break;
        }
        let Some(payload) = object.get("payload").and_then(Value::as_object) else {
            continue;
        };
        if payload.get("type").and_then(Value::as_str) != Some("message") {
            continue;
        }
        if payload.get("role").and_then(Value::as_str) == Some("assistant") {
            answered = true;
            continue;
        }
        if is_its_own(payload) {
            found.rested = found.messages.len() < WATCH_REST;
            break;
        }
        let Some(text) = message_of(payload).filter(|_| answered) else {
            continue;
        };
        if let Some(write) = after {
            let at = object.get("timestamp").and_then(Value::as_str);
            if at.is_none_or(|at| at <= write) {
                break;
            }
        }
        found.messages.push(text);
        if found.messages.len() >= WATCH_REACH {
            break;
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook_claude_code::shared::template;

    fn message(role: &str, text: &str, at: &str) -> Value {
        json!({"timestamp": at, "type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": "input_text", "text": text}]}})
    }

    fn looked(name: &str, lines: &[Value], after: Option<&str>) -> Looked {
        let path = std::env::temp_dir().join(format!(
            "kioku-codex-watch-{}-{name}.jsonl",
            std::process::id()
        ));
        let text: String = lines.iter().map(|line| line.to_string() + "\n").collect();
        std::fs::write(&path, text).expect("a record");
        let far = Instant::now()
            .checked_add(std::time::Duration::from_secs(30))
            .expect("a time");
        let found = look(&path, after, far).expect("looked");
        std::fs::remove_file(&path).ok();
        found
    }

    // the messages of the person that the agent answered count, the newest first; the one that was not answered yet, the
    // harness and the messages from before the last write do not.
    #[test]
    fn the_answered_messages_of_the_person_count() {
        let lines = [
            message("user", "old", "2026-12-20T09:00:00.000Z"),
            message("assistant", "ok", "2026-12-20T09:00:01.000Z"),
            message("user", "<environment_context>x", "2026-12-20T09:05:00.000Z"),
            message("user", "first", "2026-12-20T10:00:00.000Z"),
            message("assistant", "ok", "2026-12-20T10:00:01.000Z"),
            message("user", "second", "2026-12-20T10:01:00.000Z"),
            message("assistant", "ok", "2026-12-20T10:01:01.000Z"),
            message("user", "not answered yet", "2026-12-20T10:02:00.000Z"),
        ];
        let all = looked("all", &lines, None);
        assert_eq!(all.messages, ["second", "first", "old"]);
        assert!(!all.rested);
        let since = looked("since", &lines, Some("2026-12-20T09:30:00.000Z"));
        assert_eq!(since.messages, ["second", "first"]);
    }

    // a line of the watch ends the look, and rests when it is too near; a compact ends it too.
    #[test]
    fn a_line_of_the_watch_and_a_compact_end_the_look() {
        let line = format!("{START} 3 messages of the person");
        let lines = [
            message("user", "before", "2026-12-20T09:00:00.000Z"),
            message("assistant", "ok", "2026-12-20T09:00:01.000Z"),
            message("developer", &line, "2026-12-20T09:01:00.000Z"),
            message("user", "after", "2026-12-20T10:00:00.000Z"),
            message("assistant", "ok", "2026-12-20T10:00:01.000Z"),
        ];
        let rested = looked("rested", &lines, None);
        assert_eq!(rested.messages, ["after"]);
        assert!(rested.rested);
        let compact = [
            message("user", "before", "2026-12-20T09:00:00.000Z"),
            message("assistant", "ok", "2026-12-20T09:00:01.000Z"),
            json!({"type": "compacted", "payload": {"message": ""}}),
            message("user", "after", "2026-12-20T10:00:00.000Z"),
            message("assistant", "ok", "2026-12-20T10:00:01.000Z"),
        ];
        let found = looked("compact", &compact, None);
        assert_eq!(found.messages, ["after"]);
        assert!(!found.rested);
    }

    // the page of the moments of Codex carries the line as the program builds it, with a write and the quotes, and with no
    // write.
    #[test]
    fn the_page_carries_the_two_forms_of_the_line() {
        let page = include_str!("../../../../docs/reference/hooks-codex.md");
        assert!(page.contains(&template(START, QUOTES_HEAD, "session", true)));
        assert!(page.contains(&template(START, QUOTES_HEAD, "session", false)));
    }
}
