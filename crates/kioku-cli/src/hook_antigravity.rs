//! The platform Antigravity: the names of the fields of its input, its table of moments and the form of its answers.
//! `session-start` puts the start of the chat in the head of the model, `pre-invocation` puts it back after the chat was
//! summarized, and `pre-tool-use` looks at a terminal command before it runs: it carries the session of the chat into the
//! orders of Kioku and vetoes an order of Kioku that the shell would change. The platform has no field that holds
//! context besides injected steps, and it blocks a terminal command unless the hook says that it is allowed, so every
//! failure of `pre-tool-use` allows the command. `stop` continues the turn once with a notice when the agent wrote work
//! and moved nothing in Kioku, and lets it close in every other case.

use crate::hook::{Moment, Outcome, Platform};
use crate::hook_antigravity_record::RECORD_FIELD;
use crate::hook_antigravity_start::{invocation_work, start_work};
use crate::hook_antigravity_stop::{CHAT_FIELD, CONTINUING_FIELD, ROOT_FIELD, stop_work};
use crate::hook_antigravity_tool::{TOOL_FIELD, tool_work};
use crate::hook_claude_code::texts;
use crate::hook_input::FieldNames;
use crate::hook_own::Own;
use serde_json::{Map, Value, json};
use std::io::Write;

/// The line that a hook writes on the errors when the hook itself fails in a moment whose answer does not say it.
pub(crate) const HOOK_FAILED_LINE: &str =
    "kioku hook: the hook failed inside and answered the safe way";

/// The most bytes of input of every moment: the input has the last message of the person and the whole command.
const INPUT_CAP: usize = 8_388_608;

/// The table of Antigravity.
pub(crate) static PLATFORM: Platform = Platform {
    name: "antigravity",
    fields: FieldNames {
        dir: "cwd",
        session: "conversationId",
    },
    moments: &[SESSION_START, PRE_INVOCATION, PRE_TOOL_USE, STOP],
};

/// When a chat begins: the drawers, what the caller carries and the opening of the drawer of the folder. The event is
/// `SessionStart`; the hook takes 20 seconds and the platform waits for it 30.
const SESSION_START: Moment = Moment {
    name: "session-start",
    event: "SessionStart",
    inner: &[],
    input_cap: INPUT_CAP,
    default_deadline: 20,
    hook_timeout: 30,
    answer: start_answer,
    own: Some(Own {
        fields: &[],
        work: start_work,
    }),
};

/// Before every call to the model: after the chat was summarized, the start of the chat comes back once, with the notes
/// of the session; and on the first call of a turn the watch may add one line about what is not saved. The event is
/// `PreInvocation`; the hook takes 6 seconds and the platform waits for it 10. It reads the field that says where the
/// record of the chat is and the one with the number of the call inside the turn.
const PRE_INVOCATION: Moment = Moment {
    name: "pre-invocation",
    event: "PreInvocation",
    inner: &[],
    input_cap: INPUT_CAP,
    default_deadline: 6,
    hook_timeout: 10,
    answer: invocation_answer,
    own: Some(Own {
        fields: &["transcriptPath", "invocationNum"],
        work: invocation_work,
    }),
};

/// Before a terminal command runs: the event is `PreToolUse`; the hook takes 5 seconds and the platform waits for it 10.
/// It reads the field with the call to the tool.
const PRE_TOOL_USE: Moment = Moment {
    name: "pre-tool-use",
    event: "PreToolUse",
    inner: &[],
    input_cap: INPUT_CAP,
    default_deadline: 5,
    hook_timeout: 10,
    answer: tool_answer,
    own: Some(Own {
        fields: &[TOOL_FIELD],
        work: tool_work,
    }),
};

/// When the turn closes: the notice when the agent wrote work and moved nothing in Kioku. The event is `Stop`; the hook
/// takes 5 seconds and the platform waits for it 10. It reads the field with the path of the record, the one that says
/// that the turn already continues because of a close, and the ids of the chat and of the chat at the top.
const STOP: Moment = Moment {
    name: "stop",
    event: "Stop",
    inner: &[],
    input_cap: INPUT_CAP,
    default_deadline: 5,
    hook_timeout: 10,
    answer: stop_answer,
    own: Some(Own {
        fields: &[RECORD_FIELD, CONTINUING_FIELD, CHAT_FIELD, ROOT_FIELD],
        work: stop_work,
    }),
};

