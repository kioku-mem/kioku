//! Showing the quiet tasks: a line for each, the question once at the end, and the way to see what did not fit.

use crate::idle::{IdleTask, IdleTasks, Idled};
use crate::render::{cut_escaped, escape_line, plural};
use crate::render_brief::place_options;
use std::fmt::Write as _;

/// The most letters of a title in a line.
const TITLE_LETTERS: usize = 200;

fn title_of(title: &str) -> String {
    cut_escaped(title, TITLE_LETTERS)
}

fn line_of(task: &IdleTask, every_drawer: bool) -> String {
    let mut parts = vec![task.id.clone(), task.state.clone(), title_of(&task.title)];
    parts.extend(
        task.name
            .as_deref()
            .map(|name| format!("name {}", escape_line(name))),
    );
    parts.push(format!("quiet {}", plural(task.quiet_days, "day", "days")));
    if every_drawer {
        parts.push(format!("drawer {}", task.drawer));
    }
    if let Some(holder) = &task.holder {
        parts.push(format!("held by {}", escape_line(holder)));
    }
    if let Some(ago) = task.asked_days {
        parts.push(format!(
            "asked {} ago, no answer",
            plural(ago, "day", "days")
        ));
    }
    parts.join(" | ")
}

/// The quiet tasks as they are told: a header, a line for each task, the question once when there is any task and,
/// when some did not fit the limit, the command that shows them.
#[must_use]
pub fn idle_report(request: &IdleTasks<'_>, idled: &Idled) -> String {
    let place = idled.drawer.as_ref().map_or_else(
        || "every drawer".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    let mut text = format!(
        "idle tasks: {} in {place}, quiet for more than {} days\n",
        idled.total, request.days
    );
    if idled.tasks.is_empty() {
        return text;
    }
    for task in &idled.tasks {
        text.push_str(&line_of(task, idled.drawer.is_none()));
        text.push('\n');
    }
    text.push_str(
        "Did this die? Close it: kioku close <id> --abandoned --reason <why>; or leave a note: kioku note <id> <text>\n",
    );
    let more = idled.total.saturating_sub(idled.tasks.len());
    if more > 0 {
        let mark = if request.mark { "" } else { " --no-mark" };
        writeln!(
            text,
            "and {more} more: kioku idle{} --days {}{mark} --limit {}",
            place_options(request.scope),
            request.days,
            idled.total.min(crate::search::MAX_LIMIT)
        )
        .ok();
    }
    text
}
