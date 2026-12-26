//! Showing the answer to a search: the things the words name, each memory with its body, how many more there are, and
//! the memories the map connects.

use crate::hops::HopKind;
use crate::render::{escape_line, plural, quote_body, shell_word};
use crate::render_jots::write_jots;
use crate::render_search_common::write_block;
use crate::render_search_map::{write_neighbours, write_things};
use crate::render_search_whole::write_hits;
use crate::render_task::task_line;
use crate::search::{Found, Hit, MAX_LIMIT, Searched};
use crate::search_terms::is_plain_word;
use std::fmt::Write;

/// How many letters of a body a search shows.
const EXCERPT_LETTERS: usize = 300;
/// How many lines of a body a search shows.
const EXCERPT_LINES: usize = 4;

/// The start of a body for a search: a few lines and a few letters. The flag says whether the body goes on
/// after what is returned; `goes_on` says it already went on before the text that was given.
#[must_use]
pub fn excerpt(body: &str, goes_on: bool) -> (String, bool) {
    let body = body.strip_suffix('\n').unwrap_or(body);
    let mut shown = String::new();
    let mut left = EXCERPT_LETTERS;
    let mut cut = goes_on;
    for (index, line) in body.split('\n').enumerate() {
        if index >= EXCERPT_LINES || left == 0 {
            cut = true;
            break;
        }
        let letters = line.chars().count();
        if index > 0 {
            shown.push('\n');
        }
        shown.extend(line.chars().take(left));
        if letters > left {
            cut = true;
            break;
        }
        left = left.saturating_sub(letters);
    }
    (shown, cut)
}

/// The line that heads a memory: its number, type, owner, day, drawer, task and state, and `title`, which the
/// caller has already escaped.
pub(crate) fn hit_header(hit: &Hit, viewer: &str, title: &str) -> String {
    let owner = if hit.owner == viewer {
        "yours"
    } else {
        hit.owner.as_str()
    };
    let day = crate::render::day_of(&hit.created_at);
    let state = if hit.state == "current" {
        String::new()
    } else {
        format!("{} | ", hit.state)
    };
    let task = hit
        .task
        .as_ref()
        .map_or_else(String::new, |id| format!("task {id} | "));
    let lives = hit.pinned.as_ref().map_or_else(String::new, |paper| {
        format!(" | lives in {}", escape_line(paper))
    });
    format!(
        "#{} | {} | {} | {} | drawer {} | {}{}{}{}",
        hit.id, hit.kind, owner, day, hit.drawer, task, state, title, lives
    )
}

pub(crate) fn write_hit(out: &mut String, hit: &Hit, viewer: &str) {
    writeln!(out, "{}", hit_header(hit, viewer, &escape_line(&hit.title))).ok();
    if hit.state != "current" {
        match hit.valid_today {
            Some(today) => writeln!(
                out,
                "  the one that counts today is #{today}; read it with: kioku show {today}"
            ),
            None => writeln!(out, "  not current; read it with: kioku show {}", hit.id),
        }
        .ok();
        write_hops(out, hit);
        return;
    }
    let (text, cut) = excerpt(&hit.body, hit.body_goes_on);
    out.push_str(&quote_body(&text));
    if cut {
        writeln!(
            out,
            "  cut here; read all of it with: kioku show {}",
            hit.id
        )
        .ok();
    }
    write_hops(out, hit);
}

/// The lines under a memory for what lies one hop away, and the line that counts what was left out.
pub(crate) fn write_hops(out: &mut String, hit: &Hit) {
    for hop in &hit.hops {
        let label = match hop.kind {
            HopKind::SupersededBy => "superseded by",
            HopKind::SeeAlso => "see also",
        };
        let place = hop
            .drawer
            .as_ref()
            .map_or_else(String::new, |drawer| format!(" (drawer {drawer})"));
        writeln!(
            out,
            "  {label} #{}{place}: {}",
            hop.id,
            escape_line(&hop.title)
        )
        .ok();
    }
    if hit.more_hops > 0 {
        writeln!(
            out,
            "  and {} more; see them with: kioku show {}",
            hit.more_hops, hit.id
        )
        .ok();
    }
}

