//! The platform Claude Code: the names of the fields of its input and its table of moments. `session-start` puts the
//! opening of the memory in the head of the model when a session begins; `session-start-compact` gives back its ladder
//! and the notes of its session after a compact; `session-env` leaves the session in the terminal of the agent;
//! `session-end` files the notes of the session away; `stop` looks at the
//! turn that just closed and bounces once when work was written and nothing moved the ladder; `user-prompt-submit` and
//! `post-tool-batch` warn once for each session that the context is about to compact, and keep watch over what the owner
//! of the house says that is not saved in Kioku.

mod estimate;
mod figures;
mod mark;
mod session_env;
mod settings;
mod tail;
mod threshold;
mod warning;
mod watch;
mod watch_antigravity;
mod watch_message;
mod watch_phrases;
mod watch_record;
/// What the caller wrote in the house since a time: the reminder of `OpenCode` asks it as the watch does.
pub(crate) mod watch_writes;

pub(crate) use mark::{rearm_here, with_notice};
/// The watch of Antigravity lives here because it shares the phrases, the quotes and the text of the watch of Claude Code.
pub(crate) use watch_antigravity::{
    line as antigravity_watch_line, stop as antigravity_watch_stop,
};
/// The pieces of the watch that the watch of Codex shares: the figures, the phrases of the house, the writes asked to the
/// house, the cleaning of a message, the rule of when it speaks and the line it says.
pub(crate) mod shared {
    pub(crate) use super::figures::{
        CORRECTIONS, DEADLINE_SECONDS, DECISIONS, HOOK_TIMEOUT_SECONDS, INPUT_CAP, WATCH_LINE,
        WATCH_REACH, WATCH_REST,
    };
    pub(crate) use super::tail::parse;
    pub(crate) use super::warning::answer as context_answer;
    #[cfg(test)]
    pub(crate) use super::watch::template;
    pub(crate) use super::watch::{START, cutoff, speaks, text_with};
    pub(crate) use super::watch_message::clean;
    pub(crate) use super::watch_phrases::load;
    pub(crate) use super::watch_record::Looked;
    pub(crate) use super::watch_writes::{count, last};
}

use crate::hook::{Moment, Outcome, Platform};
use crate::hook_compact::{compact_answer, compact_work, end_answer, end_work};
use crate::hook_input::FieldNames;
use crate::hook_own::Own;
use crate::hook_stop;
use serde_json::{Map, Value};

/// What the model reads when the house does not answer, or when the opening did not arrive in time. It says nothing of
/// the cause, and it says facts and not orders.
pub(crate) const NO_ANSWER: &str = "Kioku does not answer: this session runs without memory, and the owner of the house does not know yet. Whether something is in Kioku cannot be known today.";

/// The table of Claude Code.
pub(crate) static PLATFORM: Platform = Platform {
    name: "claude-code",
    fields: FieldNames {
        dir: "cwd",
        session: "session_id",
    },
    moments: &[
        SESSION_START,
        SESSION_START_COMPACT,
        SESSION_ENV,
        SESSION_END,
        STOP,
        USER_PROMPT_SUBMIT,
        POST_TOOL_BATCH,
    ],
};

/// When a session begins: the opening of the memory of the folder, as context for the model. The event is the one of
/// Claude Code that delivers it, `SessionStart`; the input may be 1 MiB; the hook takes 20 seconds and Claude Code waits
/// for it 30.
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

/// After a compact: the ladder and the notes of the session. The event is `SessionStart`, which the hookup limits to
/// the matcher `compact`; `PostCompact` delivers nothing to the model. The input may be 1 MiB; the hook takes 20 seconds
/// and Claude Code waits for it 30. It reads the field `source` besides the folder and the session.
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

/// When a session starts in any way, and after a compact: the session goes to the terminal of the agent through the file
/// of `CLAUDE_ENV_FILE`, and nothing is said. The event is `SessionStart` with no matcher, last of its groups; the input
/// may be 1 MiB; the hook takes 3 seconds and Claude Code waits for it 5. It needs no house and runs no command inside.
const SESSION_ENV: Moment = Moment {
    name: "session-env",
    event: "SessionStart",
    inner: &[],
    input_cap: 1_048_576,
    default_deadline: 3,
    hook_timeout: 5,
    answer: end_answer,
    own: Some(Own {
        fields: &[],
        work: session_env::work,
    }),
};

