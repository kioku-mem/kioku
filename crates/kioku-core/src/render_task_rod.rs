//! Telling what a task says of when it is done: the lines `show` adds to the card of a task. What people wrote comes
//! out with its control characters escaped.

use crate::render::{escape_line, plural};
use crate::render_task_order::waits_suffix;
use crate::task_decision::DecisionView;
use crate::task_show::{ChildView, TaskView};
use crate::task_stuck::Marked;
use std::fmt::Write as _;

/// The lines of the card that tell the done-when and the stuck mark of a task; a task without them has none.
pub(crate) fn rod_lines(view: &TaskView) -> String {
    let mut text = String::new();
    if let Some(rod) = &view.done_when {
        writeln!(text, "done when: {}", escape_line(rod)).ok();
    }
    if let Some(missing) = &view.stuck {
        writeln!(text, "stuck: {}", escape_line(missing)).ok();
    }
    if let Some(decision) = &view.decision {
        text.push_str(&decision_lines(&view.id, decision));
    }
    text
}

/// The memory a task comes from: its number, its title and whether it still counts; when it was replaced, the command
/// that pins the task to the one that counts today. An agent that does not see the memory is told only the number.
fn decision_lines(id: &str, decision: &DecisionView) -> String {
    let Some(title) = &decision.title else {
        return format!("decision: #{} | not visible to you\n", decision.number);
    };
    let standing = match decision.today {
        Some(today) => format!("superseded by #{today}"),
        None => decision.standing.clone(),
    };
    let mut text = format!(
        "decision: #{} | {} | {standing}\n",
        decision.number,
        escape_line(title)
    );
    if let Some(today) = decision.today {
        writeln!(
            text,
            "to follow the new memory: kioku edit {id} --decision {today} --reason <why>"
        )
        .ok();
    }
    text
}

/// A child of a task as a line of its card: its state, its title, whether it is a debt, what it lacks when it is stuck
/// and what it waits for.
pub(crate) fn child_line(child: &ChildView) -> String {
    let mut line = format!(
        "child {} | {} | {}",
        child.id,
        child.state,
        escape_line(&child.title)
    );
    if child.debt {
        line.push_str(" | debt");
    }
    if let Some(missing) = &child.stuck {
        write!(line, " | stuck: {}", escape_line(missing)).ok();
    }
    line.push_str(&waits_suffix(&child.waits));
    line.push('\n');
    line
}

/// What marking a task says: one line that names the task and what it lacks, or that the mark is gone.
#[must_use]
pub fn marked_line(marked: &Marked) -> String {
    let proof = crate::render_task_edit::proof_line(marked.phrase);
    match &marked.missing {
        Some(text) => format!(
            "stuck {} | missing: {}\n{proof}",
            marked.id,
            escape_line(text)
        ),
        None => format!("unstuck {}\n{proof}", marked.id),
    }
}

/// The closed steps of a work: a line for each one named, how many more there are, or, when the work is closed and they
/// are folded, how many there are and how to see them.
pub(crate) fn closed_step_lines(view: &TaskView) -> String {
    let mut text: String = view.closed_steps.iter().map(child_line).collect();
    if view.more_closed_steps > 0 {
        writeln!(
            text,
            "{}",
            plural(
                view.more_closed_steps,
                "more closed step",
                "more closed steps"
            )
        )
        .ok();
    }
    match view.folded_steps {
        0 => {}
        1 => {
            writeln!(
                text,
                "1 closed step (see it with: kioku show {} --all)",
                view.id
            )
            .ok();
        }
        many => {
            writeln!(
                text,
                "{many} closed steps (see them with: kioku show {} --all)",
                view.id
            )
            .ok();
        }
    }
    text
}
