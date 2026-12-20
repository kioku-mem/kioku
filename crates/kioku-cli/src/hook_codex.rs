//! The platform Codex: the names of the fields of its input and its table of moments. Codex starts its hooks from
//! `hooks.json` with the same fields as Claude Code (`session_id`, `transcript_path`, `cwd`, `source`, `prompt`,
//! `stop_hook_active`), and takes the context for the model in `hookSpecificOutput.additionalContext`. `session-start`
//! puts the opening of the memory in the head of the model; `session-start-compact` leaves the pointer of the session on
//! every start and gives back the ladder and the notes after a compact; `user-prompt-submit` keeps watch over what the
//! person says that is not saved in Kioku; `stop` looks at the turn that just closed in the record of Codex and bounces
//! once when work was written and nothing moved the ladder. Codex has no `additionalContext` for `Stop`: the bounce is
//! `decision: block` with the notice as its `reason`, which Codex hands to the model as the next prompt.

mod watch;

use crate::hook::{Moment, Outcome, Platform};
use crate::hook_claude_code::session_start;
use crate::hook_claude_code::shared::{
    DEADLINE_SECONDS, HOOK_TIMEOUT_SECONDS, INPUT_CAP, context_answer,
};
use crate::hook_compact::{compact_answer, compact_work};
use crate::hook_input::FieldNames;
use crate::hook_own::{Own, Work};
use crate::hook_stop;
use crate::transcript_codex::read_span;
use serde_json::{Map, Value, json};

/// The table of Codex.
pub(crate) static PLATFORM: Platform = Platform {
    name: "codex",
    fields: FieldNames {
        dir: "cwd",
        session: "session_id",
    },
    moments: &[
        SESSION_START,
        SESSION_START_COMPACT,
        USER_PROMPT_SUBMIT,
        STOP,
    ],
};

/// When a session begins or is cleared: the opening of the memory of the folder, as context for the model. The input may
/// be 1 MiB; the hook takes 20 seconds and Codex waits for it 30.
const SESSION_START: Moment = Moment {
    name: "session-start",
    event: "SessionStart",
    inner: &["brief"],
    input_cap: 1_048_576,
    default_deadline: 20,
    hook_timeout: 30,
    answer: session_start,
    own: None,
};

/// On every start, with no matcher: the pointer from the process of the session to the session, and after a compact the
/// ladder and the notes of the session. It reads the field `source` besides the folder and the session.
const SESSION_START_COMPACT: Moment = Moment {
    name: "session-start-compact",
    event: "SessionStart",
    inner: &["ladder"],
    input_cap: 1_048_576,
    default_deadline: 20,
    hook_timeout: 30,
    answer: compact_answer,
    own: Some(Own {
        fields: &["source"],
        work: compact_work,
    }),
};

/// When the person writes a message: the watch. The input may be 32 MiB because it carries what the person pasted; the
/// hook takes 5 seconds and Codex waits for it 10.
const USER_PROMPT_SUBMIT: Moment = Moment {
    name: "user-prompt-submit",
    event: "UserPromptSubmit",
    inner: &[],
    input_cap: INPUT_CAP,
    default_deadline: DEADLINE_SECONDS,
    hook_timeout: HOOK_TIMEOUT_SECONDS,
    answer: context_answer,
    own: Some(Own {
        fields: watch::FIELDS,
        work: watch::work,
    }),
};

/// When the agent closes a turn: the input may be 8 MiB because it carries the last message of the agent whole; the hook
/// takes 5 seconds and Codex waits for it 10.
const STOP: Moment = Moment {
    name: "stop",
    event: "Stop",
    inner: &[],
    input_cap: 8_388_608,
    default_deadline: 5,
    hook_timeout: 10,
    answer: stop_answer,
    own: Some(Own {
        fields: hook_stop::KEEPS,
        work: stop_work,
    }),
};

/// The work of `stop`: the one of every platform, with the record of Codex.
fn stop_work(given: &Work<'_>) -> Outcome {
    hook_stop::work_with(given, read_span)
}

