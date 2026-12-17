//! The watch in `pre-invocation` of Antigravity: the line that the watch has, if it has one, is joined to what the moment
//! already answers, with a blank line between them. The watch looks on its own thread and is waited for until it had to
//! stop, so that it never costs the moment its answer. The watch itself is in `hook_claude_code`, with the phrases and
//! the text that it shares with the watch of Claude Code, and the thread of this file (`begin` and `Watching`) is the
//! one that the watch of Claude Code looks on too.

use crate::hook::{Outcome, STACK};
use crate::hook_antigravity::inject;
use crate::hook_claude_code::{antigravity_watch_line, antigravity_watch_stop};
use crate::hook_own::Work;
use crate::session::{Call, within};
use serde_json::{Map, Value};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

/// Where the text of an injected step is in the answer.
const TEXT: &str = "/injectSteps/0/systemMessage/systemMessage";

/// The watch of a call, looking on its own thread.
pub(crate) struct Watching {
    said: Receiver<Option<String>>,
    stop: Instant,
}

impl Watching {
    /// The line of the watch, when it has one. It is waited for until the watch had to stop and no longer: a watch that
    /// is still looking then is left behind, as the hook leaves behind a work that does not end, and says nothing.
    pub(crate) fn line(self) -> Option<String> {
        let left = self.stop.saturating_duration_since(Instant::now());
        self.said.recv_timeout(left).ok().flatten()
    }
}

/// Begins the watch for the call that is working, with the call of the hook.
pub(crate) fn start(work: &Work<'_>) -> Watching {
    let (fields, ends, stop) = (work.fields.clone(), work.ends, antigravity_watch_stop(work));
    let call = Call {
        dir: fields.dir.clone(),
        session: fields.session.clone(),
    };
    begin(stop, move || {
        within(call, || antigravity_watch_line(&fields, stop, ends))
    })
}

/// Begins `look` on its own thread, so that it does not hold what the moment answers; it is waited for until `stop`.
/// A panic inside it, or a thread that cannot start, is silence: the opening still comes.
pub(crate) fn begin(
    stop: Instant,
    look: impl FnOnce() -> Option<String> + Send + 'static,
) -> Watching {
    let (send, said) = channel();
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let line = catch_unwind(AssertUnwindSafe(look)).ok().flatten();
            send.send(line).ok();
        })
        .ok();
    Watching { said, stop }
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
    use std::time::Duration;

    fn in_millis(millis: u64) -> Instant {
        Instant::now()
            .checked_add(Duration::from_millis(millis))
            .expect("a time")
    }

    // a look that ends in time gives its line, and one that has nothing to say or panics gives none.
    #[test]
    fn a_look_that_ends_in_time_gives_its_line() {
        let said = begin(in_millis(5_000), || Some("the line".to_owned()));
        assert_eq!(said.line().as_deref(), Some("the line"));
        assert_eq!(begin(in_millis(5_000), || None).line(), None);
        let fell = begin(in_millis(5_000), || panic!("the watch fell"));
        assert_eq!(fell.line(), None);
    }

    // the look does not hold what begins it: the opening is gathered while it looks. And a look that has not ended when
    // it had to stop is left behind, with its line.
    #[test]
    fn a_look_that_does_not_end_in_time_is_left_behind() {
        let began = Instant::now();
        let slow = begin(in_millis(300), || {
            std::thread::sleep(Duration::from_millis(4_000));
            Some("too late".to_owned())
        });
        assert!(began.elapsed() < Duration::from_millis(200));
        assert_eq!(slow.line(), None);
        assert!(began.elapsed() < Duration::from_millis(2_000));
    }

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