/// The answer that puts a text in the head of the model: one injected step with the text and, when the person has
/// something to read, the notice in `metadata`.
pub(crate) fn inject(text: String, notice: Option<String>) -> Value {
    let mut step = Map::new();
    step.insert("systemMessage".to_owned(), Value::String(text));
    if let Some(notice) = notice {
        step.insert("metadata".to_owned(), json!({ "user_markdown": notice }));
    }
    json!({ "injectSteps": [{ "systemMessage": Value::Object(step) }] })
}

/// The answer of `session-start` for each outcome: what the work made, or the text of the failure.
fn start_answer(_: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Made(value) => value.clone(),
        other => {
            let (text, notice) = texts(other);
            inject(text, notice)
        }
    }
}

/// Writes the fixed line on the errors: the person has no other place to see that the hook failed inside.
fn say_it_failed() {
    writeln!(std::io::stderr(), "{HOOK_FAILED_LINE}").ok();
}

/// The answer of `pre-invocation`: what the work made, and `{}` for anything else; a failure of the hook itself writes
/// the fixed line on the errors.
fn invocation_answer(_: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Made(value) => value.clone(),
        Outcome::HookFailed => {
            say_it_failed();
            Value::Object(Map::new())
        }
        _ => Value::Object(Map::new()),
    }
}

/// The answer that lets a terminal command run as it is.
pub(crate) fn allow() -> Value {
    json!({ "decision": "allow" })
}

/// The answer of `pre-tool-use`: what the work made, and `allow` for anything else, because a blocked command is worse
/// than a command that was not looked at; a failure of the hook itself writes the fixed line on the errors.
fn tool_answer(_: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Made(value) => value.clone(),
        Outcome::HookFailed => {
            say_it_failed();
            allow()
        }
        _ => allow(),
    }
}