/// The answer of `stop`: `{}`, or `decision: block` with the notice as the reason. A failure of any kind is `{}`.
fn stop_answer(_: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Delivered(text) => json!({ "decision": "block", "reason": text }),
        _ => Value::Object(Map::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Inner, serve};

    fn row(name: &str) -> &'static Moment {
        PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == name)
            .expect("a row")
    }

    fn served(name: &str, inner: fn(&[&str]) -> Inner, input: &str) -> Value {
        let mut out = Vec::new();
        serve(
            &PLATFORM,
            row(name),
            inner,
            Box::new(std::io::Cursor::new(input.as_bytes().to_vec())),
            &mut out,
        )
        .expect("the answer is written");
        let text = String::from_utf8(out).expect("text");
        assert_eq!(text.matches('\n').count(), 1, "{text}");
        serde_json::from_str(&text).expect("JSON")
    }

    // the rows of the table: the event, the limit of the input, the deadline and the timeout that the hookup is told.
    #[test]
    fn the_table_has_the_four_moments_with_their_rows() {
        let names: Vec<&str> = PLATFORM.moments.iter().map(|moment| moment.name).collect();
        assert_eq!(
            names,
            [
                "session-start",
                "session-start-compact",
                "user-prompt-submit",
                "stop"
            ]
        );
        for (name, event, cap, deadline, timeout) in [
            ("session-start", "SessionStart", 1_048_576, 20, 30),
            ("session-start-compact", "SessionStart", 1_048_576, 20, 30),
            ("user-prompt-submit", "UserPromptSubmit", 33_554_432, 5, 10),
            ("stop", "Stop", 8_388_608, 5, 10),
        ] {
            let moment = row(name);
            assert_eq!(moment.event, event, "{name}");
            assert_eq!(moment.input_cap, cap, "{name}");
            assert_eq!(
                (moment.default_deadline, moment.hook_timeout),
                (deadline, timeout)
            );
        }
        assert_eq!(
            (PLATFORM.fields.dir, PLATFORM.fields.session),
            ("cwd", "session_id")
        );
    }

    // the opening is the text of brief in the context of SessionStart, the same answer as Claude Code's.
    #[test]
    fn the_opening_is_the_brief_in_the_context() {
        let value = served(
            "session-start",
            |_| Inner {
                code: 0,
                out: "kioku ok | a\n".to_owned(),
                err: String::new(),
            },
            r#"{"session_id":"s-1","transcript_path":null,"cwd":"/","hook_event_name":"SessionStart","model":"m","permission_mode":"default","source":"startup"}"#,
        );
        assert_eq!(
            value,
            json!({"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": "kioku ok | a"}})
        );
    }

    fn nothing(_: &[&str]) -> Inner {
        Inner {
            code: 0,
            out: String::new(),
            err: String::new(),
        }
    }

    // the input that Codex gives when the person writes, with a record that is not of Claude Code or no record, is an
    // empty object: the watch is silent and nothing breaks.
    #[test]
    fn a_prompt_with_any_record_is_answered_cleanly() {
        let record =
            std::env::temp_dir().join(format!("kioku-codex-prompt-{}.jsonl", std::process::id()));
        std::fs::write(
            &record,
            "{\"type\":\"session_meta\",\"payload\":{}}\nnot json\n",
        )
        .expect("a record");
        for path in [
            Value::from(record.display().to_string()),
            Value::Null,
            Value::from("relative"),
        ] {
            let input = json!({"session_id": "s-1", "turn_id": "t", "transcript_path": path, "cwd": "/",
                "hook_event_name": "UserPromptSubmit", "model": "m", "permission_mode": "default", "prompt": "no, use the other one"});
            let value = served("user-prompt-submit", nothing, &input.to_string());
            assert_eq!(value, json!({}));
        }
        std::fs::remove_file(&record).ok();
        assert_eq!(served("user-prompt-submit", nothing, "not json"), json!({}));
    }

    // a close with nothing to bounce, an active stop hook and an input that cannot be read are `{}`; a notice is
    // `decision: block` with the notice as the reason, and nothing else.
    #[test]
    fn the_close_is_an_empty_object_or_a_block_with_the_notice() {
        for input in [
            r#"{"session_id":"s-1","transcript_path":null,"cwd":"/","stop_hook_active":false}"#,
            r#"{"session_id":"s-1","transcript_path":"/no/such/record.jsonl","cwd":"/","stop_hook_active":true}"#,
            "{",
        ] {
            assert_eq!(served("stop", nothing, input), json!({}), "{input}");
        }
        let moment = row("stop");
        assert_eq!(
            stop_answer(moment, &Outcome::Delivered("look".to_owned())),
            json!({"decision": "block", "reason": "look"})
        );
        for outcome in [
            Outcome::HookFailed,
            Outcome::TooLate(5),
            Outcome::Made(json!({"x": 1})),
        ] {
            assert_eq!(stop_answer(moment, &outcome), json!({}));
        }
    }
}
