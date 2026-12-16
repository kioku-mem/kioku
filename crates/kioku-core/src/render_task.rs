//! Showing tasks as lines and short answers. What people wrote is data: it comes out with its control characters
//! escaped.

use crate::render::{escape_line, plural};
pub use crate::render_task_areas::areas_report;
pub use crate::render_task_edit::{edited_report, handed_report};
pub use crate::render_task_list::list_report;
pub use crate::render_task_move::moved_report;
use crate::render_task_order::order_lines;
pub use crate::render_task_rod::marked_line;
pub use crate::render_task_show::{show_report, taken_report};
use crate::task_close::Closed;
use crate::task_history::TaskHistory;
use crate::task_line::TaskLine;
use crate::task_open::Opened;
use crate::task_show::TaskView;
use crate::task_took::PARKED_BY_A_TAKE;
use std::fmt::Write as _;

/// The most letters of a line of a list.
pub const LINE_LETTERS: usize = 300;

/// What the line of a task that waits for the owner ends with.
const OWNER_MARK: &str = " | for owner";

/// The one line that says where an opened task fell.
#[must_use]
pub fn opened_line(opened: &Opened) -> String {
    if opened.idea {
        return format!(
            "opened {} | drawer {} | parked | idea",
            opened.id, opened.drawer
        );
    }
    if opened.for_owner {
        return owner_line(opened);
    }
    if opened.area {
        return format!(
            "opened {id} | drawer {drawer} | open | area\nmove tasks into it: kioku move <task> --to {id}",
            id = opened.id,
            drawer = opened.drawer
        );
    }
    let mut line = format!("opened {} | drawer {} | open", opened.id, opened.drawer);
    if opened.debt {
        line.push_str(" | debt");
    }
    if let Some(parent) = &opened.parent {
        line.push_str(" | child of ");
        line.push_str(parent);
    }
    if !opened.after.is_empty() {
        line.push_str(" | after ");
        line.push_str(&opened.after.join(", "));
    }
    line
}

/// The answer for a task of the owner: the first line is always the same, and where it hangs and what it goes after
/// come under it.
fn owner_line(opened: &Opened) -> String {
    let mut text = format!(
        "opened {} | drawer {} | parked | for owner\n",
        opened.id, opened.drawer
    );
    if let Some(parent) = &opened.parent {
        writeln!(text, "child of {parent}").ok();
    }
    text.pop();
    text
}

/// Cuts a line to `room` letters; what does not fit is replaced by three dots.
fn fit(line: &str, room: usize) -> String {
    if line.chars().count() <= room {
        return line.to_owned();
    }
    let kept: String = line.chars().take(room.saturating_sub(3)).collect();
    format!("{kept}...")
}

/// Cuts a line to the most letters a line may have; what does not fit is replaced by three dots.
#[must_use]
pub fn cut_line(line: &str) -> String {
    fit(line, LINE_LETTERS)
}

fn standing(line: &TaskLine) -> Option<String> {
    let who = escape_line(line.holder.as_deref()?);
    Some(match (line.state.as_str(), line.result.as_deref()) {
        ("closed", Some(result)) => format!("{result} by {who}"),
        _ => format!("held by {who}"),
    })
}

fn newest(line: &TaskLine) -> Option<String> {
    if line.state == "closed" {
        let reason = line.close_reason.as_deref()?;
        return Some(format!("reason: {}", escape_line(reason)));
    }
    let Some((author, text)) = line.note.as_ref() else {
        return line.by_take.then(|| PARKED_BY_A_TAKE.to_owned());
    };
    let whose = if line.holder.as_deref() == Some(author.as_str()) {
        "note".to_owned()
    } else {
        format!("note by {}", escape_line(author))
    };
    Some(format!("{whose}: {}", escape_line(text)))
}

/// A task as one line: `<id> | <state> | <title> | ...`, with `mark` after the state when there is one, the drawer
/// when `with_drawer`, who holds it, whether it is a debt, and its newest note or, when it is closed, why.
/// A line has at most 300 letters.
#[must_use]
pub fn task_line(line: &TaskLine, mark: Option<&str>, with_drawer: bool) -> String {
    line_text(line, mark, with_drawer, false)
}

/// A task of a list as one line, like `task_line`; with `parents`, a task that has a parent says `child of <id>` right
/// after its state.
#[must_use]
pub fn listed_line(line: &TaskLine, with_drawer: bool, parents: bool) -> String {
    line_text(line, None, with_drawer, parents)
}

