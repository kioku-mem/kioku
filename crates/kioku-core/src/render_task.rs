//! Showing tasks as lines and short answers. What people wrote is data: it comes out with its control characters
//! escaped.

use crate::render::escape_line;
pub use crate::render_task_show::{show_report, taken_report};
use crate::task_close::Closed;
use crate::task_line::TaskLine;
use crate::task_list::{ListTasks, Listed, Looking};
use crate::task_open::Opened;
use crate::task_show::{TaskHistory, TaskView};
use std::fmt::Write as _;

/// The most letters of a line of a list.
pub const LINE_LETTERS: usize = 300;

/// The one line that says where an opened task fell.
#[must_use]
pub fn opened_line(opened: &Opened) -> String {
    if opened.idea {
        return format!(
            "opened {} | drawer {} | parked | idea",
            opened.id, opened.drawer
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
    line
}

/// Cuts a line to the most letters a line may have; what does not fit is replaced by three dots.
#[must_use]
pub fn cut_line(line: &str) -> String {
    if line.chars().count() <= LINE_LETTERS {
        return line.to_owned();
    }
    let kept: String = line.chars().take(LINE_LETTERS.saturating_sub(3)).collect();
    format!("{kept}...")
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
    let (author, text) = line.note.as_ref()?;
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
    let mut parts = vec![line.id.clone(), line.state.clone()];
    parts.extend(mark.map(str::to_owned));
    parts.push(escape_line(&line.title));
    if with_drawer {
        parts.push(format!("drawer {}", line.drawer));
    }
    parts.extend(standing(line));
    if line.debt {
        parts.push("debt".to_owned());
    }
    parts.extend(newest(line));
    cut_line(&parts.join(" | "))
}

/// What closing says: one line, and under it what happened to the children.
#[must_use]
pub fn closed_report(closed: &Closed) -> String {
    let mut text = format!("closed {} ({})\n", closed.id, closed.result);
    for child in &closed.closed {
        writeln!(text, "child {child}: closed (abandoned)").ok();
    }
    if let Some(place) = &closed.moved_to {
        for child in &closed.moved {
            writeln!(text, "child {child}: moved to {place}").ok();
        }
    }
    text
}

fn offered(list: &ListTasks<'_>, scoped: bool) -> String {
    let mut flags: Vec<&str> = ["open", "active", "parked", "closed"]
        .into_iter()
        .filter(|state| Some(*state) != list.state)
        .collect();
    if list.by.is_none() {
        flags.push("by");
    }
    if list.looking != Looking::Ideas {
        flags.push("ideas");
    }
    flags.push("today");
    let mut text: Vec<String> = flags
        .iter()
        .map(|flag| match *flag {
            "by" => "--by <agent>".to_owned(),
            other => format!("--{other}"),
        })
        .collect();
    if scoped {
        text.push("--all".to_owned());
    }
    text.join(" ")
}

fn what_is_listed(list: &ListTasks<'_>) -> &'static str {
    let ideas = list.looking == Looking::Ideas;
    match (list.state, ideas) {
        (None, false) => "alive tasks",
        (None, true) => "alive ideas",
        (Some("open"), false) => "open tasks",
        (Some("open"), true) => "open ideas",
        (Some("active"), false) => "active tasks",
        (Some("active"), true) => "active ideas",
        (Some("parked"), false) => "parked tasks",
        (Some("parked"), true) => "parked ideas",
        (Some(_), false) => "closed tasks",
        (Some(_), true) => "closed ideas",
    }
}

fn nothing_listed(list: &ListTasks<'_>, listed: &Listed) -> &'static str {
    match (list.looking, listed.drawer.is_some()) {
        (Looking::Today, _) => "none touched today\n",
        (Looking::Ideas, true) => {
            "none; write one with `kioku open --idea \"<text>\"`, or look in every drawer with --all\n"
        }
        (Looking::Ideas, false) => "none; write one with `kioku open --idea \"<text>\"`\n",
        (Looking::Work, true) => "none; look in every drawer with --all\n",
        (Looking::Work, false) => "none\n",
    }
}

/// A list of tasks: a header that says what is shown and how to see the rest, a line for each task, and what
/// did not fit.
#[must_use]
pub fn list_report(list: &ListTasks<'_>, listed: &Listed) -> String {
    let place = listed.drawer.as_ref().map_or_else(
        || "every drawer".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    let mut text = if list.looking == Looking::Today {
        format!("{place}: tasks touched today\n")
    } else {
        let by = list.by.map_or_else(String::new, |agent| {
            format!(", held by {}", escape_line(agent))
        });
        format!(
            "{place}: {}{by} (see also {})\n",
            what_is_listed(list),
            offered(list, listed.drawer.is_some())
        )
    };
    if listed.lines.is_empty() {
        text.push_str(nothing_listed(list, listed));
        return text;
    }
    for line in &listed.lines {
        text.push_str(&task_line(line, None, listed.drawer.is_none()));
        text.push('\n');
    }
    if listed.more > 0 {
        writeln!(text, "{} more; show more with --limit <n>", listed.more).ok();
    }
    text
}

/// A task as `show` tells it.
#[must_use]
pub fn task_card(view: &TaskView) -> String {
    let mut text = format!("{} | {}\n", view.id, escape_line(&view.title));
    writeln!(text, "state: {}", view.state).ok();
    writeln!(text, "drawer: {}", view.drawer).ok();
    writeln!(text, "why: {}", escape_line(&view.why)).ok();
    if let Some((id, title)) = &view.parent {
        writeln!(text, "parent: {id} | {}", escape_line(title)).ok();
    }
    if view.debt {
        text.push_str("debt: yes\n");
    }
    for child in &view.children {
        write!(
            text,
            "child {} | {} | {}",
            child.id,
            child.state,
            escape_line(&child.title)
        )
        .ok();
        text.push_str(if child.debt { " | debt\n" } else { "\n" });
    }
    if view.more_children > 0 {
        writeln!(text, "{} more live children", view.more_children).ok();
    }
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
