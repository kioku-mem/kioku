//! Telling what a relocation does, did, or would undo, and listing the relocations.

use crate::relocate::{Relocated, RelocationPlan};
use crate::relocate_undo::RelocationLine;
use std::fmt::Write as _;

fn counts(plan: &RelocationPlan) -> String {
    format!(
        "tasks {} | memories {} | jots {}",
        plan.tasks.len(),
        plan.memories.len(),
        plan.jots.len()
    )
}

fn hangs(plan: &RelocationPlan) -> String {
    plan.hangs_from
        .as_ref()
        .map_or_else(String::new, |(area, drawer)| {
            format!("hangs from area {area} | drawer {drawer} | the area stays there\n")
        })
}

/// What a relocation would do: the line that says it, the line of the area it hangs from, a line for each task of
/// another drawer that stays, and how to do it. A return says so in its first words.
#[must_use]
pub fn plan_report(plan: &RelocationPlan) -> String {
    let counts = counts(plan);
    let mut text = match plan.undo_of {
        None => format!(
            "would relocate {} | from {} to {} | {counts}\n",
            plan.root, plan.from, plan.to
        ),
        Some(of) => format!(
            "would undo relocation #{of} | from {} back to {} | {counts}\n",
            plan.from, plan.to
        ),
    };
    text.push_str(&hangs(plan));
    for (task, drawer) in &plan.stays {
        writeln!(text, "stays {task} | drawer {drawer}").ok();
    }
    text.push_str("nothing was changed: add --yes to do it\n");
    text
}

/// What a relocation did, with the number it was written under, and the area it hangs from when it does.
#[must_use]
pub fn relocated_report(done: &Relocated) -> String {
    let plan = &done.plan;
    let counts = counts(plan);
    match plan.undo_of {
        None => format!(
            "relocated {} | from {} to {} | {counts} | relocation #{}\n{}",
            plan.root,
            plan.from,
            plan.to,
            done.number,
            hangs(plan)
        ),
        Some(of) => format!(
            "undid relocation #{of} | from {} back to {} | {counts} | relocation #{}\n",
            plan.from, plan.to, done.number
        ),
    }
}

/// The list of the relocations, one line each, or the way to say that there is none.
#[must_use]
pub fn list_report(lines: &[RelocationLine]) -> String {
    if lines.is_empty() {
        return "no relocations\n".to_owned();
    }
    let mut text = String::new();
    for line in lines {
        write!(
            text,
            "relocation #{} | {} | from {} to {} | tasks {}",
            line.number, line.task, line.from, line.to, line.tasks
        )
        .ok();
        if let Some(of) = line.undo_of {
            write!(text, " | undo of #{of}").ok();
        }
        text.push('\n');
    }
    text
}
