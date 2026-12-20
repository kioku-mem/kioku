//! The platform `OpenCode`: the names of the fields of its input and its table of moments. `OpenCode` has no hooks that
//! run a command: its plugin runs each moment and puts what it answers in the head of the model. `session-start` is the
//! one of `claude-code session-start` (the opening of the folder); `session-compact` gives back the ladder and the notes
//! of the session after a compact, as `claude-code session-start-compact` does; `session-end` files the notes of the
//! session away when the session is deleted, as `claude-code session-end` does; and `reminder` says once that work was
//! written without Kioku. Every answer is one object with `additionalContext` and, when the person has something to read,
//! `systemMessage`, or the empty object when there is nothing to say.

use crate::hook::{Moment, Outcome, Platform};
use crate::hook_claude_code::texts;
use crate::hook_compact::{caller_is_worker, end_answer, end_work, gather};
use crate::hook_input::FieldNames;
use crate::hook_opencode_reminder as reminder;
use crate::hook_own::{Own, Work};
use crate::session::declared_session;
use serde_json::{Map, Value};

/// The table of `OpenCode`.
pub(crate) static PLATFORM: Platform = Platform {
    name: "opencode",
    fields: FieldNames {
        dir: "cwd",
        session: "sessionID",
    },
    moments: &[SESSION_START, SESSION_COMPACT, SESSION_END, REMINDER],
};

/// When a chat begins: the opening of the memory of the folder, as context for the model. The platform has no event
/// name for it, so the event is empty and the answer carries none; the input may be 1 MiB; the hook takes 20 seconds and
/// the plugin waits for it 30.
const SESSION_START: Moment = Moment {
    name: "session-start",
    event: "",
    inner: &["brief"],
    input_cap: 1_048_576,
    default_deadline: 20,
    hook_timeout: 30,
    answer: session_start,
    own: None,
};

/// After a compact: the ladder and the notes of the session, which the plugin asks for once after each compact. The
/// input may be 1 MiB; the hook takes 20 seconds and the plugin waits for it 30.
const SESSION_COMPACT: Moment = Moment {
    name: "session-compact",
    event: "",
    inner: &["ladder"],
    input_cap: 1_048_576,
    default_deadline: 20,
    hook_timeout: 30,
    answer: compact_answer,
    own: Some(Own {
        fields: &[],
        work: compact_work,
    }),
};

/// When a session is deleted: its notes are filed away, and nothing is said. The input may be 1 MiB; the hook takes 3
/// seconds and the plugin waits for it 5, without holding anything up.
const SESSION_END: Moment = Moment {
    name: "session-end",
    event: "",
    inner: &[],
    input_cap: 1_048_576,
    default_deadline: 3,
    hook_timeout: 5,
    answer: end_answer,
    own: Some(Own {
        fields: &[],
        work: end_work,
    }),
};

/// Before a call to the model, when the plugin counted work written without Kioku: one text that says it, or nothing.
/// The input may be 1 MiB; the hook takes 3 seconds and the plugin waits for it 5.
const REMINDER: Moment = Moment {
    name: "reminder",
    event: "",
    inner: &[],
    input_cap: 1_048_576,
    default_deadline: 3,
    hook_timeout: 5,
    answer: reminder::answer,
    own: Some(Own {
        fields: reminder::FIELDS,
        work: reminder::work,
    }),
};

/// The answer of `session-start`: `additionalContext` and, when the person has something to read, `systemMessage`. No
/// other field. The texts are the ones that `claude-code session-start` gives for each outcome.
fn session_start(_: &Moment, outcome: &Outcome) -> Value {
    let (context, message) = texts(outcome);
    let mut answer = Map::new();
    answer.insert("additionalContext".to_owned(), Value::String(context));
    if let Some(text) = message {
        answer.insert("systemMessage".to_owned(), Value::String(text));
    }
    Value::Object(answer)
}

/// The own work of `session-compact`: nothing without a session; otherwise the ladder (not for a worker) and the notes,
/// as after a compact of Claude Code. The plugin calls it only after a compact, so there is no field that says how the
/// session started.
fn compact_work(work: &Work<'_>) -> Outcome {
    if declared_session().is_none() {
        return Outcome::Made(Value::Object(Map::new()));
    }
    gather(work, caller_is_worker())
}

