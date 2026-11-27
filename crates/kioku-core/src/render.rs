//! Showing what people wrote as data: quoted, with every control character escaped.

use crate::memory::{MemoryView, Saved};
use std::fmt::Write;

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
    writeln!(out, "title: {}", escape_line(&memory.title)).ok();
    out.push_str("body:\n");
    out.push_str(&quote_body(&memory.body));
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
    fn every_line_of_a_body_is_quoted() {
        assert_eq!(quote_body("one\n\ttwo\u{1b}"), "> one\n> \ttwo\\u{1b}\n");
        assert_eq!(quote_body("x\r\ny"), "> x\n> y\n");
        assert_eq!(quote_body("x\n"), "> x\n");
        assert_eq!(quote_body("x\n\n"), "> x\n> \n");
    }
}
