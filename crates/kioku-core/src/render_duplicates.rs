//! Showing the pairs of alike memories or tasks: a first line with the count, a line for each pair, the way to see
//! the rest and the way to put the pairs right.

use crate::duplicates::{AlikePair, Duplicates, DuplicatesLook};
use crate::render::{escape_line, shell_word};
use crate::search::{MAX_LIMIT, Scope};
use std::fmt::Write as _;

/// The most letters of a title in a line.
const TITLE_LETTERS: usize = 60;

const MEMORIES_PATH: &str = "if they say the same, merge them: kioku supersede <one> --merge <other> --reason <why> -- <title> <text>; if one is of another agent, adopt it first (kioku adopt <n>) and merge your copy";
const TASKS_PATH: &str = "if they are the same task, keep one and close the other: kioku close <one> --abandoned --reason <why>";
const OWNER_PATH: &str = "a task for the owner is closed only with the owner's word: kioku close <task for the owner> --abandoned --reason <why> --ok <phrase>";

/// A title as data: cut to 60 letters with `...` when it is longer, and with the line breaks and the control
/// characters written out.
pub(crate) fn short_title(title: &str) -> String {
    if title.chars().nth(TITLE_LETTERS).is_none() {
        return escape_line(title);
    }
    let kept: String = title.chars().take(TITLE_LETTERS).collect();
    format!("{}...", escape_line(&kept))
}

/// The ids of the tasks of a pair that wait for the owner, the one opened first first.
fn owner_ids(pair: &AlikePair) -> Vec<&str> {
    [&pair.first, &pair.second]
        .into_iter()
        .filter(|party| party.for_owner)
        .map(|party| party.label.as_str())
        .collect()
}

/// The line of one pair. When a task of the pair waits for the owner, it says which. With every drawer, it ends with
/// the drawer.
fn pair_line(pair: &AlikePair, every_drawer: bool) -> String {
    let mut line = format!(
        "{} ~ {} | {} % | {} | {}",
        pair.first.label,
        pair.second.label,
        pair.percent,
        short_title(&pair.first.title),
        short_title(&pair.second.title)
    );
    let owners = owner_ids(pair);
    if !owners.is_empty() {
        line.push_str(" | for owner: ");
        line.push_str(&owners.join(", "));
    }
    if every_drawer {
        line.push_str(" | drawer ");
        line.push_str(&pair.drawer);
    }
    line
}

/// The options that say where a look was made, as they are typed to look there again.
pub(crate) fn place_options_of(scope: Scope<'_>) -> String {
    match scope {
        Scope::All => " --all".to_owned(),
        Scope::Drawer(token) => format!(" --drawer {}", shell_word(token)),
        Scope::Here(_) => String::new(),
    }
}

fn first_line(look: &DuplicatesLook<'_>, found: &Duplicates) -> String {
    let what = if look.tasks { "tasks" } else { "memories" };
    let count = if found.pairs.is_empty() {
        "none".to_owned()
    } else {
        found.pairs.len().to_string()
    };
    let place = found.drawer.as_ref().map_or_else(
        || "every drawer".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    format!("pairs of alike {what}: {count} in {place}, by words\n")
}

/// The pairs as they are told: the count, up to `limit` lines, what did not fit and the way to put them right.
#[must_use]
pub fn duplicates_report(look: &DuplicatesLook<'_>, found: &Duplicates, limit: usize) -> String {
    let mut text = first_line(look, found);
    if found.pairs.is_empty() {
        return text;
    }
    let every = found.drawer.is_none();
    for pair in found.pairs.iter().take(limit) {
        text.push_str(&pair_line(pair, every));
        text.push('\n');
    }
    let more = found.pairs.len().saturating_sub(limit);
    if more > 0 {
        let tasks = if look.tasks { " --tasks" } else { "" };
        writeln!(
            text,
            "and {more} more: kioku duplicates{tasks}{} --limit {}",
            place_options_of(look.scope),
            found.pairs.len().min(MAX_LIMIT)
        )
        .ok();
    }
    text.push_str(if look.tasks {
        TASKS_PATH
    } else {
        MEMORIES_PATH
    });
    text.push('\n');
    if found
        .pairs
        .iter()
        .take(limit)
        .any(|pair| !owner_ids(pair).is_empty())
    {
        text.push_str(OWNER_PATH);
        text.push('\n');
    }
    text
}
