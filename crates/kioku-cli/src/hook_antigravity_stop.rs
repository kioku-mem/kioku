//! The moment `stop` of Antigravity: the agent has just answered and the turn closes. The hook reads the record of the
//! chat and, when the agent wrote work in the turn and no order of Kioku moved its ladder, the turn continues once with
//! the notice of the close as its reason. It never continues a turn that a close already continued nor the turn of a
//! subagent, and every other case and every failure says nothing, so it neither blocks nor loops.

use crate::hook::Outcome;
use crate::hook_antigravity_record::RECORD_FIELD;
use crate::hook_antigravity_turn::read_turn;
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::hook_stop::{bounce, record_path};
use crate::session::{current_dir, declared_agent};
use serde_json::{Map, Value};

/// The field of the input that says that this turn already continues because of a close.
pub(crate) const CONTINUING_FIELD: &str = "continuationActive";
/// The field of the input with the id of the chat, as it came.
pub(crate) const CHAT_FIELD: &str = "conversationId";
/// The field of the input with the id of the chat at the top: a subagent gives the one of the chat that called it.
pub(crate) const ROOT_FIELD: &str = "rootConversationId";

/// The work of the moment: the notice when the turn asks for one, and an empty answer otherwise.
pub(crate) fn stop_work(work: &Work<'_>) -> Outcome {
    decide(work.fields).map_or_else(
        || Outcome::Made(Value::Object(Map::new())),
        Outcome::Delivered,
    )
}

/// Whether the close is the one of a subagent: only a `rootConversationId` that is a text that is not empty and is not
/// the `conversationId` says it. A subagent answers to the chat that called it, which notes the work, as in Claude Code.
fn of_a_subagent(fields: &Fields) -> bool {
    match fields.own_text(ROOT_FIELD) {
        Some(root) if !root.is_empty() => fields.own_text(CHAT_FIELD) != Some(root),
        _ => false,
    }
}

/// Whether the turn already continues because of a close: only the boolean `true` says it.
fn continuing(fields: &Fields) -> bool {
    fields.own.get(CONTINUING_FIELD) == Some(&Value::Bool(true))
}

/// The text of the notice, or `None` when there is nothing to bounce.
fn decide(fields: &Fields) -> Option<String> {
    if continuing(fields) || of_a_subagent(fields) {
        return None;
    }
    let record = record_path(fields.own.get(RECORD_FIELD)?)?;
    let name = declared_agent().ok()??;
    let dir = fields.dir.clone().or_else(|| current_dir().ok());
    let span = read_turn(&record, dir.as_deref(), &|variable| {
        std::env::var(variable).ok()
    })?;
    bounce(&span, &name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fields(own: Value) -> Fields {
        Fields {
            own: own.as_object().cloned().unwrap_or_default(),
            ..Fields::default()
        }
    }

    // only the boolean true says that the turn already continues.
    #[test]
    fn only_the_boolean_true_continues() {
        assert!(continuing(&fields(json!({"continuationActive": true}))));
        for bad in [
            json!({"continuationActive": false}),
            json!({"continuationActive": "true"}),
            json!({"continuationActive": 1}),
            json!({"continuationActive": null}),
            json!({}),
        ] {
            assert!(!continuing(&fields(bad.clone())), "{bad}");
        }
    }

    // only a `rootConversationId` that is a text that is not empty and is not the `conversationId` says that the close is
    // the one of a subagent; the same id, an empty one, another type or no field is the chat itself.
    #[test]
    fn only_another_root_says_a_subagent() {
        for own in [
            json!({"conversationId": "c1", "rootConversationId": "r1"}),
            json!({"rootConversationId": "r1"}),
            json!({"conversationId": 5, "rootConversationId": "r1"}),
        ] {
            assert!(of_a_subagent(&fields(own.clone())), "{own}");
        }
        for own in [
            json!({"conversationId": "c1", "rootConversationId": "c1"}),
            json!({"conversationId": "c1", "rootConversationId": ""}),
            json!({"conversationId": "c1", "rootConversationId": 7}),
            json!({"conversationId": "c1", "rootConversationId": null}),
            json!({"conversationId": "c1"}),
            json!({}),
        ] {
            assert!(!of_a_subagent(&fields(own.clone())), "{own}");
        }
    }

    // a turn that continues, and an input with no record that can be read, say nothing and do not fail.
    #[test]
    fn a_continued_turn_or_no_record_is_quiet() {
        for own in [
            json!({"continuationActive": true, "transcriptPath": "/nonexistent/t.jsonl"}),
            json!({"transcriptPath": "relative.jsonl"}),
            json!({"transcriptPath": 7}),
            json!({"transcriptPath": "/nonexistent/t.jsonl"}),
            json!({}),
        ] {
            assert_eq!(decide(&fields(own.clone())), None, "{own}");
        }
    }
}
