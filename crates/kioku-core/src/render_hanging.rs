//! Telling the tasks that hang from a memory: the lines that replacing a memory adds and the ones that showing a
//! memory ends with. What people wrote comes out with its control characters escaped.

use crate::memory::MemoryView;
use crate::render::{escape_line, replaced_line};
use crate::supersede::Replaced;
use crate::task_hanging::{Hanging, HangingTask};
use std::fmt::Write as _;

/// What a replacement says: its one line and, when tasks hang from what it replaced, who they are and the two ways
/// to go on with each. Nothing was closed or changed.
#[must_use]
pub fn replaced_report(replaced: &Replaced) -> String {
    let mut text = format!("{}\n", replaced_line(replaced));
    let hanging = &replaced.hanging;
    if hanging.tasks.is_empty() {
        return text;
    }
    text.push_str("alive tasks hang from what was replaced; none was closed or changed:\n");
    for task in &hanging.tasks {
        text.push_str(&listed(task, hanging));
    }
    if hanging.more > 0 {
        writeln!(text, "  {} more", hanging.more).ok();
    }
    for kept in &hanging.kept {
        writeln!(
            text,
            "memory #{} is {}'s and stays current; if it no longer holds, {} has to replace it",
            kept.number,
            escape_line(&kept.owner),
            escape_line(&kept.owner)
        )
        .ok();
    }
    writeln!(
        text,
        "to drop one: kioku close <id> --abandoned --reason <why>\n\
         to follow the new memory: kioku edit <id> --decision {} --reason <why>",
        replaced.id
    )
    .ok();
    text
}

fn listed(task: &HangingTask, hanging: &Hanging) -> String {
    let mut line = format!(
        "  {} | {} | {}",
        task.id,
        task.state,
        escape_line(&task.title)
    );
    if hanging.merged {
        write!(line, " | from #{}", task.memory).ok();
    }
    line.push('\n');
    line
}

/// The lines that end the card of a memory: one for each task pinned to it, and how many more there are.
pub(crate) fn from_this(memory: &MemoryView) -> String {
    let mut text = String::new();
    for task in &memory.tasks {
        writeln!(
            text,
            "from this: {} | {} | {}",
            task.id,
            task.state,
            escape_line(&task.title)
        )
        .ok();
    }
    if memory.more_tasks > 0 {
        writeln!(text, "{} more", memory.more_tasks).ok();
    }
    text
}
