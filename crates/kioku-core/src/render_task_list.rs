//! Showing a list of tasks: the header that says what is shown and how to see the rest, and a line for each task.

use crate::render::escape_line;
use crate::render_task::listed_line;
use crate::render_task_order::ready_report;
use crate::task_list::{ListTasks, Listed, Looking, Only};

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
    if list.old_decision && list.state.is_none() {
        return if ideas {
            "alive ideas from a memory that no longer counts"
        } else {
            "alive tasks from a memory that no longer counts"
        };
    }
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

fn only_listed(only: Only) -> &'static str {
    match only {
        Only::Nothing => "alive tasks",
        Only::ForOwner => "alive tasks that wait for the owner",
        Only::NoLiveChildren => "alive tasks whose parts are all closed",
        Only::StaleDecision => "alive tasks from a memory that no longer counts",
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

/// The line that counts the tasks that did not fit and gives the command to see them, which repeats `--parents`;
/// nothing when all fit.
pub(crate) fn more_line(list: &ListTasks<'_>, listed: &Listed) -> String {
    if listed.more == 0 {
        return String::new();
    }
    let parents = if list.parents { "--parents " } else { "" };
    format!(
        "{} more; show more with {parents}--limit <n>\n",
        listed.more
    )
}

/// A list of tasks: a header that says what is shown and how to see the rest, a line for each task, and what
/// did not fit.
#[must_use]
pub fn list_report(list: &ListTasks<'_>, listed: &Listed) -> String {
    let place = listed.drawer.as_ref().map_or_else(
        || "every drawer".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    if list.state == Some("ready") {
        return ready_report(list, listed);
    }
    let mut text = if list.only != Only::Nothing {
        format!("{place}: {}\n", only_listed(list.only))
    } else if list.looking == Looking::Today {
        let old = if list.old_decision {
            " from a memory that no longer counts"
        } else {
            ""
        };
        format!("{place}: tasks touched today{old}\n")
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
    }
    for line in &listed.lines {
        text.push_str(&listed_line(line, listed.drawer.is_none(), list.parents));
        text.push('\n');
    }
    text.push_str(&more_line(list, listed));
    text.push_str(&crate::render_task_areas::areas_line(&listed.areas));
    text
}
