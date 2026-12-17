//! The warning of a full window. In the moment that runs when the person writes and in the one that runs after a batch of
//! tools, once for each session, when what is used of the context reaches ninety percent of the threshold at which the
//! platform compacts, the model is told that little room is left and where the notes of the session are written.

use super::figures::{PERCENT_WHOLE, PROMPT_EVENT, WARN_PERCENT};
use super::settings::load;
use super::threshold::{Seen, compact_threshold};
use super::{mark, tail, watch};
use crate::hook::{Moment, Outcome};
use crate::hook_antigravity_watch::{Watching, begin};
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::nucleus_disk::Folder;
use crate::session::{
    Call, current_dir, declared_agent, declared_session, locate_home, open_store, within,
};
use kioku_core::AgentKind;
use serde_json::{Map, Value};
use std::path::PathBuf;

/// The fields of the input that the moment of the person reads besides the folder and the session.
pub(super) const PROMPT_FIELDS: &[&str] = &["transcript_path", "agent_id", "prompt"];
/// The fields of the input that the moment after a batch of tools reads besides the folder and the session.
pub(super) const BATCH_FIELDS: &[&str] = &["transcript_path", "agent_id", "tool_calls"];

/// What the model reads when the agent works with the owner of the house.
pub(crate) const FOR_OWNER: &str = "Little room is left before the context compacts. What is not written in the notes of this session is lost with the compact, and the owner of the house has to say it again: how you work together now, what is left to check (the owner's, a worker's or yours) and what is not verified yet. If the notes are up to date, nothing is lost. They are read with `kioku session show` and written with `kioku session agree <key> <text>` or `kioku session pending <key> <text>`.";
/// What the model reads when the agent is a worker.
pub(crate) const FOR_WORKER: &str = "Little room is left before the context compacts. What is not written in the notes of this session is lost with the compact, and whoever gave you the job has to say it again: how you work together now, what is left to check (theirs, another worker's or yours) and what is not verified yet. If the notes are up to date, nothing is lost. They are read with `kioku session show` and written with `kioku session agree <key> <text>` or `kioku session pending <key> <text>`.";

/// Which of the two moments is working.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Prompt,
    Batch,
}

/// The work of the moment that runs when the person writes.
pub(super) fn prompt_work(given: &Work<'_>) -> Outcome {
    work(given, Kind::Prompt)
}

/// The work of the moment that runs after a batch of tools.
pub(super) fn batch_work(given: &Work<'_>) -> Outcome {
    work(given, Kind::Batch)
}

/// Begins the watch of the moment that runs when the person writes, on its own thread and with the call of the hook; the
/// other moment has no watch.
fn watching(given: &Work<'_>) -> Option<Watching> {
    if given.moment.event != PROMPT_EVENT {
        return None;
    }
    let (fields, ends, stop) = (given.fields.clone(), given.ends, watch::cutoff(given));
    let call = Call {
        dir: fields.dir.clone(),
        session: fields.session.clone(),
    };
    Some(begin(stop, move || {
        within(call, || watch::line(&fields, stop, ends))
    }))
}

/// What the moments say: the warning of the window, which leaves its mark, and the line of the watch, which leaves
/// nothing. They are independent: the watch looks on its own thread while the warning is decided, each one behind its
/// own `catch_unwind`, so that one that fails does not silence the other and what one has to say does not depend on the
/// other. The line of the watch is waited for until the watch had to stop and no longer, so that a record that is slow
/// to read never costs the moment its warning. When both speak, the context is the warning, a line break and the line
/// of the watch.
fn work(given: &Work<'_>, kind: Kind) -> Outcome {
    let watching = watching(given);
    let warned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decide(given, kind)))
        .ok()
        .flatten();
    let watched = watching.and_then(Watching::line);
    match (warned, watched) {
        (Some((text, record)), Some(line)) => Outcome::Recorded {
            text: format!("{text}\n{line}"),
            record,
        },
        (Some((text, record)), None) => Outcome::Recorded { text, record },
        (None, Some(line)) => Outcome::Made(serde_json::json!({
            "hookSpecificOutput": { "additionalContext": line }
        })),
        (None, None) => Outcome::Made(Value::Object(Map::new())),
    }
}

