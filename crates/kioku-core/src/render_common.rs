//! Showing the common areas: the line of a mark, the list of marks and what is common to a drawer.

use crate::common_area::{CommonMark, CommonPlace, MarkedArea};
use crate::common_read::CommonSeen;
use crate::render::escape_line;
use std::fmt::Write as _;

fn drawers(ids: &[String]) -> String {
    if ids.is_empty() {
        "none".to_owned()
    } else {
        ids.join(", ")
    }
}

fn place(place: &CommonPlace) -> String {
    match place {
        CommonPlace::Folder(path) => format!("folder {}", escape_line(path)),
        CommonPlace::Drawer(id) => format!("drawer {id}"),
    }
}

/// The answer to a mark that was put (`removed` false) or taken away (`removed` true).
#[must_use]
pub fn mark_line(mark: &CommonMark, removed: bool) -> String {
    format!(
        "{} {} | {} | enters: {}\n",
        if removed { "uncommon" } else { "common" },
        mark.area,
        place(&mark.place),
        drawers(&mark.enters)
    )
}

/// The list of the areas that have a mark, with their marks and the drawers they are common to now.
#[must_use]
pub fn marks_report(areas: &[MarkedArea]) -> String {
    if areas.is_empty() {
        return "common areas: none\nmark one with `kioku admin common <area> --folder <path>` or `kioku admin common <area> --drawer <drawer>`\n".to_owned();
    }
    let mut text = format!("common areas: {}\n", areas.len());
    for area in areas {
        let marks: Vec<String> = area
            .folders
            .iter()
            .map(|folder| format!("folder {}", escape_line(folder)))
            .chain(area.drawers.iter().map(|id| format!("drawer {id}")))
            .collect();
        writeln!(
            text,
            "{} | {} | drawer {} | {} | enters: {}",
            area.id,
            escape_line(&area.name),
            area.drawer,
            marks.join(", "),
            drawers(&area.enters)
        )
        .ok();
    }
    text
}

/// What is common to a drawer: how many areas, and a line for each with its short name, its drawer and its memories.
#[must_use]
pub fn common_report(seen: &CommonSeen) -> String {
    let count = if seen.areas.is_empty() {
        "none".to_owned()
    } else {
        seen.areas.len().to_string()
    };
    let mut text = format!("drawer {}: common areas: {count}\n", seen.drawer);
    for area in &seen.areas {
        writeln!(
            text,
            "{} | {} | drawer {} | memories {}",
            area.id,
            escape_line(&area.name),
            area.drawer,
            area.memories
        )
        .ok();
    }
    text
}
