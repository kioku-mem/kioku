//! The answers of `kioku admin thing merge` and `kioku admin thing move`.

use crate::map_merge::{Joined, Merged};
use crate::map_move::ThingMoved;
use crate::render::escape_line;
use std::fmt::Write as _;

fn kind_said(kind: Option<&str>) -> &str {
    kind.unwrap_or("no kind")
}

fn side(thing: &Joined) -> String {
    format!(
        "{} | {} | drawer {}",
        escape_line(&thing.name),
        kind_said(thing.kind.as_deref()),
        thing.drawer
    )
}

/// What a merge says: one line, and one line each for the cables that were retired and the mentions that stayed behind, which are said
/// only when there are some.
#[must_use]
pub fn merged_report(merged: &Merged) -> String {
    let retired = merged.to_itself.saturating_add(merged.repeated);
    let mut text = format!(
        "merged {} | into {} | cables {} | retired {retired} | mentions {} | aliases {}\n",
        side(&merged.gone),
        side(&merged.stays),
        merged.cables,
        merged.mentions,
        merged.aliases
    );
    if retired > 0 {
        writeln!(
            text,
            "  retired | to itself {} | repeated {}",
            merged.to_itself, merged.repeated
        )
        .ok();
    }
    if merged.left > 0 {
        writeln!(text, "  mentions left in the merged thing: {}", merged.left).ok();
    }
    text
}

/// What a move says, in one line.
#[must_use]
pub fn moved_report(moved: &ThingMoved) -> String {
    format!(
        "moved {} | {} | from {} to {} | aliases {} | cables {} | mentions {}\n",
        escape_line(&moved.thing.name),
        kind_said(moved.thing.kind.as_deref()),
        moved.thing.drawer,
        moved.to,
        moved.aliases,
        moved.cables,
        moved.mentions
    )
}
