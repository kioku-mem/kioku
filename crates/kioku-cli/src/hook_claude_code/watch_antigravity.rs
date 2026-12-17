//! The watch of Antigravity. On the first call of a turn, when the owner of the house says something that sounds like a
//! correction or a decision, or messages that count pass, and the caller wrote nothing in the house since then, the
//! answer of `pre-invocation` carries one line for the model alone. It follows the rules of the first version of Kioku:
//! it looks at the message that just arrived, and it speaks after two messages and not after fifteen. What was written
//! is asked to the house, as the watch of Claude Code asks it; the record of this platform says no time, so the mark of
//! the count also keeps how many turns began since the last write, and the look back reads only their messages. It
//! writes only that mark, and every failure of it is silence.

use super::figures::{
    AGY_EVERY, AGY_INPUT, AGY_QUESTION, AGY_SYSTEM, AGY_WORDS, CORRECTIONS, DECISIONS, WATCH_LINE,
    WATCH_QUOTES, WATCH_REACH,
};
use super::tail::parse;
use super::watch::{cutoff, text_with};
use super::watch_phrases::{Phrases, load};
use super::watch_writes::{count, last, turns_since};
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::hook_stop::{record_path, writer};
use crate::nucleus_disk::Folder;
use crate::session::{declared_agent, declared_session, locate_home};
use crate::transcript_lines::LinesFromEnd;
use serde_json::{Map, Value};
use std::path::Path;
use std::time::Instant;

/// How every line of the watch of Antigravity begins: the look back in the record finds its own line by it.
pub(super) const START: &str = "Kioku watch of this chat:";
/// The sentence that goes before the quotes: here the phrases of the house are of corrections and of decisions.
const QUOTES_HEAD: &str = " These may hold a correction or a decision: ";
/// The tags that hold what the owner wrote inside the text of a step.
const REQUEST_OPEN: &str = "<USER_REQUEST>";
const REQUEST_CLOSE: &str = "</USER_REQUEST>";

/// The words that make a step worth parsing.
const NEEDLES: [&[u8]; 2] = [b"USER_INPUT", START.as_bytes()];

/// One message of the owner.
struct Message {
    /// The quote of the message when it holds a phrase of the house: it is a suspect.
    quote: Option<String>,
    /// Whether it asks to think about saving: a suspect, or a message that is long enough and not a loose question.
    counts: bool,
}

/// What the look back found.
#[derive(Default)]
struct Looked {
    /// The messages of the owner since the last order that saves, the newest first.
    messages: Vec<Message>,
    /// The messages that count that are newer than the last line of the watch, or all of them if there is none.
    since_line: usize,
}

/// When the look back of the watch must stop, for the moment that is working.
pub(crate) fn stop(given: &Work<'_>) -> Instant {
    cutoff(given)
}

/// The line of the watch for a call with `fields`, or `None` when it has nothing to say or cannot work. The look back
/// ends at `stop`, and nothing is said once the deadline of the moment is over, at `ends`.
pub(crate) fn line(fields: &Fields, stop: Instant, ends: Instant) -> Option<String> {
    if !first_call(fields) {
        return None;
    }
    let name = declared_agent().ok()??;
    let (store, _) = writer(&name)?;
    let record = record_path(fields.own.get("transcriptPath")?)?;
    let home = locate_home().ok()?;
    let folder = Folder::of(&home).ok()?;
    let session = declared_session()?;
    let began = count(&folder, &session, &store)?;
    let written = last(&store, &name, &began, &folder, &session).ok()?;
    let turns = turns_since(&began, written.as_ref()).ok()?;
    let phrases = load(&home, CORRECTIONS).with(load(&home, DECISIONS));
    let looked = look(&record, &phrases, turns, stop)?;
    let (count, quotes) = speaks(&looked)?;
    if Instant::now() >= ends {
        return None;
    }
    Some(text_with(
        START,
        QUOTES_HEAD,
        count,
        written.as_ref(),
        ("chat", &began.began),
        &quotes,
    ))
}

/// Whether the call is the first of the turn: the number of the call is 0, null or not there.
fn first_call(fields: &Fields) -> bool {
    match fields.own.get("invocationNum") {
        None | Some(Value::Null) => true,
        Some(Value::Number(number)) => number.as_i64() == Some(0),
        Some(_) => false,
    }
}

/// How many messages count and which quotes to give, when the watch speaks: the message that just arrived holds a phrase
/// of the house, or two messages that count are newer than its last line.
fn speaks(looked: &Looked) -> Option<(usize, Vec<String>)> {
    let newest = looked.messages.first()?;
    if newest.quote.is_none() && looked.since_line < AGY_EVERY {
        return None;
    }
    let mut quotes: Vec<String> = looked
        .messages
        .iter()
        .filter_map(|message| message.quote.clone())
        .take(WATCH_QUOTES)
        .collect();
    quotes.reverse();
    let count = looked
        .messages
        .iter()
        .filter(|message| message.counts)
        .count();
    Some((count, quotes))
}

