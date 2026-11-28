//! Showing the areas: the short line that a list of tasks ends with, and the list of areas itself.

use crate::render::escape_line;
use crate::task_area_list::{AreaCard, AreasListed};
use std::fmt::Write as _;

/// The line that a list of tasks ends with: how many alive areas the drawer has, each with its short name, its id and
/// its memories; nothing when it has none.
#[must_use]
pub fn areas_line(areas: &[AreaCard]) -> String {
    if areas.is_empty() {
        return String::new();
    }
    let each: Vec<String> = areas
        .iter()
        .map(|area| {
            format!(
                "{} {} ({})",
                escape_line(&area.name),
                area.id,
                area.memories
            )
        })
        .collect();
    format!("areas ({}): {}\n", areas.len(), each.join(", "))
}

fn header(listed: &AreasListed) -> String {
    let place = listed.drawer.as_ref().map_or_else(
        || "every drawer".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    let (what, mut more) = if listed.closed {
        ("closed areas", Vec::new())
    } else {
        ("alive areas", vec!["--closed"])
    };
    if listed.drawer.is_some() {
        more.push("--all");
    }
    if more.is_empty() {
        format!("{place}: {what}\n")
    } else {
        format!("{place}: {what} (see also {})\n", more.join(" "))
    }
}

/// A list of areas: a header that says what is shown, and a line for each area with its state, its title, its short
/// name, its memories and what lives under it.
#[must_use]
pub fn areas_report(listed: &AreasListed) -> String {
    let mut text = header(listed);
    if listed.areas.is_empty() {
        text.push_str(
            "none; open one with `kioku open --area \"<title>\" --name <name> --why <why>`\n",
        );
        return text;
    }
    for area in &listed.areas {
        write!(
            text,
            "{} | {} | {} | name {} | memories {} | {} active | {} ready | {} waiting",
            area.id,
            area.state,
            escape_line(&area.title),
            escape_line(&area.name),
            area.memories,
            area.active,
            area.ready,
            area.waiting
        )
        .ok();
        if listed.drawer.is_none() {
            write!(text, " | drawer {}", area.drawer).ok();
        }
        text.push('\n');
    }
    text
}
