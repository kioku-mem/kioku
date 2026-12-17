//! Showing the drawers with their work. What people wrote is data: it comes out with its control characters
//! escaped.

use crate::drawer_describe::Description;
use crate::drawer_work::DrawerWork;
use crate::render::{escape_line, quote_body};
use crate::render_task::task_line;
use std::fmt::Write as _;

/// The list of drawers: how many there are, and for each one its header and its tasks, indented.
#[must_use]
pub fn drawers_report(work: &[DrawerWork]) -> String {
    let mut text = format!("drawers: {} | alive work of the first level\n", work.len());
    for item in work {
        let drawer = &item.drawer;
        write!(
            text,
            "drawer {} | {} | {}",
            drawer.id,
            escape_line(drawer.path.as_deref().unwrap_or("-")),
            escape_line(&drawer.name)
        )
        .ok();
        if !drawer.aliases.is_empty() {
            write!(text, " | aliases {}", drawer.aliases.join(", ")).ok();
        }
        text.push('\n');
        for line in &item.tasks {
            writeln!(text, "  {}", task_line(line, None, false)).ok();
        }
        if item.more > 0 {
            writeln!(
                text,
                "  and {} more | kioku list --drawer {}",
                item.more, drawer.id
            )
            .ok();
        }
    }
    text
}

/// What a drawer says about itself: who wrote it and when, and each line quoted; or that it has nothing and how
/// to write it.
#[must_use]
pub fn description_report(description: &Description) -> String {
    let (Some(text), Some(by)) = (&description.text, &description.by) else {
        return format!(
            "drawer {} | not described\nto write one: kioku describe --drawer {} \"<what this drawer is>\"\n",
            description.drawer, description.drawer
        );
    };
    let day: String = description
        .at
        .as_deref()
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect();
    format!(
        "drawer {} | described by {} | {day}\n{}",
        description.drawer,
        escape_line(by),
        quote_body(text)
    )
}