/// Reads the record at `path` from its end, step by step, until forty messages, or the messages of the `turns` that began
/// since the last write when there is one. `None` when the record cannot be opened or `until` comes before the look is
/// over.
fn look(path: &Path, phrases: &Phrases, turns: Option<usize>, until: Instant) -> Option<Looked> {
    let mut found = Looked::default();
    let mut its_own = false;
    let reach = turns.map_or(WATCH_REACH, |turns| turns.min(WATCH_REACH));
    for bytes in LinesFromEnd::open(path)? {
        if Instant::now() >= until {
            return None;
        }
        if bytes.len() > WATCH_LINE
            || !NEEDLES
                .iter()
                .any(|needle| bytes.windows(needle.len()).any(|window| window == *needle))
        {
            continue;
        }
        let Some(step) = parse(&bytes) else {
            continue;
        };
        match step.get("type").and_then(Value::as_str) {
            Some(AGY_SYSTEM) if is_its_own(&step) => its_own = true,
            Some(AGY_INPUT) => {
                let Some(text) = request(&step) else {
                    continue;
                };
                let quote = phrases.quote_of(&text);
                let counts = quote.is_some() || asks_to_save(&text);
                if counts && !its_own {
                    found.since_line = found.since_line.saturating_add(1);
                }
                found.messages.push(Message { quote, counts });
                if found.messages.len() >= reach {
                    break;
                }
            }
            _ => {}
        }
    }
    Some(found)
}

/// The text of a step of the owner: what is inside `USER_REQUEST`, or all of the content when the tags are not there.
/// `None` when the content is not a text or is blank.
fn request(step: &Map<String, Value>) -> Option<String> {
    let content = step.get("content")?.as_str()?;
    let inside = content
        .find(REQUEST_OPEN)
        .and_then(|at| content.get(at.saturating_add(REQUEST_OPEN.len())..))
        .and_then(|rest| rest.find(REQUEST_CLOSE).and_then(|end| rest.get(..end)));
    let text = inside.unwrap_or(content).trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Whether a message that holds no phrase counts: it has at least eight words, and it is not a question of fewer than
/// twenty.
fn asks_to_save(text: &str) -> bool {
    let words = text.split_whitespace().count();
    words >= AGY_WORDS && !(text.contains('?') && words < AGY_QUESTION)
}

/// Whether a step is a line that the watch itself left: a step of the system that holds the fixed beginning.
fn is_its_own(step: &Map<String, Value>) -> bool {
    match step.get("content") {
        Some(Value::String(text)) => text.contains(START),
        Some(other) => other.to_string().contains(START),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(value: &Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    // the text of a step of the owner is what is inside the tags, or all of it without them; anything that is not a text, or
    // is blank, is nothing.
    #[test]
    fn the_request_is_what_is_inside_the_tags() {
        let step = |content: Value| object(&json!({"type": "USER_INPUT", "content": content}));
        let text = |content: Value| request(&step(content));
        assert_eq!(
            text(json!("<USER_REQUEST>\n a b \n</USER_REQUEST>\nx")).as_deref(),
            Some("a b")
        );
        assert_eq!(text(json!("plain  ")).as_deref(), Some("plain"));
        assert_eq!(
            text(json!("<USER_REQUEST>\na")).as_deref(),
            Some("<USER_REQUEST>\na")
        );
        assert_eq!(text(json!("<USER_REQUEST></USER_REQUEST>")), None);
        for bad in [json!(null), json!(7), json!(["a"]), json!("  ")] {
            assert_eq!(text(bad), None);
        }
    }

    // a message counts with eight words, unless it is a question of fewer than twenty.
    #[test]
    fn eight_words_count_and_a_loose_question_does_not() {
        let words = |n: usize, mark: &str| format!("{}{mark}", vec!["w"; n].join(" "));
        assert!(!asks_to_save(&words(7, "")));
        assert!(asks_to_save(&words(8, "")));
        assert!(!asks_to_save(&words(19, "?")));
        assert!(asks_to_save(&words(20, "?")));
        assert!(asks_to_save(&words(8, ".")));
    }

    // the line of the watch of Antigravity begins with its own start, which is not the one of Claude Code, and the page
    // carries it as the program builds it, with a write and the quotes, and with no write.
    #[test]
    fn the_page_carries_the_two_forms_of_the_line() {
        assert!(!START.starts_with(super::super::watch::START));
        assert!(!super::super::watch::START.starts_with(START));
        let page = include_str!("../../../../docs/reference/hooks-antigravity.md");
        let template = super::super::watch::template;
        assert!(page.contains(&template(START, QUOTES_HEAD, "chat", true)));
        assert!(page.contains(&template(START, QUOTES_HEAD, "chat", false)));
    }
}
