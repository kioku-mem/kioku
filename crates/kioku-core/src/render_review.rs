//! Showing a review: a first line, the sections that have something with their cases, and what was not looked for.

use crate::language::Language;
use crate::render_duplicates::place_options_of;
use crate::review::{Reviewed, Section};
use crate::search::{MAX_LIMIT, Scope};
use std::fmt::Write as _;

const NO_TYPOS_NOTE: &str =
    "typos were not looked for: the house has no language (kioku admin language)";

/// What a review checks, as the end of the sentence that says nothing smells wrong.
fn checked(language: Language) -> &'static str {
    if language == Language::None {
        "no duplicates, no ids or numbers that do not exist, no pinned memory without its paper"
    } else {
        "no duplicates, no typos, no ids or numbers that do not exist, no pinned memory without its paper"
    }
}

fn place_words(found: &Reviewed) -> String {
    found.drawer.as_ref().map_or_else(
        || "every drawer except personal and system".to_owned(),
        |drawer| format!("drawer {drawer}"),
    )
}

fn section_text(section: &Section, scope: Scope<'_>, limit: usize) -> String {
    let mut text = format!("{} ({}):\n", section.name, section.cases.len());
    for case in section.cases.iter().take(limit) {
        writeln!(text, "  {case}").ok();
    }
    let more = section.cases.len().saturating_sub(limit);
    if more > 0 {
        writeln!(
            text,
            "  and {more} more: kioku review{} --limit {}",
            place_options_of(scope),
            section.cases.len().min(MAX_LIMIT)
        )
        .ok();
    }
    if let Some(hint) = section.hint {
        writeln!(text, "  -> {hint}").ok();
    }
    text
}

/// A review as it is told: when something does not fit, a first line and each section with up to `limit` cases; when
/// nothing does, one sentence. A house with no language says last that typos were not looked for.
#[must_use]
pub fn review_report(scope: Scope<'_>, found: &Reviewed, limit: usize) -> String {
    let mut text = if found.sections.is_empty() {
        format!(
            "nothing smells wrong in {}: {}\n",
            place_words(found),
            checked(found.language)
        )
    } else {
        let mut head = format!(
            "review of {} (reads only, changes nothing):\n",
            place_words(found)
        );
        for section in &found.sections {
            head.push_str(&section_text(section, scope, limit));
        }
        head
    };
    if found.language == Language::None {
        text.push_str(NO_TYPOS_NOTE);
        text.push('\n');
    }
    text
}
