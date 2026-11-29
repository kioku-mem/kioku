//! The platform `OpenCode`: the names of the fields of its input and its table with its only moment. `OpenCode` has no
//! hooks that run a command: its plugin runs `session-start` once for each chat and puts what it answers in the head of
//! the model. The moment is the one of `claude-code session-start` (the opening of the folder) with the answer of the
//! plugin: one object with `additionalContext` and, when the person has something to read, `systemMessage`.

use crate::hook::{Moment, Outcome, Platform};
use crate::hook_claude_code::texts;
use crate::hook_input::FieldNames;
use serde_json::{Map, Value};

/// The table of `OpenCode`.
pub(crate) static PLATFORM: Platform = Platform {
    name: "opencode",
    fields: FieldNames {
        dir: "cwd",
        session: "sessionID",
    },
    moments: &[SESSION_START],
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

#[cfg(test)]
mod tests {
    use super::*;

    // the table has one moment, with the names of the fields of OpenCode and a deadline lower than the wait of the plugin.
    #[test]
    fn the_table_has_its_only_moment() {
        assert_eq!(PLATFORM.name, "opencode");
        assert_eq!(
            (PLATFORM.fields.dir, PLATFORM.fields.session),
            ("cwd", "sessionID")
        );
        assert_eq!(PLATFORM.moments.len(), 1);
        let moment = &PLATFORM.moments[0];
        assert_eq!(moment.name, "session-start");
        assert!(moment.own.is_none());
        assert_eq!(
            (
                moment.input_cap,
                moment.default_deadline,
                moment.hook_timeout
            ),
            (1_048_576, 20, 30)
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
}
