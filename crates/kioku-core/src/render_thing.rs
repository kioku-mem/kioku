//! Showing a thing: its first line, its aliases and the memories that talk about it.

use crate::map_view::{MEMORIES_SHOWN, ThingView};
use crate::render::{escape_line, kind_said};
use crate::render_cables::cables_section;
use std::fmt::Write as _;

/// The answer of `kioku thing`: the first line with the name, the kind, the drawer and whether it is fixed; a line with the aliases,
/// when there are; the cables; and either `memories: none` or a header with the count and one line for each memory shown, the newest first.
/// What a person wrote comes escaped.
#[must_use]
pub fn thing_report(view: &ThingView) -> String {
    let mut text = format!(
        "thing {} | {} | drawer {}",
        escape_line(&view.name),
        kind_said(view.kind.as_deref()),
        view.drawer
    );
    if view.fixed {
        text.push_str(" | fixed");
    }
    text.push('\n');
    if !view.aliases.is_empty() {
        let aliases: Vec<String> = view
            .aliases
            .iter()
            .map(|alias| escape_line(alias))
            .collect();
        writeln!(text, "aliases: {}", aliases.join(", ")).ok();
    }
    text.push_str(&cables_section(
        &view.cables,
        &view.name,
        view.cables_order.as_deref(),
    ));
    if view.memories.is_empty() {
        text.push_str("memories: none\n");
        return text;
    }
    if view.memories_seen > view.memories.len() {
        writeln!(
            text,
            "memories ({}; newest {MEMORIES_SHOWN}):",
            view.memories_seen
        )
        .ok();
    } else {
        writeln!(text, "memories ({}):", view.memories_seen).ok();
    }
    for memory in &view.memories {
        let mark = match memory.state.as_str() {
            "current" => String::new(),
            other => format!(" | {other}"),
        };
        writeln!(
            text,
            "  #{} | {} | drawer {} | {}{mark}",
            memory.id,
            memory.day,
            memory.drawer,
            escape_line(&memory.title)
        )
        .ok();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_view::MemoryLine;

    fn memory(id: i64, state: &str) -> MemoryLine {
        MemoryLine {
            id,
            day: "2026-01-02".to_owned(),
            drawer: "app".to_owned(),
            title: "A title".to_owned(),
            state: state.to_owned(),
        }
    }

    // a memory that is archived or replaced is marked, and one that counts is not; the program cannot write an archived memory by
    // hand, so the mark is checked here.
    #[test]
    fn a_memory_that_no_longer_counts_is_marked() {
        let view = ThingView {
            name: "Kiln".to_owned(),
            kind: None,
            drawer: "app".to_owned(),
            fixed: false,
            aliases: Vec::new(),
            cables: crate::map_cables::Cables::default(),
            cables_order: None,
            memories_seen: 3,
            memories: vec![
                memory(3, "current"),
                memory(2, "superseded"),
                memory(1, "archived"),
            ],
        };
        let lines: Vec<String> = thing_report(&view).lines().map(str::to_owned).collect();
        assert_eq!(
            lines.first().map(String::as_str),
            Some("thing Kiln | no kind | drawer app")
        );
        assert!(lines.contains(&"  #3 | 2026-01-02 | drawer app | A title".to_owned()));
        assert!(
            lines.contains(&"  #2 | 2026-01-02 | drawer app | A title | superseded".to_owned())
        );
        assert!(lines.contains(&"  #1 | 2026-01-02 | drawer app | A title | archived".to_owned()));
    }
}
