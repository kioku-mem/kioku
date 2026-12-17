//! The words of the stop of closing a task as done: what was not closed and why, the steps to answer for, the ones shown
//! beside them, how many more the work has and how to answer.

use crate::render::escape_line;
use crate::task::TaskRow;
use crate::task_close_alike::Why;
use crate::task_close_plan::Candidate;
use std::fmt::Write as _;

/// The most steps the stop shows; the others are counted.
const MOST_LINES: usize = 3;

/// A live step of the work that asks for an answer, and why.
pub(crate) struct Ask<'a> {
    pub(crate) candidate: &'a Candidate,
    pub(crate) why: Why,
}

/// A live step of the work that is only shown, and whether it waits for the owner and talks about the same.
pub(crate) struct Seen<'a> {
    pub(crate) candidate: &'a Candidate,
    pub(crate) for_owner: bool,
}

/// The id, the state and the title of a step, and who holds it when `holder` says so.
fn describe(candidate: &Candidate, holder: bool) -> String {
    let mut text = format!(
        "{} | {} | {}",
        candidate.id,
        candidate.state,
        escape_line(&candidate.title)
    );
    if let Some(held) = candidate.holder.as_ref().filter(|_| holder) {
        write!(text, " | held by {}", escape_line(held)).ok();
    }
    text
}

/// What follows `see`: the step as the stop tells it, with the mark of the owner when it waits for the owner.
pub(crate) fn see_line(seen: &Seen<'_>) -> String {
    let mut line = describe(seen.candidate, !seen.for_owner);
    if seen.for_owner {
        line.push_str(" | for owner");
    }
    line
}

fn ask_line(ask: &Ask<'_>) -> String {
    let mut line = format!("ask {}", describe(ask.candidate, true));
    if let Some(source) = &ask.why.named {
        write!(line, " | named in {source}").ok();
    }
    if let Some(likeness) = ask.why.alike {
        write!(
            line,
            " | alike ({} of {} words)",
            likeness.shared, likeness.shortest
        )
        .ok();
    }
    line
}

/// What makes the closing stop: the steps that what the task keeps names, the steps that are only alike, or both.
fn cause(asks: &[Ask<'_>]) -> &'static str {
    let named = asks.iter().any(|ask| ask.why.named.is_some());
    let alike = asks.iter().any(|ask| ask.why.named.is_none());
    match (named, alike) {
        (true, false) => "it names live steps of its work",
        (false, true) => "it is alike to live steps of its work",
        _ => "it names live steps of its work and is alike to live steps of its work",
    }
}

/// The stop, with the steps that ask first and then the ones that are only shown, three lines at most.
pub(crate) fn stop(row: &TaskRow, asks: &[Ask<'_>], sees: &[Seen<'_>]) -> String {
    let mut text = format!(
        "not closed {} | {} | {}; nothing was written\n",
        row.id,
        escape_line(&row.title),
        cause(asks)
    );
    let mut shown = 0_usize;
    for ask in asks.iter().take(MOST_LINES) {
        writeln!(text, "{}", ask_line(ask)).ok();
        shown = shown.saturating_add(1);
    }
    for seen in sees.iter().take(MOST_LINES.saturating_sub(shown)) {
        writeln!(text, "see {}", see_line(seen)).ok();
        shown = shown.saturating_add(1);
    }
    let more = asks.len().saturating_add(sees.len()).saturating_sub(shown);
    if more > 0 {
        writeln!(text, "{more} more in the work").ok();
    }
    text.push_str(
        "answer for each ask line in the same command: --also <step> closes it too, with the same proof; --keep <step> leaves it alive; --keep-all leaves every step alive",
    );
    text
}
