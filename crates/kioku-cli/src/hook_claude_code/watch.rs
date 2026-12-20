//! The watch. When the person says something that sounds like a correction, or many messages of the person pass, and the
//! caller wrote nothing in the house since then, the answer of the moment that runs when the person writes carries one
//! line, for the model alone. Whether something was written is asked to the house; the record of the conversation is
//! read only to count the messages of the person. It does not stop anything, it opens no turn and it says nothing to the
//! person. It writes only the mark of when its count began, and every failure of it is silence.

use super::figures::{CORRECTIONS, WATCH_EVERY, WATCH_QUOTES, WATCH_REST};
use super::watch_phrases::{Phrases, load};
use super::watch_record::{Looked, look};
use super::watch_writes::{Written, count, last, shown};
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::hook_stop::{record_path, writer};
use crate::nucleus_disk::Folder;
use crate::session::{declared_agent, declared_session, locate_home};
use serde_json::Value;
use std::time::{Duration, Instant};

/// How every line of the watch begins: the look back in the record finds a line of the watch by it.
pub(crate) const START: &str = "Kioku watch:";
/// What the line says after the count and the quotes.
const TAIL: &str = " What a later session will need is saved with `kioku save`, or with `kioku session agree` when it is how you work together now.";
/// The sentence that goes before the quotes in Claude Code, where only corrections are looked for.
const QUOTES_HEAD: &str = " These may hold a correction: ";

/// What the line says of the writes of the caller: the last one since the count began, or none since it began.
pub(super) enum Since<'a> {
    Write { what: &'a str, at: &'a str },
    Nothing { place: &'a str, began: &'a str },
}

impl Since<'_> {
    fn said(&self) -> String {
        match self {
            Self::Write { what, at } => format!("since your last write in Kioku ({what}, {at})"),
            Self::Nothing { place, began } => {
                format!("and no write of yours in Kioku since this {place} began ({began})")
            }
        }
    }
}

/// The line of the watch that begins with `start`, for `count` messages, what was written and these quotes (already
/// between quotes and escaped, the older first), with `head` before them.
fn compose(start: &str, head: &str, count: &str, since: &Since<'_>, quotes: &str) -> String {
    let said = if quotes.is_empty() {
        String::new()
    } else {
        format!("{head}{quotes}.")
    };
    format!(
        "{start} {count} of the person {}.{said}{TAIL}",
        since.said()
    )
}

/// The line of a watch as the library shows it: with the count, the write, the time and the quotes as places to fill.
#[cfg(test)]
pub(crate) fn template(start: &str, head: &str, place: &str, written: bool) -> String {
    let since = if written {
        Since::Write {
            what: "<what>",
            at: "<time>",
        }
    } else {
        Since::Nothing {
            place,
            began: "<time>",
        }
    };
    let quotes = if written {
        "\"<quote>\"; \"<quote>\""
    } else {
        ""
    };
    compose(start, head, "<n> messages", &since, quotes)
}

/// The line of a watch that begins with `start` and has `head` before its quotes, for `count` messages, the last write
/// of the caller (or when the count of the `place` began, when there is none) and these quotes.
pub(crate) fn text_with(
    start: &str,
    head: &str,
    count: usize,
    written: Option<&Written>,
    (place, began): (&str, &str),
    quotes: &[String],
) -> String {
    let noun = if count == 1 { "message" } else { "messages" };
    let (at, began) = (written.map(|w| shown(&w.at)), shown(began));
    let since = match (written, &at) {
        (Some(write), Some(at)) => Since::Write {
            what: &write.what,
            at,
        },
        _ => Since::Nothing {
            place,
            began: &began,
        },
    };
    compose(
        start,
        head,
        &format!("{count} {noun}"),
        &since,
        &quotes.join("; "),
    )
}

/// When the look back in the record must stop: the first sixty percent of the deadline of the moment are the most it may
/// take, so that a long record never costs the moment its answer.
pub(crate) fn cutoff(given: &Work<'_>) -> Instant {
    let rest = Duration::from_millis(given.seconds.saturating_mul(400));
    given.ends.checked_sub(rest).unwrap_or(given.ends)
}

