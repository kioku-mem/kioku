//! Telling a dispute: what disputing did, and the lines that `show` adds to a memory or a task that is in one.

use crate::dispute::{Disputed, Disputes};
use crate::render::{escape_line, plural};
use std::fmt::Write as _;

/// What disputing says: the question that was opened, or where the owner already has it.
#[must_use]
pub fn disputed_report(disputed: &Disputed) -> String {
    if disputed.opened {
        return format!(
            "disputed #{} against #{} | task {} | for owner\n{} decides; see the question with: kioku show {}\n",
            disputed.first,
            disputed.second,
            disputed.task,
            escape_line(&disputed.owner),
            disputed.task
        );
    }
    format!(
        "already with the owner: {task}\nadd what you know with: kioku note {task} \"<note>\"\n",
        task = disputed.task
    )
}

/// The lines of the disputes of a memory or a task: the question while it is open and the answer once there is one.
pub(crate) fn dispute_lines(disputes: &Disputes) -> String {
    let mut text = String::new();
    for line in &disputes.lines {
        match &line.answer {
            None => writeln!(
                text,
                "in dispute: {} | {} | the owner decides",
                line.task,
                escape_line(&line.title)
            ),
            Some(answer) => writeln!(text, "resolved in {}: {}", line.task, escape_line(answer)),
        }
        .ok();
    }
    if disputes.more > 0 {
        writeln!(
            text,
            "{}",
            plural(disputes.more, "more dispute", "more disputes")
        )
        .ok();
    }
    text
}