/// The groups of a search as they are typed on a command line: a word with no sign as it is, a group between quotes,
/// so that typed again they are the same groups.
fn typed_words(words: &[String]) -> String {
    words
        .iter()
        .map(|word| {
            if is_plain_word(word) {
                word.clone()
            } else {
                shell_word(word)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The answer to a search as shown to `viewer`: what was searched and where, the things the words name, each memory,
/// how many more there are and the memories the map connects. `words` are the words that were looked for.
#[must_use]
pub fn search_report(found: &Found, words: &[String], viewer: &str) -> String {
    let quoted = words
        .iter()
        .map(|word| format!("\"{}\"", escape_line(word)))
        .collect::<Vec<_>>()
        .join(" or ");
    let mut out = match &found.searched {
        Searched::House { first } => {
            format!("search for {quoted} in the whole house, drawer {first} weighted\n")
        }
        Searched::Drawer { id } => format!("search for {quoted} in drawer {id}\n"),
        Searched::Everywhere => {
            format!("search for {quoted} in every drawer except personal and system\n")
        }
        Searched::Task { id } => format!("search for {quoted} in task {id}\n"),
    };
    if found.hits.is_empty()
        && found.jots.is_empty()
        && found.tasks.is_empty()
        && found.common.hits.is_empty()
        && found.things.is_empty()
    {
        out.push_str("nothing found: try other words\n");
        if found.personal > 0 {
            let typed: Vec<String> = words.iter().map(|word| shell_word(word)).collect();
            writeln!(
                out,
                "note: {} in the personal drawer: kioku search --drawer personal -- {}",
                found.personal,
                typed.join(" ")
            )
            .ok();
        }
        return out;
    }
    write_things(&mut out, &found.things);
    if found.hits.is_empty() && !found.things.is_empty() {
        out.push_str("no memory matches the words\n");
    }
    write_hits(&mut out, &found.hits, viewer);
    write_more(&mut out, found, &typed_words(words));
    write_neighbours(&mut out, &found.neighbours, viewer);
    write_block(&mut out, &found.common, viewer);
    write_jots(&mut out, found, words, viewer);
    write_tasks(&mut out, found, words);
    out
}

/// The block of the tasks found: a line for each, as `kioku list` tells it, and how many more there are. Nothing is
/// written without tasks.
fn write_tasks(out: &mut String, found: &Found, words: &[String]) {
    if found.tasks.is_empty() {
        return;
    }
    out.push_str("tasks:\n");
    let with_drawer = matches!(
        found.searched,
        Searched::Everywhere | Searched::House { .. }
    );
    for line in &found.tasks {
        out.push_str(&task_line(line, None, with_drawer));
        out.push('\n');
    }
    if found.more_tasks > 0 {
        let total = found
            .tasks
            .len()
            .saturating_add(found.more_tasks)
            .min(MAX_LIMIT);
        let typed: Vec<String> = words.iter().map(|word| shell_word(word)).collect();
        writeln!(
            out,
            "{}; see them with: kioku search {} --limit {total} -- {}",
            plural(found.more_tasks, "more task", "more tasks"),
            scope_option(&found.searched),
            typed.join(" ")
        )
        .ok();
    }
}

/// The option that says where a search looked, as it is typed to search there again.
pub(crate) fn scope_option(searched: &Searched) -> String {
    match searched {
        Searched::Drawer { id } => format!("--drawer {id}"),
        Searched::Everywhere | Searched::House { .. } => "--all".to_owned(),
        Searched::Task { id } => format!("--task {id}"),
    }
}

/// The line that says how many more memories there are and how to see them, when there are some.
fn write_more(out: &mut String, found: &Found, typed: &str) {
    if found.more == 0 {
        return;
    }
    let scope = scope_option(&found.searched);
    let total = found.hits.len().saturating_add(found.more).min(MAX_LIMIT);
    let archived = if found.archived { " --archived" } else { "" };
    writeln!(
        out,
        "{} more; see them with: kioku search {scope}{archived} --limit {total} -- {typed}",
        found.more
    )
    .ok();
}

/// The answer to a search by origin as shown to `viewer`: where it looked, then each memory.
#[must_use]
pub fn origin_report(found: &Found, origin: &str, viewer: &str) -> String {
    let place = match &found.searched {
        Searched::Drawer { id } => format!("drawer {id}"),
        Searched::Everywhere | Searched::House { .. } => {
            "every drawer except personal and system".to_owned()
        }
        Searched::Task { id } => format!("task {id}"),
    };
    if found.hits.is_empty() {
        return format!("nothing found with origin {origin} in {place}\n");
    }
    let mut out = format!("search for origin {origin} in {place}\n");
    for hit in &found.hits {
        write_hit(&mut out, hit, viewer);
    }
    write_more(&mut out, found, origin);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_excerpt_keeps_a_few_lines_and_letters_and_says_when_it_cut() {
        assert_eq!(excerpt("one\ntwo\n", false), ("one\ntwo".to_owned(), false));
        assert_eq!(excerpt("one", true), ("one".to_owned(), true));
        let many = "a\nb\nc\nd\ne";
        assert_eq!(excerpt(many, false), ("a\nb\nc\nd".to_owned(), true));
        let long = "x".repeat(500);
        let (text, cut) = excerpt(&long, false);
        assert_eq!(text.chars().count(), EXCERPT_LETTERS);
        assert!(cut);
        let (text, cut) = excerpt(&"y".repeat(EXCERPT_LETTERS), false);
        assert_eq!(text.chars().count(), EXCERPT_LETTERS);
        assert!(!cut);
        let (text, cut) = excerpt("\u{e9}\u{e9}", false);
        assert_eq!((text.as_str(), cut), ("\u{e9}\u{e9}", false));
    }
}
