//! Showing the cables of a thing: a header with the counts, one header for each kind and way with the lines under it, the line that
//! says how many live lines were left out, and the line that says how many retired cables there are.

use crate::map_cables::{CableLine, Cables};
use crate::render::escape_line;
use std::fmt::Write as _;

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("{count} {one}")
    } else {
        format!("{count} {many}")
    }
}

fn line_text(line: &CableLine) -> String {
    let mut text = format!(
        "    {} ({}) | {} | {} | {}",
        escape_line(&line.other),
        line.other_kind.as_deref().unwrap_or("no kind"),
        line.state,
        line.day,
        escape_line(&line.origin)
    );
    match line.more {
        0 => {}
        1 => text.push_str(" (and 1 more origin)"),
        more => {
            write!(text, " (and {more} more origins)").ok();
        }
    }
    if let Some(retired) = &line.retired {
        write!(
            text,
            " | retired {} by {}",
            retired.day,
            escape_line(&retired.by)
        )
        .ok();
        if let Some(from) = retired.from {
            write!(text, " from #{from}").ok();
        }
    }
    text
}

fn counts(cables: &Cables) -> String {
    let shown = cables
        .lines
        .iter()
        .filter(|line| line.retired.is_none())
        .count();
    if cables.all {
        if cables.lines.is_empty() {
            "cables: none".to_owned()
        } else if cables.retired > 0 {
            format!(
                "cables ({} live, {} retired):",
                cables.live_lines, cables.retired
            )
        } else {
            format!("cables ({}):", cables.live_lines)
        }
    } else if cables.live_lines == 0 {
        "cables: none".to_owned()
    } else if cables.live_lines > shown {
        format!("cables ({}; first {shown} shown):", cables.live_lines)
    } else {
        format!("cables ({}):", cables.live_lines)
    }
}

/// The section of the cables of a thing, with its lines ending in a line break, or nothing when the thing has none that is seen
/// and no retired one. `thing` is the name as it is stored and `order` the order that shows them all, when it can be typed.
#[must_use]
pub fn cables_section(cables: &Cables, thing: &str, order: Option<&str>) -> String {
    let name = escape_line(thing);
    let mut text = format!("{}\n", counts(cables));
    let mut headers: Vec<(bool, &str)> = Vec::new();
    for line in &cables.lines {
        if !headers.contains(&(line.out, line.kind.as_str())) {
            headers.push((line.out, line.kind.as_str()));
        }
    }
    for (out, kind) in headers {
        if out {
            writeln!(text, "  {name} {kind}:").ok();
        } else {
            writeln!(text, "  {kind} {name}:").ok();
        }
        for line in cables
            .lines
            .iter()
            .filter(|line| line.out == out && line.kind == kind)
        {
            writeln!(text, "{}", line_text(line)).ok();
        }
    }
    if cables.all {
        return text;
    }
    let shown = cables.lines.len();
    let left = cables.live_lines.saturating_sub(shown);
    if left > 0 {
        let how = order.map_or_else(
            || "add --all-cables to the order that shows this thing".to_owned(),
            str::to_owned,
        );
        writeln!(
            text,
            "  and {}: {how}",
            plural(left, "more cable", "more cables")
        )
        .ok();
    }
    if cables.retired > 0 {
        let how = order.unwrap_or("--all-cables");
        writeln!(text, "retired cables: {}; {how} shows them", cables.retired).ok();
    }
    text
}
