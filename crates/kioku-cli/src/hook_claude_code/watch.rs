//! The watch. When the owner of the house says something that sounds like a correction and nothing is saved in Kioku, or
//! many messages of the owner pass with nothing saved, the answer of the moment that runs when the person writes and of the
//! one that runs after a batch of tools carries one line, for the model alone. It does not stop anything, it opens no turn
//! and it says nothing to the person. It writes nothing, and every failure of it is silence.

use super::figures::{CORRECTIONS, WATCH_EVERY, WATCH_QUOTES, WATCH_REST};
use super::watch_phrases::{Phrases, load};
use super::watch_record::{Looked, look, saves};
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::hook_stop::{record_path, writer};
use crate::nucleus_disk::Folder;
use crate::session::{declared_agent, locate_home};
use serde_json::Value;
use std::time::{Duration, Instant};

/// How every line of the watch begins: the look back in the record finds a line of the watch by it.
pub(super) const START: &str = "Nothing was saved in Kioku since your last note";
/// What the line says after the count and the quotes.
const TAIL: &str = " A rule, a decision or something left to do that is not saved is lost when this session ends, and the owner of the house has to say it again. What holds one is saved in this turn with `kioku save`, in the owner's words and without comment, or with `kioku session agree` when it is how you work together now; what is only talk needs nothing.";
/// The sentence that goes before the quotes in Claude Code, where only corrections are looked for.
const QUOTES_HEAD: &str = " These may hold a correction: ";

/// The line of the watch that begins with `start`, for `count` messages and these quotes (already between quotes and
/// escaped, the older first), with `head` before them.
fn compose(start: &str, head: &str, count: &str, quotes: &str) -> String {
    let said = if quotes.is_empty() {
        String::new()
    } else {
        format!("{head}{quotes}.")
    };
    format!("{start} ({count} of the owner of the house since then).{said}{TAIL}")
}

/// The line of a watch as the README shows it: with the count and the quotes as places to fill.
#[cfg(test)]
pub(super) fn template(start: &str, head: &str, with_quotes: bool) -> String {
    compose(
        start,
        head,
        "<n> messages",
        if with_quotes {
            "\"<quote>\"; \"<quote>\""
        } else {
            ""
        },
    )
}

fn text(count: usize, quotes: &[String]) -> String {
    text_with(START, QUOTES_HEAD, count, quotes)
}

/// The line of a watch that begins with `start` and has `head` before its quotes, for `count` messages and these quotes.
pub(super) fn text_with(start: &str, head: &str, count: usize, quotes: &[String]) -> String {
    let noun = if count == 1 { "message" } else { "messages" };
    compose(start, head, &format!("{count} {noun}"), &quotes.join("; "))
}

/// When the look back in the record must stop: the first sixty percent of the deadline of the moment are the most it may
/// take, so that a long record never costs the moment its answer (the warning of the window comes first).
pub(super) fn cutoff(given: &Work<'_>) -> Instant {
    let rest = Duration::from_millis(given.seconds.saturating_mul(400));
    given.ends.checked_sub(rest).unwrap_or(given.ends)
}

/// The line of the watch for the moment that is working, or `None` when the watch has nothing to say or cannot work.
pub(super) fn line(given: &Work<'_>) -> Option<String> {
    let fields = given.fields;
    if of_a_subagent(fields) {
        return None;
    }
    let name = declared_agent().ok()??;
    writer(&name)?;
    let record = record_path(fields.own.get("transcript_path")?)?;
    let home = locate_home().ok()?;
    Folder::of(&home).ok()?;
    let looked = look(&record, &saving_calls(&fields.own), cutoff(given))?;
    if looked.covered {
        return None;
    }
    let said = speaks(&looked, &load(&home, CORRECTIONS))?;
    if given.is_late() {
        return None;
    }
    Some(text(said.0, &said.1))
}