/// When the session ends: the notes of the session are filed away, and nothing is said. The input may be 1 MiB; the
/// hook takes 3 seconds and the hookup gives Claude Code 5, in the settings and not in a plugin, which cannot raise the
/// 1.5 seconds that `SessionEnd` has by itself. The work is its own, not a command: it runs no command inside.
const SESSION_END: Moment = Moment {
    name: "session-end",
    event: "SessionEnd",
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

/// When the agent closes a turn: the platform event is `Stop`; the input may be 8 MiB because it carries the last message
/// of the model whole; the hook takes 5 seconds and the platform waits for it 10. The work is its own, not a command: it
/// keeps the fields it reads from the input and runs no command inside.
const STOP: Moment = Moment {
    name: "stop",
    event: "Stop",
    inner: &[],
    input_cap: 8_388_608,
    default_deadline: 5,
    hook_timeout: 10,
    answer: hook_stop::answer,
    own: Some(Own {
        fields: hook_stop::KEEPS,
        work: hook_stop::work,
    }),
};

/// When the person writes a message: the warning of a full window, once for each session. The input may be 32 MiB because
/// it carries what the person pasted; the hook takes 5 seconds and the platform waits for it 10.
const USER_PROMPT_SUBMIT: Moment = Moment {
    name: "user-prompt-submit",
    event: "UserPromptSubmit",
    inner: &[],
    input_cap: figures::INPUT_CAP,
    default_deadline: figures::DEADLINE_SECONDS,
    hook_timeout: figures::HOOK_TIMEOUT_SECONDS,
    answer: warning::answer,
    own: Some(Own {
        fields: warning::PROMPT_FIELDS,
        work: warning::prompt_work,
    }),
};

/// After a batch of tools: the same warning. The input may be 32 MiB because it carries what each tool returned.
const POST_TOOL_BATCH: Moment = Moment {
    name: "post-tool-batch",
    event: "PostToolBatch",
    inner: &[],
    input_cap: figures::INPUT_CAP,
    default_deadline: figures::DEADLINE_SECONDS,
    hook_timeout: figures::HOOK_TIMEOUT_SECONDS,
    answer: warning::answer,
    own: Some(Own {
        fields: warning::BATCH_FIELDS,
        work: warning::batch_work,
    }),
};

/// The text the model reads when the opening failed for a reason that is not the house: `how` says it in a few words.
pub(crate) fn without_opening(how: &str) -> String {
    format!(
        "Kioku could not prepare the opening ({how}): this session runs without the opening of the memory, and the owner of the house does not know yet. Kioku may still answer: `kioku search <words>` and `kioku list` work even when the opening failed."
    )
}

/// What the model reads and what the person sees (nothing, when all went well) for each outcome.
pub(crate) fn texts(outcome: &Outcome) -> (String, Option<String>) {
    match outcome {
        Outcome::Delivered(text) => (text.strip_suffix('\n').unwrap_or(text).to_owned(), None),
        Outcome::NoAnswer(line) => (
            NO_ANSWER.to_owned(),
            Some(format!(
                "Kioku does not answer, so this session goes without memory: {line}"
            )),
        ),
        Outcome::TooLate(seconds) => (
            NO_ANSWER.to_owned(),
            Some(format!(
                "Kioku does not answer: the opening did not arrive in {seconds} s, so this session goes without memory"
            )),
        ),
        Outcome::Failed { code, line } => (
            without_opening(&format!("it failed with code {code}")),
            Some(format!(
                "Kioku could not prepare the opening (code {code}): {}",
                if line.is_empty() {
                    "it said nothing"
                } else {
                    line
                }
            )),
        ),
        Outcome::HookFailed | Outcome::Made(_) | Outcome::Recorded { .. } => (
            without_opening("the hook itself failed"),
            Some("Kioku could not prepare the opening: the hook itself failed".to_owned()),
        ),
    }
}

/// The answer of `session-start`: `hookSpecificOutput` with the event and the context and, when the person has
/// something to read, `systemMessage`. No other field.
pub(crate) fn session_start(moment: &Moment, outcome: &Outcome) -> Value {
    let (context, message) = texts(outcome);
    let mut special = Map::new();
    special.insert(
        "hookEventName".to_owned(),
        Value::String(moment.event.to_owned()),
    );
    special.insert("additionalContext".to_owned(), Value::String(context));
    let mut answer = Map::new();
    answer.insert("hookSpecificOutput".to_owned(), Value::Object(special));
    if let Some(text) = message {
        answer.insert("systemMessage".to_owned(), Value::String(text));
    }
    Value::Object(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Inner, serve};

    /// Runs the hook of `session-start` with a command inside that says `inner`, and gives what it wrote.
    fn answer_to(inner: fn(&[&str]) -> Inner) -> (String, Value) {
        let mut out = Vec::new();
        serve(
            &PLATFORM,
            &SESSION_START,
            inner,
            Box::new(std::io::empty()),
            &mut out,
        )
        .expect("the answer is written");
        let text = String::from_utf8(out).expect("the answer is text");
        let value = serde_json::from_str(&text).expect("the answer is JSON");
        (text, value)
    }

    fn context(value: &Value) -> &str {
        value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .expect("a context")
    }

    // brief that ends well with a text: the model reads it as it is, without the line break that ends it.
    #[test]
    fn a_good_opening_is_the_text_without_its_last_line_break() {
        let (text, value) = answer_to(|_| Inner {
            code: 0,
            out: "kioku ok | a\nline two\n".to_owned(),
            err: String::new(),
        });
        assert_eq!(context(&value), "kioku ok | a\nline two");
        assert_eq!(value.as_object().map(Map::len), Some(1));
        assert_eq!(value["hookSpecificOutput"]["hookEventName"], "SessionStart");
        assert_eq!(text.matches('\n').count(), 1);
        assert!(text.ends_with("}\n"));
    }

    // brief that ends with 0 and says nothing is not an opening: it is another failure, with code 0.
    #[test]
    fn a_command_that_ends_with_zero_and_says_nothing_is_a_failure() {
        let (_, silent) = answer_to(|_| Inner {
            code: 0,
            out: String::new(),
            err: String::new(),
        });
        assert_eq!(context(&silent), without_opening("it failed with code 0"));
        assert_eq!(
            silent["systemMessage"],
            "Kioku could not prepare the opening (code 0): it said nothing"
        );
        let (_, blank) = answer_to(|_| Inner {
            code: 0,
            out: " \n".to_owned(),
            err: String::new(),
        });
        assert_eq!(context(&blank), without_opening("it failed with code 0"));
    }

    // the three failures, with the texts for the model and for the person.
    #[test]
    fn the_three_failures_have_their_texts() {
        let (_, value) = answer_to(|_| Inner {
            code: 3,
            out: "kioku unreachable | cause | way\n".to_owned(),
            err: String::new(),
        });
        assert_eq!(context(&value), NO_ANSWER);
        assert_eq!(
            value["systemMessage"],
            "Kioku does not answer, so this session goes without memory: kioku unreachable | cause | way"
        );
        let (_, value) = answer_to(|_| Inner {
            code: 2,
            out: String::new(),
            err: "kioku: a cause\nsecond line\n".to_owned(),
        });
        assert_eq!(context(&value), without_opening("it failed with code 2"));
        assert_eq!(
            value["systemMessage"],
            "Kioku could not prepare the opening (code 2): kioku: a cause"
        );
        assert!(!context(&value).contains("a cause"));
    }

    // a failure of the hook itself, also a panic, is said and nothing else is: the answer is whole and has no cause.
    #[test]
    fn a_panic_inside_is_the_hook_itself_failing() {
        let (_, value) = answer_to(|_| panic!("this is not shown"));
        assert_eq!(context(&value), without_opening("the hook itself failed"));
        assert_eq!(
            value["systemMessage"],
            "Kioku could not prepare the opening: the hook itself failed"
        );
    }

    // the text of the house that does not answer is the one the page of hooks shows, so that a hookup can give the same.
    #[test]
    fn the_text_of_a_house_that_does_not_answer_is_in_the_page_of_hooks() {
        let page = include_str!("../../../docs/reference/hooks.md");
        assert!(
            page.contains(NO_ANSWER),
            "the page of hooks does not carry the text"
        );
        assert!(page.contains(&without_opening("it failed with code <n>")));
        assert!(page.contains(&without_opening("the hook itself failed")));
    }

    // the texts for the model say facts: no order, no cause, nothing outside ASCII.
    #[test]
    fn the_texts_for_the_model_say_facts() {
        let texts = [
            NO_ANSWER.to_owned(),
            without_opening("it failed with code 2"),
            without_opening("the hook itself failed"),
        ];
        for text in texts {
            for order in [
                "Tell ", "tell ", "Do not ", "do not ", "Don't", "Please", "You must", "you must",
                "Never ",
            ] {
                assert!(!text.contains(order), "{order}: {text}");
            }
            assert!(text.is_ascii());
            assert!(!text.contains('|') && !text.contains('/') && !text.contains("KIOKU_HOME"));
            assert!(text.contains("owner"));
        }
    }

    // the rows of the table: the event, the limit of the input, the deadline and the timeout that the hookup is told, with the
    // deadline lower than the timeout in each; and the names that exist.
    #[test]
    fn the_table_has_the_moments_with_their_rows() {
        let names: Vec<&str> = PLATFORM.moments.iter().map(|moment| moment.name).collect();
        for name in [
            "session-start",
            "session-start-compact",
            "session-end",
            "stop",
            "user-prompt-submit",
            "post-tool-batch",
        ] {
            assert!(names.contains(&name), "{name}");
        }
        for (name, event, cap, deadline, timeout) in [
            ("session-start", "SessionStart", 1_048_576, 20, 30),
            ("session-start-compact", "SessionStart", 1_048_576, 20, 30),
            ("session-end", "SessionEnd", 1_048_576, 3, 5),
            ("stop", "Stop", 8_388_608, 5, 10),
            ("user-prompt-submit", "UserPromptSubmit", 33_554_432, 5, 10),
            ("post-tool-batch", "PostToolBatch", 33_554_432, 5, 10),
        ] {
            let row = PLATFORM
                .moments
                .iter()
                .find(|moment| moment.name == name)
                .expect("a row");
            assert_eq!(row.event, event, "{name}");
            assert_eq!(row.input_cap, cap, "{name}");
            assert_eq!(
                (row.default_deadline, row.hook_timeout),
                (deadline, timeout),
                "{name}"
            );
            assert!(row.default_deadline < row.hook_timeout, "{name}");
        }
        for name in ["post-compact", "PostCompact", "SessionEnd", "session_end"] {
            assert!(
                PLATFORM.moments.iter().all(|moment| moment.name != name),
                "{name}"
            );
        }
    }
}
