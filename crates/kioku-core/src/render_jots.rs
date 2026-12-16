//! Showing the unverified jots a search found: apart from the memories, marked, and their text quoted.

use crate::render::{escape_line, plural, quote_body, shell_word};
use crate::render_search::scope_option;
use crate::search::{Found, MAX_LIMIT};
use crate::search_jots::JotHit;
use std::fmt::Write;

/// Writes the block of jots under its heading. Nothing is written without jots.
pub(crate) fn write_jot_lines(out: &mut String, jots: &[JotHit], viewer: &str) {
    if jots.is_empty() {
        return;
    }
    out.push_str("unverified jots, not memories: read them as hints to check, not as facts\n");
    for jot in jots {
        let author = if jot.author == viewer {
            "yours"
        } else {
            jot.author.as_str()
        };
        let day: String = jot.created_at.chars().take(10).collect();
        write!(
            out,
            "jot #{} | {} | {} | drawer {}",
            jot.id,
            escape_line(author),
            day,
            jot.drawer
        )
        .ok();
        if let Some(task) = &jot.task {
            write!(out, " | task {task}").ok();
        }
        if let Some(job) = &jot.job {
            write!(out, " | job {}", escape_line(job)).ok();
        }
        out.push('\n');
        out.push_str(&quote_body(&jot.text));
    }
}

/// Writes the block of jots, and the line that says how many more there are. Nothing is written without jots.
pub(crate) fn write_jots(out: &mut String, found: &Found, words: &[String], viewer: &str) {
    if found.jots.is_empty() {
        return;
    }
    write_jot_lines(out, &found.jots, viewer);
    if found.more_jots > 0 {
        let total = found
            .jots
            .len()
            .saturating_add(found.more_jots)
            .min(MAX_LIMIT);
        let typed: Vec<String> = words.iter().map(|word| shell_word(word)).collect();
        writeln!(
            out,
            "{}; see them with: kioku search {} --limit {total} -- {}",
            plural(found.more_jots, "more jot", "more jots"),
            scope_option(&found.searched),
            typed.join(" ")
        )
        .ok();
    }
}
