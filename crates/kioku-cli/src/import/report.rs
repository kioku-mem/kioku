//! Plain-English rendering for `kioku import` dry runs, unmapped-project refusals, and completed imports.

use crate::import::format::ParsedImport;
use kioku_core::render::escape_line;
use kioku_core::{DrawerCount, ImportPlan, ImportResult, UnmappedProject};
use std::collections::BTreeMap;

fn push_skips(lines: &mut Vec<String>, parsed: &ParsedImport) {
    if parsed.skipped_superseded > 0 {
        lines.push(format!(
            "Skipped (superseded): {}",
            parsed.skipped_superseded
        ));
    }
    if parsed.skipped_deleted > 0 {
        lines.push(format!("Skipped (deleted): {}", parsed.skipped_deleted));
    }
    if parsed.skipped_summaries > 0 {
        lines.push(format!("Skipped (summaries): {}", parsed.skipped_summaries));
    }
    if parsed.skipped_other > 0 {
        lines.push(format!("Skipped (other): {}", parsed.skipped_other));
    }
}

fn push_drawers(lines: &mut Vec<String>, heading: &str, drawers: &[DrawerCount]) {
    if drawers.is_empty() {
        return;
    }
    lines.push(format!("{heading}:"));
    for entry in drawers {
        lines.push(format!("  {}: {}", entry.drawer, entry.count));
    }
}

fn count_label(entry: &UnmappedProject) -> String {
    let noun = if entry.count == 1 {
        "memory"
    } else {
        "memories"
    };
    format!("{} ({} {noun})", escape_line(&entry.project), entry.count)
}

fn push_unmapped(lines: &mut Vec<String>, unmapped: &[UnmappedProject], home_drawer: &str) {
    if unmapped.is_empty() {
        return;
    }
    lines.push("Projects without a Kioku drawer:".to_owned());
    let mut by_id: BTreeMap<&str, Vec<&UnmappedProject>> = BTreeMap::new();
    let mut without_id: Vec<&UnmappedProject> = Vec::new();
    for entry in unmapped {
        match entry.suggested_id.as_deref() {
            Some(id) => by_id.entry(id).or_default().push(entry),
            None => without_id.push(entry),
        }
    }
    for (id, group) in by_id {
        let labels: Vec<String> = group.into_iter().map(count_label).collect();
        lines.push(format!(
            "  {} -> kioku admin drawer add {id} --path {id}",
            labels.join(", ")
        ));
    }
    for entry in without_id {
        lines.push(format!(
            "  {} -> pass --drawer <id> or --to-home",
            count_label(entry)
        ));
    }
    lines.push(
        "Create those drawers and run this dry run again so each project lands in its own drawer,"
            .to_owned(),
    );
    lines.push(format!(
        "or pass --to-home (or --drawer {home_drawer}) to put unmapped projects in the {home_drawer} drawer."
    ));
}

fn finish(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// Renders the dry-run summary (nothing written).
pub(crate) fn render_dry_run(file: &str, parsed: &ParsedImport, plan: &ImportPlan) -> String {
    let mut lines = vec![
        "Dry run (nothing written to the house).".to_owned(),
        format!("Source: {} ({})", parsed.format, escape_line(file)),
        format!("Records read: {}", parsed.total_records),
        format!("Ready to import: {}", plan.to_import),
        format!("Already in Kioku (skipped): {}", plan.already_present),
    ];
    push_skips(&mut lines, parsed);
    if plan.dated_today > 0 {
        lines.push(format!(
            "Note: {} memories have no original date and will be dated today.",
            plan.dated_today
        ));
    }
    for warning in &parsed.warnings {
        lines.push(format!("Warning: {}", escape_line(warning)));
    }
    push_drawers(&mut lines, "Target drawers", &plan.by_drawer);
    push_unmapped(&mut lines, &plan.unmapped_projects, &plan.home_drawer);
    if plan.unmapped_projects.is_empty() && plan.to_import > 0 {
        lines.push("Run again with --yes to import.".to_owned());
    }
    finish(&lines)
}

/// Renders the refusal shown when `--yes` is run with unmapped projects and neither `--to-home` nor `--drawer`.
pub(crate) fn render_unmapped_refusal(unmapped: &[UnmappedProject], home_drawer: &str) -> String {
    let mut lines = vec![
        "cannot import: some projects do not match any Kioku drawer (nothing was written)."
            .to_owned(),
    ];
    push_unmapped(&mut lines, unmapped, home_drawer);
    lines.join("\n")
}

/// Renders the summary after `--yes` committed the transaction.
pub(crate) fn render_applied(file: &str, parsed: &ParsedImport, result: &ImportResult) -> String {
    let mut lines = vec![
        format!(
            "Imported {} memories from {} ({}).",
            result.imported,
            parsed.format,
            escape_line(file)
        ),
        format!("Already in Kioku (skipped): {}", result.skipped_existing),
    ];
    push_skips(&mut lines, parsed);
    if result.dated_today > 0 {
        lines.push(format!(
            "Note: {} memories had no original date and were dated today.",
            result.dated_today
        ));
    }
    for warning in &parsed.warnings {
        lines.push(format!("Warning: {}", escape_line(warning)));
    }
    push_drawers(&mut lines, "Drawers", &result.by_drawer);
    if let (Some(first), Some(last)) = (result.first_id, result.last_id) {
        if first == last {
            lines.push(format!("Memory ID: #{first}"));
        } else {
            lines.push(format!("Memory IDs: #{first}..#{last}"));
        }
    }
    finish(&lines)
}
