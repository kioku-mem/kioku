//! The watch in `pre-invocation` of Antigravity: the line that the watch has, if it has one, is joined to what the moment
//! already answers, with a blank line between them. The watch itself is in `hook_claude_code`, with the phrases and the
//! text that it shares with the watch of Claude Code.

use crate::hook::Outcome;
use crate::hook_antigravity::inject;
use crate::hook_claude_code::agy_watch_line;
use crate::hook_own::Work;
use serde_json::{Map, Value};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Where the text of an injected step is in the answer.
const TEXT: &str = "/injectSteps/0/systemMessage/systemMessage";

/// The line of the watch for the call that is working. A panic inside the watch is silence: the opening still comes.
pub(crate) fn line(work: &Work<'_>) -> Option<String> {
    catch_unwind(AssertUnwindSafe(|| agy_watch_line(work)))
        .ok()
        .flatten()
}

/// What the moment answers with the line of the watch behind it: the text of the opening, a blank line and the line;
/// the line alone when the moment has nothing else to say; and anything that is not an answer with a text (a failure of
/// the moment) as it was.
pub(crate) fn joined(answer: Outcome, line: Option<String>) -> Outcome {
    let Some(line) = line else {
        return answer;
    };
    match answer {
        Outcome::Made(mut value) => {
            if value.as_object().is_some_and(Map::is_empty) {
                return Outcome::Made(inject(line, None));
            }
            if let Some(Value::String(text)) = value.pointer_mut(TEXT) {
                text.push_str("\n\n");
                text.push_str(&line);
            }
            Outcome::Made(value)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // the line alone is one injected step with no notice; behind an opening it goes after a blank line and the notice stays;
    // without a line, or behind a failure, the answer is as it was.
    #[test]
    fn the_line_is_joined_to_what_the_moment_answers() {
        let line = || Some("the line".to_owned());
        assert_eq!(
            joined(Outcome::Made(json!({})), line()),
            Outcome::Made(inject("the line".to_owned(), None))
        );
        assert_eq!(
            joined(
                Outcome::Made(inject(
                    "the opening".to_owned(),
                    Some("a notice".to_owned())
                )),
                line()
            ),
            Outcome::Made(inject(
                "the opening\n\nthe line".to_owned(),
                Some("a notice".to_owned())
            ))
        );
        assert_eq!(
            joined(Outcome::Made(json!({})), None),
            Outcome::Made(json!({}))
        );
        assert_eq!(joined(Outcome::HookFailed, line()), Outcome::HookFailed);
        let odd = json!({"other": 1});
        assert_eq!(
            joined(Outcome::Made(odd.clone()), line()),
            Outcome::Made(odd)
        );
    }
}