/// Whether the input is the one of a subagent: only an `agent_id` that is a text with something in it says it.
fn of_a_subagent(fields: &Fields) -> bool {
    matches!(fields.own.get("agent_id"), Some(Value::String(id)) if !id.is_empty())
}

/// The ids of the calls of the batch of the input that save. A call with no id, or with an empty one, is not counted: a
/// result cannot say whether it failed.
fn saving_calls(own: &serde_json::Map<String, Value>) -> Vec<String> {
    let calls = own.get("tool_calls").and_then(Value::as_array);
    calls
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter_map(|call| {
            let id = call
                .get("tool_use_id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())?;
            let name = call.get("tool_name").and_then(Value::as_str)?;
            saves(name, call.get("tool_input")).then(|| id.to_owned())
        })
        .collect()
}

/// How many messages count and which quotes to give, when the watch speaks: there is a message with a phrase of the
/// house in it, or fifteen messages or more; and it is not resting after a line of its own.
fn speaks(looked: &Looked, phrases: &Phrases) -> Option<(usize, Vec<String>)> {
    let count = looked.messages.len();
    if looked.rested && count < WATCH_REST {
        return None;
    }
    let mut quotes: Vec<String> = looked
        .messages
        .iter()
        .filter_map(|message| phrases.quote_of(message))
        .take(WATCH_QUOTES)
        .collect();
    if quotes.is_empty() && count < WATCH_EVERY {
        return None;
    }
    quotes.reverse();
    Some((count, quotes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook_stop_text::{LIMIT, units};

    // the line says facts and not orders, in ASCII, with no bar and no name of the variable of the house, and its beginning
    // is the fixed one.
    #[test]
    fn the_line_says_facts() {
        for text in [
            template(START, QUOTES_HEAD, true),
            template(START, QUOTES_HEAD, false),
        ] {
            assert!(text.starts_with(START));
            let lower = text.to_lowercase();
            for word in ["mandatory", "required", "obligatory", "must"] {
                assert!(!lower.contains(word), "{word}");
            }
            for order in [
                "Tell ",
                "Do not ",
                "Never ",
                "Please",
                "Make sure",
                "Remember",
                "Always ",
                "Ask ",
            ] {
                assert!(
                    !text.split(". ").any(|part| part.starts_with(order)),
                    "{order}"
                );
            }
            assert!(text.bytes().all(|byte| (0x20..=0x7e).contains(&byte)));
            assert!(!text.contains('|') && !text.contains('/') && !text.contains("KIOKU_HOME"));
            assert!(text.contains("kioku save") && text.contains("kioku session agree"));
        }
    }

    // the README carries the line as the program builds it, with and without the quotes.
    #[test]
    fn the_readme_carries_the_two_forms_of_the_line() {
        let readme = include_str!("../../../../README.md");
        assert!(readme.contains(&template(START, QUOTES_HEAD, true)));
        assert!(readme.contains(&template(START, QUOTES_HEAD, false)));
    }

    // a count of one is a message, more are messages, and the quotes are joined with a semicolon.
    #[test]
    fn the_count_and_the_quotes_are_in_the_line() {
        assert!(text(1, &[]).starts_with(&format!(
            "{START} (1 message of the owner of the house since then). A rule"
        )));
        assert!(text(40, &[]).contains("(40 messages of"));
        let quotes = ["\"a\"".to_owned(), "\"b\"".to_owned()];
        assert!(text(2, &quotes).contains("(2 messages of the owner of the house since then). These may hold a correction: \"a\"; \"b\". A rule"));
    }

    // the longest line there can be, with two quotes of a hundred letters that are written with ten units each, with the
    // warning of the window before it, is far inside what a hook can give.
    #[test]
    fn the_longest_line_fits_in_what_a_hook_can_give() {
        let heavy = format!("\"{}\"", "\\u{10ffff}".repeat(100));
        let line = text(40, &[heavy.clone(), heavy]);
        let both = format!("{}\n{line}", super::super::warning::FOR_OWNER);
        assert!(units(&both) <= LIMIT, "{}", units(&both));
    }
}
