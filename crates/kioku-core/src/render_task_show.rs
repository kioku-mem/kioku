//! Showing a task with what it holds: the memories with their body or, when there are many, as an index of titles,
//! what no longer counts, and the unverified jots. What people wrote comes out with its control characters escaped.

use crate::render::escape_line;
use crate::render_jots::write_jot_lines;
use crate::render_search::{hit_header, write_hit, write_hops};
use crate::render_task::task_card;
use crate::search::Hit;
use crate::task_contents::TaskContents;
use crate::task_show::TaskView;
use std::fmt::Write as _;

/// The most letters of a title in an index; a longer one is cut and ends in three dots.
const TITLE_LETTERS: usize = 70;

/// A title as an index shows it: cut by whole characters before it is escaped, so an escape is never left half
/// written.
fn index_title(title: &str) -> String {
    if title.chars().nth(TITLE_LETTERS).is_none() {
        return escape_line(title);
    }
    let kept: String = title.chars().take(TITLE_LETTERS).collect();
    format!("{}...", escape_line(&kept))
}

fn write_index_line(out: &mut String, hit: &Hit, viewer: &str) {
    writeln!(out, "{}", hit_header(hit, viewer, &index_title(&hit.title))).ok();
    write_hops(out, hit);
}

fn write_not_current(out: &mut String, task: &str, contents: &TaskContents, viewer: &str) {
    if contents.replaced.is_empty() {
        if contents.not_current == 0 {
            return;
        }
        let none = if contents.current.is_empty() {
            "none current; "
        } else {
            ""
        };
        writeln!(
            out,
            "{none}{} not current; see them with: kioku show {task} --all",
            contents.not_current
        )
        .ok();
        return;
    }
    writeln!(out, "not current ({}):", contents.not_current).ok();
    for hit in &contents.replaced {
        write_index_line(out, hit, viewer);
    }
    if contents.more_replaced > 0 {
        writeln!(out, "{} more not current", contents.more_replaced).ok();
    }
}

fn contents_report(task: &str, contents: &TaskContents, viewer: &str) -> String {
    let mut out = String::new();
    for hit in &contents.current {
        if contents.indexed {
            write_index_line(&mut out, hit, viewer);
        } else {
            write_hit(&mut out, hit, viewer);
        }
    }
    if contents.more > 0 {
        writeln!(
            out,
            "{} more; find them by their words with: kioku search --task {task} -- <words>",
            contents.more
        )
        .ok();
    }
    write_not_current(&mut out, task, contents, viewer);
    write_jot_lines(&mut out, &contents.jots, viewer);
    if contents.more_jots > 0 {
        writeln!(
            out,
            "{} more jots; find them by their words with: kioku search --task {task} -- <words>",
            contents.more_jots
        )
        .ok();
    }
    out
}

/// A task as `show` tells it to `viewer`: its card, then its memories, what no longer counts and its jots.
#[must_use]
pub fn show_report(view: &TaskView, viewer: &str) -> String {
    let mut text = task_card(view);
    text.push_str(&contents_report(&view.id, &view.contents, viewer));
    text
}
