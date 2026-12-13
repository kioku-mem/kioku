//! The answer of a stop of the door of saving: each alike memory whole, with its header, its body quoted and the command that
//! corrects it, and the ticket that saves anyway.

use crate::render::{escape_line, quote_body};
use crate::save_door::{Alike, Draft};

/// The most memories the answer shows.
pub(crate) const SHOWN: usize = 3;
/// The most letters of the body of a memory that the answer shows.
const BODY_LETTERS: usize = 1500;

fn header(alike: &Alike, caller: &str) -> String {
    let whose = if alike.owner == caller {
        "yours"
    } else {
        alike.owner.as_str()
    };
    let place = match (&alike.task, alike.of_the_task) {
        (_, true) => String::new(),
        (Some(other), false) => format!(" | in {}", escape_line(other)),
        (None, false) => " | loose in the drawer".to_owned(),
    };
    let from = alike.common.as_ref().map_or_else(String::new, |common| {
        format!(" | common area {} | drawer {}", common.area, common.drawer)
    });
    format!(
        "  does it correct #{}? | {whose} | {} | {}{place}{from}",
        alike.id,
        alike.day,
        escape_line(&alike.title)
    )
}

/// The body quoted, each line under the header, cut at the most letters with a line that says how to read it whole.
fn body(alike: &Alike) -> Vec<String> {
    let kept: String = alike.body.chars().take(BODY_LETTERS).collect();
    let mut lines: Vec<String> = quote_body(&kept)
        .lines()
        .map(|line| format!("  {line}"))
        .collect();
    if alike.body.chars().count() > BODY_LETTERS {
        lines.push(format!(
            "  > ... cut at {BODY_LETTERS} letters; read it whole with kioku show {}",
            alike.id
        ));
    }
    lines
}

/// The command that corrects a memory, and for the memory of another agent what that command does and whom to tell.
fn correct(alike: &Alike, draft: &Draft<'_>) -> Vec<String> {
    let mut lines = vec![format!(
        "  correct it with: kioku supersede {} --reason \"<what changed>\" -- \"<title>\" \"<text>\"",
        alike.id
    )];
    if alike.owner != draft.caller {
        let tell = draft.task.map_or_else(String::new, |task| {
            format!(" with `kioku note {} <text>`", escape_line(task))
        });
        lines.push(format!(
            "  it is of {owner}: supersede copies it and replaces your copy, theirs is not touched; then tell {owner}{tell}",
            owner = alike.owner
        ));
    }
    lines
}

/// The answer of the stop, with no line break at the end.
pub(crate) fn answer(draft: &Draft<'_>, found: &[Alike], ticket: &str) -> String {
    let shown = found.get(..SHOWN).unwrap_or(found);
    let mut lines = vec![match draft.task {
        Some(task) => format!(
            "stopped before saving in {} | these current memories look alike",
            escape_line(task)
        ),
        None => format!(
            "stopped before saving loose in drawer {} | these current memories look alike",
            draft.drawer
        ),
    }];
    for alike in shown {
        lines.push(header(alike, draft.caller));
        if let Some((memory, owner, agent)) = &alike.in_place_of {
            lines.push(format!(
                "  shown in place of #{memory} of {owner}, which {agent} corrected"
            ));
        }
        lines.extend(body(alike));
        lines.extend(correct(alike, draft));
    }
    let more = found.len().saturating_sub(shown.len());
    if more > 0 {
        lines.push(match draft.task {
            Some(task) => format!(
                "  ... and {more} more look alike (see the task with `kioku show {}`)",
                escape_line(task)
            ),
            None => format!("  ... and {more} more look alike"),
        });
    }
    lines.push(format!(
        "if it is another matter, repeat the command with --new {ticket}"
    ));
    lines.join("\n")
}