fn line_text(line: &TaskLine, mark: Option<&str>, with_drawer: bool, parents: bool) -> String {
    let mut parts = vec![line.id.clone(), line.state.clone()];
    parts.extend(mark.map(str::to_owned));
    if parents {
        parts.extend(line.parent.as_ref().map(|id| format!("child of {id}")));
    }
    parts.push(escape_line(&line.title));
    parts.extend(
        line.name
            .as_deref()
            .map(|name| format!("name {}", escape_line(name))),
    );
    if with_drawer {
        parts.push(format!("drawer {}", line.drawer));
    }
    parts.extend(standing(line));
    if line.debt {
        parts.push("debt".to_owned());
    }
    parts.extend(newest(line));
    let joined = parts.join(" | ");
    if line.for_owner {
        let room = LINE_LETTERS.saturating_sub(OWNER_MARK.chars().count());
        return format!("{}{OWNER_MARK}", fit(&joined, room));
    }
    cut_line(&joined)
}

/// What closing says: one line, and under it what happened to the children.
#[must_use]
pub fn closed_report(closed: &Closed) -> String {
    let mut text = format!("closed {} ({})\n", closed.id, closed.result);
    text.push_str(&crate::render_task_edit::proof_line(closed.phrase));
    for child in &closed.closed {
        writeln!(text, "child {child}: closed (abandoned)").ok();
    }
    if let Some(place) = &closed.moved_to {
        for child in &closed.moved {
            writeln!(text, "child {child}: moved to {place}").ok();
        }
    }
    if !closed.also.is_empty() {
        writeln!(text, "also closed: {}", closed.also.join(", ")).ok();
    }
    for line in &closed.seen {
        writeln!(text, "see {line}").ok();
    }
    text
}

/// A task as `show` tells it.
#[must_use]
pub fn task_card(view: &TaskView) -> String {
    let mut text = if view.area {
        format!("{} | area | {}\n", view.id, escape_line(&view.title))
    } else {
        format!("{} | {}\n", view.id, escape_line(&view.title))
    };
    writeln!(text, "state: {}", view.state).ok();
    writeln!(text, "drawer: {}", view.drawer).ok();
    if let (true, Some(holder)) = (view.for_owner, &view.holder) {
        writeln!(text, "for owner: {}", escape_line(holder)).ok();
    }
    text.push_str(&crate::render_dispute::dispute_lines(&view.disputes));
    writeln!(text, "why: {}", escape_line(&view.why)).ok();
    if let Some(name) = &view.name {
        writeln!(text, "name: {}", escape_line(name)).ok();
    }
    if let Some(description) = &view.description {
        writeln!(text, "description: {}", escape_line(description)).ok();
    }
    text.push_str(&crate::render_task_rod::rod_lines(view));
    if let Some((id, title)) = &view.parent {
        writeln!(text, "parent: {id} | {}", escape_line(title)).ok();
    }
    if view.debt {
        text.push_str("debt: yes\n");
    }
    order_lines(&mut text, &view.order);
    for child in &view.children {
        text.push_str(&crate::render_task_rod::child_line(child));
    }
    if view.more_children > 0 {
        writeln!(
            text,
            "{}",
            plural(view.more_children, "more live child", "more live children")
        )
        .ok();
    }
    text.push_str(&crate::render_task_rod::closed_step_lines(view));
    if let Some(holder) = &view.holder {
        let label = if view.state == "closed" {
            "closed by"
        } else {
            "held by"
        };
        writeln!(text, "{label}: {}", escape_line(holder)).ok();
    }
    writeln!(
        text,
        "opened by {} at {}",
        escape_line(&view.created_by),
        view.created_at
    )
    .ok();
    if let Some(result) = &view.result {
        writeln!(text, "result: {result}").ok();
    }
    if let Some(reason) = &view.close_reason {
        writeln!(text, "reason: {}", escape_line(reason)).ok();
    }
    if let Some(proof) = &view.proof {
        writeln!(text, "proof: {}", escape_line(proof)).ok();
    }
    if let Some((agent, at, reason)) = &view.reopened {
        writeln!(
            text,
            "reopened by {} at {at}: {}",
            escape_line(agent),
            escape_line(reason)
        )
        .ok();
    }
    if view.notes_total > i64::try_from(view.notes.len()).unwrap_or(i64::MAX) {
        writeln!(
            text,
            "notes: {} in all, the newest {} follow",
            view.notes_total,
            view.notes.len()
        )
        .ok();
    }
    for note in &view.notes {
        writeln!(
            text,
            "note by {} at {}: {}",
            escape_line(&note.author),
            note.at,
            escape_line(&note.text)
        )
        .ok();
    }
    text
}

/// Everything that happened to a task, a line for each thing.
#[must_use]
pub fn task_history_report(history: &TaskHistory) -> String {
    let mut text = format!("{} | {}\n", history.id, escape_line(&history.title));
    for event in &history.events {
        write!(
            text,
            "{} | {} | {}",
            event.at,
            escape_line(&event.agent),
            event.action
        )
        .ok();
        if !event.detail.is_empty() {
            text.push_str(" | ");
            text.push_str(&escape_line(&event.detail));
        }
        text.push('\n');
    }
    text
}