/// The answer of `stop`: the native form that continues the turn, with the notice as the reason that the platform injects
/// as a message of the system, and `{}` for anything else, which lets the turn close; a failure of the hook itself
/// writes the fixed line on the errors.
fn stop_answer(_: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Delivered(text) => json!({ "decision": "continue", "reason": text }),
        Outcome::HookFailed => {
            say_it_failed();
            Value::Object(Map::new())
        }
        _ => Value::Object(Map::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Inner, Stage, serve, silence_panics};
    use crate::hook_claude_code::{NO_ANSWER, without_opening};
    use crate::test_child::{is_child, rerun};

    fn moment(name: &str) -> &'static Moment {
        PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == name)
            .expect("the moment is in the table")
    }

    // the table of the platform: four moments with their event, the limit of the input, the deadline and the timeout of
    // the hookup, and the deadline of each is lower than the timeout; the moments that other platforms have are not here.
    #[test]
    fn the_table_has_four_moments_with_their_rows() {
        let names: Vec<&str> = PLATFORM.moments.iter().map(|moment| moment.name).collect();
        assert_eq!(
            names,
            ["session-start", "pre-invocation", "pre-tool-use", "stop"]
        );
        for (name, event, deadline, timeout) in [
            ("session-start", "SessionStart", 20, 30),
            ("pre-invocation", "PreInvocation", 6, 10),
            ("pre-tool-use", "PreToolUse", 5, 10),
            ("stop", "Stop", 5, 10),
        ] {
            let row = moment(name);
            assert_eq!(row.event, event, "{name}");
            assert_eq!(row.input_cap, 8 * 1_048_576, "{name}");
            assert_eq!(
                (row.default_deadline, row.hook_timeout),
                (deadline, timeout),
                "{name}"
            );
            assert!(row.default_deadline < row.hook_timeout, "{name}");
            assert!(row.own.is_some(), "{name}");
        }
        assert_eq!(
            moment("stop").own.as_ref().map(|own| own.fields),
            Some(
                &[
                    "transcriptPath",
                    "continuationActive",
                    "conversationId",
                    "rootConversationId"
                ][..]
            )
        );
        for name in ["post-tool-use", "post-invocation", "PreToolUse", "Stop"] {
            assert!(
                PLATFORM.moments.iter().all(|moment| moment.name != name),
                "{name}"
            );
        }
        assert_eq!(PLATFORM.fields.dir, "cwd");
        assert_eq!(PLATFORM.fields.session, "conversationId");
    }

    // the close of the turn continues with the notice as its reason, in the native form of the event; anything else, a
    // failure included, is `{}`, which lets the turn close.
    #[test]
    fn the_close_continues_with_the_notice_or_says_nothing() {
        let row = moment("stop");
        assert_eq!(
            stop_answer(row, &Outcome::Delivered("the notice".to_owned())),
            json!({"decision": "continue", "reason": "the notice"})
        );
        for outcome in [
            Outcome::Made(json!({})),
            Outcome::NoAnswer("x".to_owned()),
            Outcome::TooLate(5),
            Outcome::Failed {
                code: 1,
                line: String::new(),
            },
            Outcome::Recorded {
                text: "x".to_owned(),
                record: std::path::PathBuf::from("/nonexistent/record"),
            },
        ] {
            assert_eq!(stop_answer(row, &outcome).to_string(), "{}", "{outcome:?}");
        }
    }

    // the text that the model reads when the house does not answer is the constant of Claude Code, and so are the two
    // other failures of the start.
    #[test]
    fn the_failure_texts_are_the_ones_of_claude_code() {
        let said = |outcome: &Outcome| {
            let value = start_answer(moment("session-start"), outcome);
            value["injectSteps"][0]["systemMessage"]["systemMessage"]
                .as_str()
                .map(str::to_owned)
        };
        assert_eq!(
            said(&Outcome::NoAnswer("x".to_owned())).as_deref(),
            Some(NO_ANSWER)
        );
        assert_eq!(said(&Outcome::TooLate(3)).as_deref(), Some(NO_ANSWER));
        let failed = Outcome::Failed {
            code: 2,
            line: "x".to_owned(),
        };
        assert_eq!(
            said(&failed),
            Some(without_opening("it failed with code 2"))
        );
        assert_eq!(
            said(&Outcome::HookFailed),
            Some(without_opening("the hook itself failed"))
        );
        let page = include_str!("../../../docs/reference/hooks.md");
        assert!(
            page.contains(NO_ANSWER),
            "the page of hooks does not carry it"
        );
    }

    // an answer that puts a text is one injected step, with the notice only when there is one.
    #[test]
    fn the_injected_step_has_only_what_it_needs() {
        assert_eq!(
            inject("t".to_owned(), None),
            json!({"injectSteps": [{"systemMessage": {"systemMessage": "t"}}]})
        );
        assert_eq!(
            inject("t".to_owned(), Some("n".to_owned())),
            json!({"injectSteps": [{"systemMessage": {"systemMessage": "t", "metadata": {"user_markdown": "n"}}}]})
        );
    }

    // anything that is not an answer made by the work lets a terminal command run, says `{}` before a call to the model
    // and says that the hook failed at the start.
    #[test]
    fn a_failure_is_the_safe_answer_of_each_moment() {
        for outcome in [
            Outcome::NoAnswer("x".to_owned()),
            Outcome::TooLate(5),
            Outcome::Delivered("x".to_owned()),
            Outcome::Failed {
                code: 1,
                line: String::new(),
            },
        ] {
            assert_eq!(tool_answer(moment("pre-tool-use"), &outcome), allow());
            assert_eq!(
                invocation_answer(moment("pre-invocation"), &outcome).to_string(),
                "{}"
            );
        }
        let value = start_answer(moment("session-start"), &Outcome::HookFailed);
        assert!(
            value["injectSteps"][0]["systemMessage"]["metadata"]["user_markdown"]
                .as_str()
                .is_some_and(|text| text.contains("the hook itself failed"))
        );
        assert_eq!(allow().to_string(), "{\"decision\":\"allow\"}");
    }

    // an outcome that leaves a record file belongs to the moments of Claude Code that warn; no moment here makes one, and
    // if one arrived it would be answered as a failure of the hook: the command runs, the model hears nothing, and the
    // start says that it could not be prepared.
    #[test]
    fn an_outcome_that_records_a_file_is_answered_as_a_failure() {
        let recorded = || Outcome::Recorded {
            text: "x".to_owned(),
            record: std::path::PathBuf::from("/nonexistent/record"),
        };
        assert_eq!(tool_answer(moment("pre-tool-use"), &recorded()), allow());
        assert_eq!(
            invocation_answer(moment("pre-invocation"), &recorded()).to_string(),
            "{}"
        );
        let value = start_answer(moment("session-start"), &recorded());
        assert_eq!(
            value["injectSteps"][0]["systemMessage"]["systemMessage"].as_str(),
            Some(without_opening("the hook itself failed").as_str())
        );
    }

    fn boom_work(_: &crate::hook_own::Work<'_>) -> Outcome {
        panic!("this must not be written");
    }

    static BOOM_TOOL: Platform = Platform {
        name: "antigravity",
        fields: FieldNames {
            dir: "cwd",
            session: "conversationId",
        },
        moments: &[Moment {
            name: "pre-tool-use",
            event: "PreToolUse",
            inner: &[],
            input_cap: 4096,
            default_deadline: 5,
            hook_timeout: 10,
            answer: tool_answer,
            own: Some(Own {
                fields: &[],
                work: boom_work,
            }),
        }],
    };

    static BOOM_INVOCATION: Platform = Platform {
        name: "antigravity",
        fields: FieldNames {
            dir: "cwd",
            session: "conversationId",
        },
        moments: &[Moment {
            name: "pre-invocation",
            event: "PreInvocation",
            inner: &[],
            input_cap: 4096,
            default_deadline: 5,
            hook_timeout: 10,
            answer: invocation_answer,
            own: Some(Own {
                fields: &[],
                work: boom_work,
            }),
        }],
    };

    // the hook itself failing: the test program runs again as a child process whose moment falls on purpose; it answers
    // the safe way with status 0 and writes one line, the fixed one, on the errors, and nothing about the panic.
    fn failing_child(name: &str, platform: &'static Platform, expected: &str) {
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            let errors = String::from_utf8_lossy(&done.stderr);
            assert!(errors.contains(HOOK_FAILED_LINE), "{errors}");
            let lines: Vec<&str> = errors
                .lines()
                .filter(|line| line.starts_with("kioku hook:"))
                .collect();
            assert_eq!(lines, [HOOK_FAILED_LINE], "{errors}");
            assert!(!errors.contains("this must not be written"), "{errors}");
            assert!(!errors.contains("panicked"), "{errors}");
            let said = String::from_utf8_lossy(&done.stdout);
            assert!(said.contains(expected), "{said}");
            return;
        }
        silence_panics();
        let row = platform.moments.first().expect("a moment");
        let mut out = std::io::stdout();
        serve(
            platform,
            row,
            crate::hook::inside as Stage,
            Box::new(std::io::empty()),
            &mut out,
        )
        .expect("the answer is written");
    }

    #[test]
    fn a_failure_of_the_hook_in_pre_tool_use_allows_and_writes_one_line() {
        failing_child(
            "hook_antigravity::tests::a_failure_of_the_hook_in_pre_tool_use_allows_and_writes_one_line",
            &BOOM_TOOL,
            "{\"decision\":\"allow\"}",
        );
    }

    #[test]
    fn a_failure_of_the_hook_in_pre_invocation_is_quiet_and_writes_one_line() {
        failing_child(
            "hook_antigravity::tests::a_failure_of_the_hook_in_pre_invocation_is_quiet_and_writes_one_line",
            &BOOM_INVOCATION,
            "{}",
        );
    }

    static BOOM_STOP: Platform = Platform {
        name: "antigravity",
        fields: FieldNames {
            dir: "cwd",
            session: "conversationId",
        },
        moments: &[Moment {
            name: "stop",
            event: "Stop",
            inner: &[],
            input_cap: 4096,
            default_deadline: 5,
            hook_timeout: 10,
            answer: stop_answer,
            own: Some(Own {
                fields: &[],
                work: boom_work,
            }),
        }],
    };

    #[test]
    fn a_failure_of_the_hook_in_stop_is_quiet_and_writes_one_line() {
        failing_child(
            "hook_antigravity::tests::a_failure_of_the_hook_in_stop_is_quiet_and_writes_one_line",
            &BOOM_STOP,
            "{}",
        );
    }

    fn nothing(_: &[&str]) -> Inner {
        Inner {
            code: 0,
            out: String::new(),
            err: String::new(),
        }
    }

    // a failure in the start of the chat does not write on the errors: the answer says it to the model and to the person.
    #[test]
    fn a_failure_of_the_hook_at_the_start_writes_nothing_on_the_errors() {
        let mut out = Vec::new();
        let row = moment("session-start");
        assert!(
            serve(
                &PLATFORM,
                row,
                nothing,
                Box::new(std::io::empty()),
                &mut out
            )
            .is_ok()
        );
        let text = String::from_utf8(out).expect("text");
        assert!(text.contains("injectSteps"), "{text}");
    }
}