/// The answer of the moments: only the event and the context when there is something to say, and an empty object
/// otherwise.
pub(super) fn answer(moment: &Moment, outcome: &Outcome) -> Value {
    let said = match outcome {
        Outcome::Recorded { text, .. } => Some(text.as_str()),
        Outcome::Made(value) => value
            .pointer("/hookSpecificOutput/additionalContext")
            .and_then(Value::as_str),
        _ => None,
    };
    match said {
        Some(text) => serde_json::json!({
            "hookSpecificOutput": { "hookEventName": moment.event, "additionalContext": text }
        }),
        None => Value::Object(Map::new()),
    }
}

/// The path of the record: a text that is an absolute path, or that begins with `~/` and is resolved with `HOME`.
fn record_path(value: &Value) -> Option<PathBuf> {
    let text = value.as_str()?;
    let path = match text.strip_prefix("~/") {
        Some(rest) => {
            PathBuf::from(std::env::var_os("HOME").filter(|home| !home.is_empty())?).join(rest)
        }
        None => PathBuf::from(text),
    };
    path.is_absolute().then_some(path)
}

/// Whether the input is the one of a subagent: only an `agent_id` that is a text that is not empty says it.
fn of_a_subagent(kept: &Map<String, Value>) -> bool {
    matches!(kept.get("agent_id"), Some(Value::String(id)) if !id.is_empty())
}

/// Whether `used` reaches ninety percent of `threshold`, with whole numbers and no rounding.
fn reaches(used: u64, threshold: u64) -> bool {
    let left = u128::from(used).checked_mul(PERCENT_WHOLE);
    let right = u128::from(threshold).checked_mul(WARN_PERCENT);
    matches!((left, right), (Some(left), Some(right)) if left >= right)
}

/// Adds to the estimate what the input carries and the record may not have yet: the prompt of the person, or the answers
/// of the tools of the batch that the record does not hold under their id.
fn add_input(found: &mut tail::Tail, fields: &Fields, kind: Kind) {
    if kind == Kind::Prompt {
        if let Some(prompt) = fields.own_text("prompt") {
            found.estimate.add_text(prompt);
        }
        return;
    }
    let calls = fields.own.get("tool_calls").and_then(Value::as_array);
    for call in calls.into_iter().flatten().filter_map(Value::as_object) {
        let id = call.get("tool_use_id").and_then(Value::as_str);
        if id.is_some_and(|id| !id.is_empty() && found.ids.contains(id)) {
            continue;
        }
        if let Some(response) = call.get("tool_response") {
            found.estimate.count(response);
        }
    }
}

/// Whether the caller is a worker: only what the house says about it counts, and what cannot be read is an agent.
fn caller_is_worker() -> bool {
    let Ok(Some(name)) = declared_agent() else {
        return false;
    };
    let Ok((_, store)) = open_store() else {
        return false;
    };
    store
        .agent(&name)
        .is_ok_and(|agent| agent.kind == AgentKind::Worker)
}

