//! Which live steps of the work ask for an answer when a task is closed as done, and in which order: the steps that what
//! the task keeps names by their id, and the older steps that talk about the same as the task. This is the one place that
//! chooses what asks and what is only shown.

use crate::error::Result;
use crate::language::{self, Language};
use crate::stems;
use crate::task::TaskRow;
use crate::task_close::CloseTask;
use crate::task_words::{self, Likeness};
use rusqlite::Connection;
use std::cmp::Ordering;

/// Why a step asks for an answer: where what the task keeps names it, how alike it is to the task, or both.
pub(crate) struct Why {
    pub(crate) named: Option<String>,
    pub(crate) alike: Option<Likeness>,
}

/// What a live step of the work does at the closing.
pub(crate) enum Verdict {
    /// It asks for an answer.
    Ask(Why),
    /// It is only shown.
    See,
    /// It waits for the owner and talks about the same: it is only shown, with the mark that says whose it is.
    SeeForOwner,
}

/// Decides what a step does. Only an older step asks: one that what the task keeps names, or one that shares 0.35 or
/// more of the words of the shorter text with the task. A step born after the task is only shown. A task that waits for
/// the owner never asks because it talks about the same: it is shown with its mark; one that is named still asks.
pub(crate) fn verdict(
    older: bool,
    for_owner: bool,
    named: Option<String>,
    alike: Option<Likeness>,
) -> Verdict {
    if !older {
        return Verdict::See;
    }
    let alike = alike.filter(|likeness| likeness.reaches_task_floor());
    if named.is_none() && alike.is_none() {
        return Verdict::See;
    }
    if named.is_none() && for_owner {
        return Verdict::SeeForOwner;
    }
    Verdict::Ask(Why { named, alike })
}

/// How two steps that ask come out: the ones that are named first, oldest first; then the ones that are only alike, the
/// most alike first and, with the same likeness, the oldest first. The number beside each `Why` is its order of birth.
pub(crate) fn rank(one: (&Why, i64), other: (&Why, i64)) -> Ordering {
    let (first, second) = (one.0, other.0);
    match (&first.named, &second.named) {
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), Some(_)) => one.1.cmp(&other.1),
        (None, None) => closer(first.alike, second.alike).then_with(|| one.1.cmp(&other.1)),
    }
}

/// The most alike first: the bigger part of the shorter text.
fn closer(one: Option<Likeness>, other: Option<Likeness>) -> Ordering {
    let (Some(one), Some(other)) = (one, other) else {
        return Ordering::Equal;
    };
    let mine = one.shared.saturating_mul(other.shortest);
    let theirs = other.shared.saturating_mul(one.shortest);
    theirs.cmp(&mine)
}

/// The words of the task that is closed, read once with the language of the house.
pub(crate) struct Closing {
    language: Language,
    words: Vec<String>,
}

impl Closing {
    /// Reads the title, the why, the description, the reason of the closing and the titles of the current memories of the
    /// task.
    ///
    /// # Errors
    /// Returns a refusal that names `kioku admin language` when the language of the house is not one the program knows.
    pub(crate) fn read(conn: &Connection, row: &TaskRow, close: &CloseTask<'_>) -> Result<Self> {
        let language = language::current(conn)?;
        let mut text = format!(
            "{}\n{}\n{}\n{}",
            row.title,
            row.why,
            row.description.as_deref().unwrap_or_default(),
            close.reason
        );
        let mut statement = conn.prepare(
            "SELECT title FROM memory WHERE task = ?1 AND state = 'current' ORDER BY id",
        )?;
        let titles = statement
            .query_map([&row.id], |found| found.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for title in titles {
            text.push('\n');
            text.push_str(&title);
        }
        Ok(Self {
            language,
            words: stems::words(&text, language),
        })
    }

    /// How alike a step is to the task: its text is its title, its short name, its why and its description.
    pub(crate) fn likeness(&self, step_text: &str) -> Option<Likeness> {
        task_words::compare(&self.words, &stems::words(step_text, self.language))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn like(shared: usize, shortest: usize) -> Likeness {
        Likeness {
            shared,
            shortest,
            longest: shortest,
        }
    }

    fn why(named: bool, shared: usize, shortest: usize) -> Why {
        Why {
            named: named.then(|| "the reason".to_owned()),
            alike: Some(like(shared, shortest)),
        }
    }

    #[test]
    fn only_an_older_step_that_is_named_or_alike_asks() {
        assert!(matches!(verdict(true, false, None, None), Verdict::See));
        assert!(matches!(
            verdict(true, false, None, Some(like(6, 20))),
            Verdict::See
        ));
        assert!(matches!(
            verdict(true, false, None, Some(like(7, 20))),
            Verdict::Ask(_)
        ));
        assert!(matches!(
            verdict(true, false, Some("x".to_owned()), None),
            Verdict::Ask(_)
        ));
        assert!(matches!(
            verdict(false, false, Some("x".to_owned()), Some(like(5, 5))),
            Verdict::See
        ));
    }

    #[test]
    fn a_task_of_the_owner_is_shown_when_alike_and_asks_when_named() {
        assert!(matches!(
            verdict(true, true, None, Some(like(7, 20))),
            Verdict::SeeForOwner
        ));
        assert!(matches!(
            verdict(true, true, None, Some(like(6, 20))),
            Verdict::See
        ));
        assert!(matches!(verdict(true, true, None, None), Verdict::See));
        assert!(matches!(
            verdict(true, true, Some("x".to_owned()), Some(like(7, 20))),
            Verdict::Ask(_)
        ));
        assert!(matches!(
            verdict(false, true, None, Some(like(7, 20))),
            Verdict::See
        ));
    }

    #[test]
    fn named_first_then_the_most_alike_then_the_oldest() {
        let named = why(true, 0, 5);
        let high = why(false, 3, 4);
        let low = why(false, 2, 4);
        assert_eq!(rank((&named, 9), (&high, 1)), Ordering::Less);
        assert_eq!(rank((&high, 1), (&named, 9)), Ordering::Greater);
        assert_eq!(rank((&named, 2), (&named, 9)), Ordering::Less);
        assert_eq!(rank((&high, 9), (&low, 1)), Ordering::Less);
        assert_eq!(rank((&low, 1), (&high, 9)), Ordering::Greater);
        let same = why(false, 3, 6);
        let half = why(false, 2, 4);
        assert_eq!(rank((&same, 5), (&half, 3)), Ordering::Greater);
        assert_eq!(rank((&same, 3), (&half, 5)), Ordering::Less);
    }
}
