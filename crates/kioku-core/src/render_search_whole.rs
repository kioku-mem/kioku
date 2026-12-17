//! Showing the memories of a search whole: each body quoted in full while the bodies stay within a budget of letters, the
//! first one always up to a fixed number of letters, and the ones that do not fit as their first lines under a head.

use crate::render::{escape_line, kind_said, quote_body};
use crate::render_search::{hit_header, write_hit, write_hops};
use crate::search::{FIRST_LETTERS, Hit, WHOLE_LETTERS};
use std::fmt::Write;

/// The head of the memories that come as their first lines only.
pub const TITLES_HEAD: &str =
    "titles only, no room for their text here; read one with: kioku show <number>";

/// The start of a body, at most `letters` letters, cut after the last whole word when there is a blank in its second half.
fn start_of(body: &str, letters: usize) -> String {
    let taken: String = body.chars().take(letters).collect();
    let half = taken.len() / 2;
    match taken.rfind(char::is_whitespace) {
        Some(at) if at > half => taken.get(..at).unwrap_or(&taken).trim_end().to_owned(),
        _ => taken,
    }
}

/// The line of the things a memory names, when it names some.
fn write_names(out: &mut String, hit: &Hit) {
    if hit.names.is_empty() {
        return;
    }
    let mut names: Vec<String> = hit
        .names
        .iter()
        .map(|named| {
            format!(
                "{} ({})",
                escape_line(&named.name),
                kind_said(named.kind.as_deref())
            )
        })
        .collect();
    if hit.more_names > 0 {
        names.push(format!("and {} more", hit.more_names));
    }
    writeln!(out, "  names: {}", names.join(", ")).ok();
}

/// A memory with `text` as its body, the line that says where it was cut when it was, what it names and its hops.
fn write_whole(out: &mut String, hit: &Hit, viewer: &str, text: &str, cut: bool) {
    writeln!(out, "{}", hit_header(hit, viewer, &escape_line(&hit.title))).ok();
    out.push_str(&quote_body(text));
    if cut {
        writeln!(
            out,
            "  cut here; read all of it with: kioku show {}",
            hit.id
        )
        .ok();
    }
    write_names(out, hit);
    write_hops(out, hit);
}

/// Writes the memories found: a memory that no longer counts with its title and what replaced it; a current one that another agent corrected as its
/// first line and a line for each correction, with no body; the first other current one whole up to
/// `FIRST_LETTERS` letters; each other current one whole while the bodies written stay within `WHOLE_LETTERS`, and as its
/// first line under `TITLES_HEAD` when it does not fit.
pub(crate) fn write_hits(out: &mut String, hits: &[Hit], viewer: &str) {
    let mut left = WHOLE_LETTERS;
    let mut first = true;
    let mut titles: Vec<&Hit> = Vec::new();
    for hit in hits {
        if hit.state != "current" {
            write_hit(out, hit, viewer);
            continue;
        }
        if !hit.corrected.is_empty() {
            writeln!(out, "{}", hit_header(hit, viewer, &escape_line(&hit.title))).ok();
            for correction in &hit.corrected {
                writeln!(
                    out,
                    "  corrected by {} in #{}",
                    correction.agent, correction.id
                )
                .ok();
            }
            continue;
        }
        let letters = hit.body.chars().count();
        if first {
            first = false;
            let cut = hit.body_goes_on || letters > FIRST_LETTERS;
            let text = if cut {
                start_of(&hit.body, FIRST_LETTERS)
            } else {
                hit.body.clone()
            };
            left = left.saturating_sub(text.chars().count());
            write_whole(out, hit, viewer, &text, cut);
        } else if !hit.body_goes_on && letters <= left {
            left = left.saturating_sub(letters);
            write_whole(out, hit, viewer, &hit.body, false);
        } else {
            titles.push(hit);
        }
    }
    if titles.is_empty() {
        return;
    }
    writeln!(out, "{TITLES_HEAD}").ok();
    for hit in titles {
        writeln!(out, "{}", hit_header(hit, viewer, &escape_line(&hit.title))).ok();
    }
}
