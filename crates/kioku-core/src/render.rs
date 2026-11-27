//! Showing what people wrote as data: quoted, with every control character escaped.

use crate::memory::{MemoryView, Saved};
use crate::search::{Found, Hit, MAX_LIMIT, Searched};
use crate::supersede::{Adopted, Replaced};
use std::fmt::Write;

/// How many letters of a body a search shows.
const EXCERPT_LETTERS: usize = 300;
/// How many lines of a body a search shows.
const EXCERPT_LINES: usize = 4;

fn needs_escape(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        )
}

/// Escapes one piece of text so it cannot look like another line or act on a terminal: a backslash and every
/// control, line-separator or direction-changing character is written as an escape.
#[must_use]
pub fn escape_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if needs_escape(c) => {
                write!(out, "\\u{{{:x}}}", u32::from(c)).ok();
            }
            c => out.push(c),
        }
    }
    out
}

/// Quotes a body: every line starts with `> `, and everything but the tab is escaped inside the line.
#[must_use]
pub fn quote_body(text: &str) -> String {
    let mut out = String::new();
    let text = text.strip_suffix('\n').unwrap_or(text);
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let escaped = escape_line(line).replace("\\t", "\t");
        out.push_str("> ");
        out.push_str(&escaped);
        out.push('\n');
    }
    out
}

/// The one line that says where a saved memory fell.
#[must_use]
pub fn saved_line(saved: &Saved) -> String {
    format!(
        "saved #{} | drawer {} | loose | kind {}",
        saved.id,
        saved.drawer,
        saved.kind.as_str()
    )
}

/// The one line that says where a replacement fell and which memories it replaced.
#[must_use]
pub fn replaced_line(replaced: &Replaced) -> String {
    let numbers = replaced
        .supersedes
        .iter()
        .map(|number| format!("#{number}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "saved #{} | drawer {} | loose | kind {} | supersedes {numbers}",
        replaced.id,
        replaced.drawer,
        replaced.kind.as_str()
    )
}

/// The one line that says where an adopted copy fell and where it came from.
#[must_use]
pub fn adopted_line(adopted: &Adopted) -> String {
    format!(
        "saved #{} | drawer {} | loose | kind {} | origin {}",
        adopted.id,
        adopted.drawer,
        adopted.kind.as_str(),
        adopted.origin
    )
}

/// The whole memory as shown to `viewer`.
#[must_use]
pub fn memory_card(memory: &MemoryView, viewer: &str) -> String {
    let owner = if memory.owner == viewer {
        "yours"
    } else {
        memory.owner.as_str()
    };
    let mut out = format!(
        "memory #{}\nstate: {}\nkind: {}\ndrawer: {}\nowner: {}\nsaved: {}\n",
        memory.id, memory.state, memory.kind, memory.drawer, owner, memory.created_at
    );
    if let Some(commit) = &memory.commit_hash {
        writeln!(out, "commit: {commit}").ok();
    }
    if let Some(origin) = &memory.origin {
        writeln!(out, "origin: {}", escape_line(origin)).ok();
    }
    writeln!(out, "title: {}", escape_line(&memory.title)).ok();
    out.push_str("body:\n");
    out.push_str(&quote_body(&memory.body));
    out
}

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

fn write_hit(out: &mut String, hit: &Hit, viewer: &str) {
    let owner = if hit.owner == viewer {
        "yours"
    } else {
        hit.owner.as_str()
    };
    let day: String = hit.created_at.chars().take(10).collect();
    let state = if hit.state == "current" {
        String::new()
    } else {
        format!("{} | ", hit.state)
    };
    writeln!(
        out,
        "#{} | {} | {} | {} | drawer {} | {}{}",
        hit.id,
        hit.kind,
        owner,
        day,
        hit.drawer,
        state,
        escape_line(&hit.title)
    )
    .ok();
    if hit.state != "current" {
        writeln!(out, "  not current; read it with: kioku show {}", hit.id).ok();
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
}

/// The answer to a search as shown to `viewer`: what was searched and where, then each memory, then how many
/// more there are. `words` are the words that were looked for.
#[must_use]
pub fn search_report(found: &Found, words: &[String], viewer: &str) -> String {
    let quoted = words
        .iter()
        .map(|word| format!("\"{}\"", escape_line(word)))
        .collect::<Vec<_>>()
        .join(" or ");
    let mut out = match &found.searched {
        Searched::Drawer {
            id,
            by_default: true,
        } => format!("search for {quoted} in drawer {id}; use --all to search every drawer\n"),
        Searched::Drawer { id, .. } => format!("search for {quoted} in drawer {id}\n"),
        Searched::Everywhere => {
            format!("search for {quoted} in every drawer except personal and system\n")
        }
    };
    if found.hits.is_empty() {
        out.push_str("nothing found: try other words");
        if matches!(
            found.searched,
            Searched::Drawer {
                by_default: true,
                ..
            }
        ) {
            out.push_str(", or use --all to search every drawer");
        }
        out.push('\n');
        return out;
    }
    for hit in &found.hits {
        write_hit(&mut out, hit, viewer);
    }
    write_more(&mut out, found, &words.join(" "));
    out
}

/// The line that says how many more memories there are and how to see them, when there are some.
fn write_more(out: &mut String, found: &Found, typed: &str) {
    if found.more == 0 {
        return;
    }
    let scope = match &found.searched {
        Searched::Drawer { id, .. } => format!("--drawer {id}"),
        Searched::Everywhere => "--all".to_owned(),
    };
    let total = found.hits.len().saturating_add(found.more).min(MAX_LIMIT);
    writeln!(
        out,
        "{} more; see them with: kioku search {scope} --limit {total} -- {typed}",
        found.more
    )
    .ok();
}

/// The answer to a search by origin as shown to `viewer`: where it looked, then each memory.
#[must_use]
pub fn origin_report(found: &Found, origin: &str, viewer: &str) -> String {
    let place = match &found.searched {
        Searched::Drawer { id, .. } => format!("drawer {id}"),
        Searched::Everywhere => "every drawer except personal and system".to_owned(),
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
    fn control_characters_never_pass_raw() {
        let shown = escape_line("a\nb\u{1b}[31m\u{2028}c\\d");
        assert_eq!(shown, "a\\nb\\u{1b}[31m\\u{2028}c\\\\d");
        assert!(!shown.chars().any(char::is_control));
    }

    #[test]
    fn plain_text_in_any_language_is_kept() {
        assert_eq!(
            escape_line("la decisi\u{f3}n \u{51b3}\u{5b9a}"),
            "la decisi\u{f3}n \u{51b3}\u{5b9a}"
        );
    }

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

    #[test]
    fn every_line_of_a_body_is_quoted() {
        assert_eq!(quote_body("one\n\ttwo\u{1b}"), "> one\n> \ttwo\\u{1b}\n");
        assert_eq!(quote_body("x\r\ny"), "> x\n> y\n");
        assert_eq!(quote_body("x\n"), "> x\n");
        assert_eq!(quote_body("x\n\n"), "> x\n> \n");
    }
}
