//! Showing the block of what is common in the answer to a search: a head that names the areas, the memories marked as
//! common and without the task they hang from, and how many more there are.

use crate::render::escape_line;
use crate::render_search::write_hit;
use crate::search_common::CommonFound;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The head of the block: each area that gave a memory, by name, with its id and its drawer.
fn head(found: &CommonFound) -> String {
    let mut areas: BTreeMap<(String, &str), (&str, &str)> = BTreeMap::new();
    for entry in &found.hits {
        areas.insert(
            (entry.name.to_lowercase(), entry.area.as_str()),
            (entry.name.as_str(), entry.hit.drawer.as_str()),
        );
    }
    let told: Vec<String> = areas
        .iter()
        .map(|((_, area), (name, drawer))| {
            format!("{} ({area}, drawer {drawer})", escape_line(name))
        })
        .collect();
    let many = if told.len() > 1 { "s" } else { "" };
    format!("from the common area{many} {}:\n", told.join(", "))
}

/// Writes the block. Nothing is written when no memory of a common area matched.
pub(crate) fn write_block(out: &mut String, found: &CommonFound, viewer: &str) {
    let Some(first) = found.hits.first() else {
        return;
    };
    out.push_str(&head(found));
    for entry in &found.hits {
        let mut hit = entry.hit.clone();
        hit.title = format!("common | {}", hit.title);
        write_hit(out, &hit, viewer);
    }
    if found.more > 0 && found.areas > 1 {
        writeln!(
            out,
            "{} more in the common areas | kioku common --drawer {}",
            found.more, found.drawer
        )
        .ok();
    } else if found.more > 0 {
        writeln!(
            out,
            "{} more in the common area | kioku show {}",
            found.more, first.area
        )
        .ok();
    }
}