/// The text of the warning and the mark that remembers it, when it is time to warn.
fn decide(given: &Work<'_>, kind: Kind) -> Option<(String, PathBuf)> {
    let fields = given.fields;
    if of_a_subagent(&fields.own) {
        return None;
    }
    let session = declared_session()?;
    let home = locate_home().ok()?;
    let folder = Folder::of(&home).ok()?;
    let record = record_path(fields.own.get("transcript_path")?)?;
    let mut found = tail::read(&record)?;
    add_input(&mut found, fields, kind);
    let env = |name: &str| std::env::var(name).ok();
    let settings = load(&env, current_dir().ok().as_deref());
    let seen = Seen {
        model: found.model.as_deref(),
        cut: found.cut,
    };
    let threshold = compact_threshold(&env, &settings, seen)?;
    if !reaches(found.used(), threshold) {
        return None;
    }
    let text = if caller_is_worker() {
        FOR_WORKER
    } else {
        FOR_OWNER
    };
    let made = mark::leave(&folder, &session)?;
    if given.is_late() {
        std::fs::remove_file(&made).ok();
        return None;
    }
    Some((text.to_owned(), made))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Inner, Platform, serve, silence_panics};
    use crate::hook_input::FieldNames;
    use crate::hook_own::Own;
    use crate::session::{Call, within};
    use crate::test_child::{is_child, rerun};
    use serde_json::json;

    fn exploding(_: &Work<'_>) -> Outcome {
        panic!("this must not be written");
    }

    static PANICKING: Platform = Platform {
        name: "claude-code",
        fields: FieldNames {
            dir: "cwd",
            session: "session_id",
        },
        moments: &[BLOWING_UP],
    };

    const BLOWING_UP: Moment = Moment {
        name: "user-prompt-submit",
        event: "UserPromptSubmit",
        inner: &[],
        input_cap: 1024,
        default_deadline: 5,
        hook_timeout: 10,
        answer,
        own: Some(Own {
            fields: PROMPT_FIELDS,
            work: exploding,
        }),
    };

    fn nothing(_: &[&str]) -> Inner {
        Inner {
            code: 0,
            out: String::new(),
            err: String::new(),
        }
    }

    // the hook itself failing (a panic inside the work) is an empty object, status 0 and nothing on the errors: the test
    // program runs again as a child process whose work falls on purpose.
    #[test]
    fn a_panic_inside_is_an_empty_object_and_nothing_on_the_errors() {
        let name = "hook_claude_code::warning::tests::a_panic_inside_is_an_empty_object_and_nothing_on_the_errors";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            assert!(
                done.stderr.is_empty(),
                "{:?}",
                String::from_utf8_lossy(&done.stderr)
            );
            let said = String::from_utf8_lossy(&done.stdout);
            assert!(said.contains("{}"), "{said}");
            return;
        }
        silence_panics();
        serve(
            &PANICKING,
            &BLOWING_UP,
            nothing,
            Box::new(std::io::empty()),
            &mut std::io::stdout(),
        )
        .expect("the answer is written");
    }

    // the answer has only the event and the context when there is a warning, and nothing else is ever said.
    #[test]
    fn the_answer_is_the_context_or_an_empty_object() {
        let said = answer(
            &BLOWING_UP,
            &Outcome::Recorded {
                text: "text".to_owned(),
                record: PathBuf::from("/unused"),
            },
        );
        assert_eq!(
            said,
            json!({"hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "additionalContext": "text"}})
        );
        for outcome in [
            Outcome::NoAnswer("x".to_owned()),
            Outcome::TooLate(5),
            Outcome::Failed {
                code: 2,
                line: "x".to_owned(),
            },
            Outcome::HookFailed,
            Outcome::Delivered("x".to_owned()),
            Outcome::Made(json!({"systemMessage": "x"})),
        ] {
            assert_eq!(answer(&BLOWING_UP, &outcome).to_string(), "{}");
        }
    }

    // ninety percent with whole numbers: the lowest count that reaches it warns, one less does not, and nothing overflows.
    #[test]
    fn ninety_percent_is_exact_and_does_not_overflow() {
        assert!(reaches(360_000, 400_000));
        assert!(!reaches(359_999, 400_000));
        assert!(reaches(360_001, 400_001));
        assert!(!reaches(360_000, 400_001));
        assert!(reaches(0, 0));
        assert!(reaches(u64::MAX, u64::MAX));
        assert!(!reaches(u64::MAX / 2, u64::MAX));
        assert!(reaches(u64::MAX, 1));
    }

    // the record is a text that is an absolute path, or that begins with `~/` and is resolved with the home of the process.
    #[test]
    fn the_record_is_an_absolute_path_or_one_with_a_tilde() {
        assert_eq!(
            record_path(&json!("/a/b.jsonl")),
            Some(PathBuf::from("/a/b.jsonl"))
        );
        for bad in [
            json!("rel.jsonl"),
            json!("./rel.jsonl"),
            json!(""),
            json!("~"),
            json!("~x/a"),
            json!(null),
            json!(5),
            json!(true),
        ] {
            assert_eq!(record_path(&bad), None, "{bad}");
        }
    }

    // only a text that is not empty is the `agent_id` of a subagent.
    #[test]
    fn only_a_text_with_something_in_it_is_a_subagent() {
        let kept = |value: Value| value.as_object().cloned().unwrap_or_default();
        assert!(of_a_subagent(&kept(json!({"agent_id": "a1"}))));
        for bad in [
            json!({"agent_id": ""}),
            json!({"agent_id": 5}),
            json!({"agent_id": null}),
            json!({"agent_id": ["a"]}),
            json!({}),
        ] {
            assert!(!of_a_subagent(&kept(bad)));
        }
    }

    // the two texts say facts: no order, nothing outside ASCII, no bar, no slash, no name of the variable of the house, and
    // only the one for a worker is free of the word owner.
    #[test]
    fn the_texts_say_facts() {
        for (text, worker) in [(FOR_OWNER, false), (FOR_WORKER, true)] {
            for order in [
                "Tell ",
                "tell ",
                "Do not ",
                "do not ",
                "Don't",
                "Please",
                "must",
                "mandatory",
                "required",
                "obligatory",
                "Never ",
                "Always ",
                "Remember",
                "Make sure",
                "Ask ",
            ] {
                assert!(!text.contains(order), "{order}: {text}");
            }
            assert!(text.bytes().all(|byte| (0x20..=0x7e).contains(&byte)));
            assert!(!text.contains('|') && !text.contains('/') && !text.contains("KIOKU_HOME"));
            assert!(text.chars().count() < 1500);
            assert!(text.starts_with("Little room is left before the context compacts."));
            assert_eq!(text.contains("owner"), !worker);
            assert_eq!(text.contains("whoever gave you the job"), worker);
            for command in [
                "kioku session show",
                "kioku session agree",
                "kioku session pending",
            ] {
                assert!(text.contains(command), "{command}");
            }
        }
    }

    /// The record of a conversation whose last message used far more than the threshold, in a folder of the test that is
    /// also a house (it has a `.kioku` folder), and the path of the mark of the session `late-1`.
    fn full_house(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("kioku-warning-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join(".kioku")).expect("a house");
        let line = json!({
            "type": "assistant",
            "isSidechain": false,
            "message": {
                "id": "m", "model": "claude-opus-5-5", "role": "assistant",
                "content": [{"type": "text", "text": "x"}],
                "usage": {"input_tokens": 2, "cache_creation_input_tokens": 1000,
                          "cache_read_input_tokens": 989_000, "output_tokens": 100},
            },
        });
        let record = dir.join("record.jsonl");
        std::fs::write(&record, format!("{line}\n")).expect("a record");
        let mark = Folder::of(&dir).expect("a house").warned("late-1");
        (dir, record, mark)
    }

    /// Runs `decide` for the moment of the person, in the call of the session `late-1` inside `dir`, with a deadline that
    /// ends `ends` from now (zero is a deadline that is over).
    fn decided(
        dir: &std::path::Path,
        record: &std::path::Path,
        ends: std::time::Duration,
    ) -> Option<PathBuf> {
        let mut own = Map::new();
        own.insert(
            "transcript_path".to_owned(),
            json!(record.display().to_string()),
        );
        let fields = Fields {
            dir: Some(dir.to_path_buf()),
            session: Some("late-1".to_owned()),
            own,
        };
        let work = Work {
            moment: &BLOWING_UP,
            fields: &fields,
            stage: nothing,
            ends: std::time::Instant::now().checked_add(ends).expect("a time"),
            seconds: 5,
        };
        let call = Call {
            dir: Some(dir.to_path_buf()),
            session: Some("late-1".to_owned()),
        };
        within(call, || decide(&work, Kind::Prompt)).map(|(_, mark)| mark)
    }

    // a deadline that is over when the mark has been left takes the mark away and says nothing: with everything else
    // asking for the warning, there is no warning and no mark; the same call with time left warns and leaves the mark. The
    // test runs again as a child process with a clean environment, so that nothing of the real one changes the threshold.
    #[test]
    fn a_deadline_that_is_over_leaves_no_warning_and_no_mark() {
        let name = "hook_claude_code::warning::tests::a_deadline_that_is_over_leaves_no_warning_and_no_mark";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(
                done.status.success(),
                "{}{}",
                String::from_utf8_lossy(&done.stdout),
                String::from_utf8_lossy(&done.stderr)
            );
            return;
        }
        let (dir, record, mark) = full_house("late");
        let left = std::time::Duration::from_secs(300);
        let warned = decided(&dir, &record, left);
        assert_eq!(warned.as_deref(), Some(mark.as_path()));
        assert!(mark.exists(), "the mark of a warning that is given stays");
        std::fs::remove_file(&mark).expect("the mark goes");
        let late = decided(&dir, &record, std::time::Duration::ZERO);
        assert_eq!(late, None, "no warning when the deadline is over");
        assert!(!mark.exists(), "a late warning leaves no mark");
        std::fs::remove_dir_all(&dir).ok();
    }

    // the page of the moments of Claude Code carries a copy of each text, so that a hookup and a reader can compare.
    #[test]
    fn the_page_carries_the_two_texts() {
        let page = include_str!("../../../../docs/reference/hooks-claude-code.md");
        assert!(page.contains(FOR_OWNER));
        assert!(page.contains(FOR_WORKER));
    }
}
