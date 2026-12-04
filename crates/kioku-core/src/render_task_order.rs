//! Telling the order between tasks: what a task waits for, the tasks it goes after, and the list of what is ready.
//! What people wrote comes out with its control characters escaped.

use crate::render::escape_line;
use crate::render_task::{cut_line, listed_line};
use crate::render_task_list::more_line;
use crate::task_list::{ListTasks, Listed};
use crate::task_order::{OrderView, Waits};
use std::fmt::Write as _;

/// The names of what a task waits for: up to three ids, and how many more there are.
fn named(waits: &Waits) -> String {
    let mut text = waits.ids.join(", ");
    if waits.more > 0 {
        write!(text, " and {} more", waits.more).ok();
    }
    text
}

/// What the line of a child adds when it waits for something: ` | waits for <ids>`, or nothing.
#[must_use]
pub fn waits_suffix(waits: &Waits) -> String {
    if waits.ids.is_empty() {
        return String::new();
    }
    format!(" | waits for {}", named(waits))
}

/// The lines of a card that tell the order: a line for each task it goes after and what it waits for.
pub(crate) fn order_lines(text: &mut String, order: &OrderView) {
    for earlier in &order.after {
        writeln!(
            text,
            "after {} | {} | {}",
            earlier.id,
            earlier.state,
            escape_line(&earlier.title)
        )
        .ok();
    }
    if order.more_after > 0 {
        writeln!(text, "{} more after", order.more_after).ok();
    }
    if !order.waits.ids.is_empty() {
        writeln!(text, "waits for: {}", named(&order.waits)).ok();
    }
}

/// The lines an edit adds for the orders it put and the ones it took away.
pub(crate) fn edit_lines(text: &mut String, added: &[String], dropped: &[String]) {
    for id in added {
        writeln!(text, "after added: {id}").ok();
    }
    for id in dropped {
        writeln!(text, "after dropped: {id}").ok();
    }
}

/// The list of what is ready to do now: where it looked, a line for each task and what did not fit.
#[must_use]
pub fn ready_report(list: &ListTasks<'_>, listed: &Listed) -> String {
    let (place, more) = listed.drawer.as_ref().map_or_else(
        || ("every drawer".to_owned(), "--drawer <id>"),
        |drawer| (format!("drawer {drawer}"), "--all"),
    );
    let old = if list.old_decision {
        " from a memory that no longer counts"
    } else {
        ""
    };
    let mut text = format!("{place}: ready tasks{old} (see also {more})\n");
    if listed.lines.is_empty() {
        text.push_str("none ready to do now\n");
        return text;
    }
    for line in &listed.lines {
        text.push_str(&cut_line(&listed_line(
            line,
            listed.drawer.is_none(),
            list.parents,
        )));
        text.push('\n');
    }
    text.push_str(&more_line(list, listed));
    text
}