/// The answer of `session-compact`: the texts of `claude-code session-start-compact` for each outcome, with what the model
/// reads in `additionalContext` and what the person reads in `systemMessage`, each only when there is one.
fn compact_answer(moment: &Moment, outcome: &Outcome) -> Value {
    let theirs = crate::hook_compact::compact_answer(moment, outcome);
    let mut answer = Map::new();
    if let Some(text) = theirs.pointer("/hookSpecificOutput/additionalContext") {
        answer.insert("additionalContext".to_owned(), text.clone());
    }
    if let Some(text) = theirs.get("systemMessage") {
        answer.insert("systemMessage".to_owned(), text.clone());
    }
    Value::Object(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook_compact::{HOOK_FAILED, TOO_LATE};

    fn moment(name: &str) -> &'static Moment {
        PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == name)
            .expect("the moment is in the table")
    }

    // the table has four moments, with the names of the fields of OpenCode and deadlines lower than the waits of the
    // plugin; only the opening runs one command inside without work of its own.
    #[test]
    fn the_table_has_its_four_moments() {
        assert_eq!(PLATFORM.name, "opencode");
        assert_eq!(
            (PLATFORM.fields.dir, PLATFORM.fields.session),
            ("cwd", "sessionID")
        );
        let rows: Vec<(&str, usize, u64, u64, bool)> = PLATFORM
            .moments
            .iter()
            .map(|row| {
                (
                    row.name,
                    row.input_cap,
                    row.default_deadline,
                    row.hook_timeout,
                    row.own.is_some(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("session-start", 1_048_576, 20, 30, false),
                ("session-compact", 1_048_576, 20, 30, true),
                ("session-end", 1_048_576, 3, 5, true),
                ("reminder", 1_048_576, 3, 5, true),
            ]
        );
        for row in PLATFORM.moments {
            assert!(row.default_deadline < row.hook_timeout, "{}", row.name);
            assert!(row.event.is_empty(), "{}", row.name);
        }
        assert_eq!(
            moment("reminder").own.as_ref().map(|own| own.fields),
            Some(reminder::FIELDS)
        );
    }

    // each outcome gives the two fields with the texts of claude-code, and nothing else.
    #[test]
    fn each_outcome_is_the_text_of_claude_code_in_two_fields() {
        let outcomes = [
            Outcome::Delivered("kioku ok | a\n".to_owned()),
            Outcome::NoAnswer("line".to_owned()),
            Outcome::TooLate(2),
            Outcome::Failed {
                code: 2,
                line: "x".to_owned(),
            },
            Outcome::HookFailed,
        ];
        for outcome in &outcomes {
            let value = session_start(&SESSION_START, outcome);
            let (context, message) = texts(outcome);
            assert_eq!(value["additionalContext"], context.as_str());
            assert_eq!(
                value.get("systemMessage").and_then(Value::as_str),
                message.as_deref()
            );
            assert_eq!(
                value.as_object().map(Map::len),
                Some(1 + usize::from(message.is_some()))
            );
            assert!(value.get("hookSpecificOutput").is_none());
        }
    }

    // after a compact the texts of claude-code arrive in the fields of opencode: the deadline and the hook that failed say
    // their fixed texts, and an empty answer stays empty.
    #[test]
    fn the_compact_has_the_texts_of_claude_code_in_two_fields() {
        let row = moment("session-compact");
        let late = (row.answer)(row, &Outcome::TooLate(7));
        assert_eq!(late["additionalContext"], TOO_LATE);
        assert_eq!(
            late["systemMessage"],
            "Kioku does not answer: the ladder and the notes of the session did not arrive in 7 s after the compact"
        );
        assert_eq!(late.as_object().map(Map::len), Some(2));
        let failed = (row.answer)(row, &Outcome::HookFailed);
        assert_eq!(failed["additionalContext"], HOOK_FAILED);
        let empty = Value::Object(Map::new());
        assert_eq!((row.answer)(row, &Outcome::Made(empty.clone())), empty);
        let made = serde_json::json!({"hookSpecificOutput": {"hookEventName": "", "additionalContext": "a"}});
        assert_eq!(
            (row.answer)(row, &Outcome::Made(made)),
            serde_json::json!({"additionalContext": "a"})
        );
    }

    // the end says `{}` whatever happened.
    #[test]
    fn the_end_always_says_nothing() {
        let row = moment("session-end");
        for outcome in [
            Outcome::TooLate(3),
            Outcome::HookFailed,
            Outcome::Made(Value::Null),
        ] {
            assert_eq!((row.answer)(row, &outcome), Value::Object(Map::new()));
        }
    }
}