/// The line of the watch for a call with `fields` in the moment that runs when the person writes, or `None` when the
/// watch has nothing to say or cannot work. The look back ends at `stop`, and nothing is said once the deadline of the
/// moment is over, at `ends`.
pub(super) fn line(fields: &Fields, stop: Instant, ends: Instant) -> Option<String> {
    if of_a_subagent(fields) {
        return None;
    }
    let name = declared_agent().ok()??;
    let (store, _) = writer(&name)?;
    let record = record_path(fields.own.get("transcript_path")?)?;
    let home = locate_home().ok()?;
    let folder = Folder::of(&home).ok()?;
    let session = declared_session()?;
    let began = count(&folder, &session, &store)?;
    let written = last(&store, &name, &began, &folder, &session).ok()?;
    let after = written.as_ref().map(|write| write.at.as_str());
    let looked = look(&record, after, stop)?;
    let said = speaks(&looked, &load(&home, CORRECTIONS))?;
    if Instant::now() >= ends {
        return None;
    }
    Some(text_with(
        START,
        QUOTES_HEAD,
        said.0,
        written.as_ref(),
        ("session", &began.began),
        &said.1,
    ))
}

/// Whether the input is the one of a subagent: only an `agent_id` that is a text with something in it says it.
fn of_a_subagent(fields: &Fields) -> bool {
    matches!(fields.own.get("agent_id"), Some(Value::String(id)) if !id.is_empty())
}

/// How many messages count and which quotes to give, when the watch speaks: there is a message with a phrase of the
/// house in it, or fifteen messages or more; and it is not resting after a line of its own.
pub(crate) fn speaks(looked: &Looked, phrases: &Phrases) -> Option<(usize, Vec<String>)> {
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

    fn write() -> Written {
        Written {
            at: "2026-12-13T14:10:00.823Z".to_owned(),
            what: "saved #7".to_owned(),
        }
    }

    fn text(count: usize, written: Option<&Written>, quotes: &[String]) -> String {
        let began = ("session", "2026-12-13T09:00:00.000Z");
        text_with(START, QUOTES_HEAD, count, written, began, quotes)
    }

    // the line says facts and not orders, in ASCII, with no bar and no name of the variable of the house, and its beginning
    // is the fixed one.
    #[test]
    fn the_line_says_facts() {
        for text in [
            template(START, QUOTES_HEAD, "session", true),
            template(START, QUOTES_HEAD, "session", false),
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

    // the page of the moments of Claude Code carries the line as the program builds it, with a write and the quotes, and
    // with no write.
    #[test]
    fn the_page_carries_the_two_forms_of_the_line() {
        let page = include_str!("../../../../docs/reference/hooks-claude-code.md");
        assert!(page.contains(&template(START, QUOTES_HEAD, "session", true)));
        assert!(page.contains(&template(START, QUOTES_HEAD, "session", false)));
    }

    // a count of one is a message, more are messages, the write and the beginning are said with their time, and the quotes
    // are joined with a semicolon.
    #[test]
    fn the_count_the_write_and_the_quotes_are_in_the_line() {
        assert!(text(1, None, &[]).starts_with(&format!(
            "{START} 1 message of the person and no write of yours in Kioku since this session began (2026-12-13 09:00 UTC). What"
        )));
        let quotes = ["\"a\"".to_owned(), "\"b\"".to_owned()];
        assert!(text(40, Some(&write()), &quotes).starts_with(&format!(
            "{START} 40 messages of the person since your last write in Kioku (saved #7, 2026-12-13 14:10 UTC). These may hold a correction: \"a\"; \"b\". What"
        )));
    }

    // the longest line there can be, with two quotes of a hundred letters that are written with ten units each, with the
    // warning of the window before it, is far inside what a hook can give.
    #[test]
    fn the_longest_line_fits_in_what_a_hook_can_give() {
        let heavy = format!("\"{}\"", "\\u{10ffff}".repeat(100));
        let line = text(40, Some(&write()), &[heavy.clone(), heavy]);
        let both = format!("{}\n{line}", super::super::warning::FOR_OWNER);
        assert!(units(&both) <= LIMIT, "{}", units(&both));
    }
}
