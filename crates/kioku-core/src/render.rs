//! Showing what people wrote as data: quoted, with every control character escaped.

pub use crate::render_duplicates::duplicates_report;
pub use crate::render_idle::idle_report;
pub use crate::render_review::review_report;
pub use crate::render_search::{excerpt, origin_report, search_report};

use crate::jot::Jotted;
use crate::link::Linked;
use crate::memory::{MemoryView, Saved};
use crate::pin::Pinned;
use crate::relations::History;
pub use crate::render_hanging::replaced_report;
use crate::supersede::{Adopted, Replaced};
use std::fmt::Write;

pub(crate) fn needs_escape(c: char) -> bool {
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
    escape(text, false)
}

/// The escape of `escape_line`, which writes a tab as it is when `keep_tab` holds.
fn escape(text: &str, keep_tab: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' if keep_tab => out.push('\t'),
            '\t' => out.push_str("\\t"),
            c if needs_escape(c) => {
                write!(out, "\\u{{{:x}}}", u32::from(c)).ok();
            }
            c => out.push(c),
        }
    }
    out
}

/// One word of a command line, protected so that a terminal neither breaks it nor runs it: a word made only of
/// ASCII letters and digits is left as it is, any other is put between single quotes.
#[must_use]
pub fn shell_word(word: &str) -> String {
    if !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// Quotes a body: every line starts with `> `, and everything but the tab is escaped inside the line.
#[must_use]
pub fn quote_body(text: &str) -> String {
    let mut out = String::new();
    let text = text.strip_suffix('\n').unwrap_or(text);
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let escaped = escape(line, true);
        out.push_str("> ");
        out.push_str(&escaped);
        out.push('\n');
    }
    out
}

/// What a line says about the task of what it tells: `task <id>`, or `loose` when there is none.
fn task_part(task: Option<&String>) -> String {
    task.map_or_else(|| "loose".to_owned(), |id| format!("task {id}"))
}

/// The one line that says where a saved memory fell.
#[must_use]
pub fn saved_line(saved: &Saved) -> String {
    format!(
        "saved #{} | drawer {} | {} | kind {}",
        saved.id,
        saved.drawer,
        task_part(saved.task.as_ref()),
        saved.kind.as_str()
    )
}

/// The one line that says where a jot fell.
#[must_use]
pub fn jotted_line(jotted: &Jotted) -> String {
    let mut line = format!(
        "jotted #{} | drawer {} | {} | unverified",
        jotted.id,
        jotted.drawer,
        task_part(jotted.task.as_ref())
    );
    if let Some(job) = &jotted.job {
        line.push_str(" | job ");
        line.push_str(job);
    }
    line
}

/// The one line that says where a replacement fell and which memories it replaced.
#[must_use]
pub fn replaced_line(replaced: &Replaced) -> String {
    format!(
        "saved #{} | drawer {} | {} | kind {} | supersedes {}",
        replaced.id,
        replaced.drawer,
        task_part(replaced.task.as_ref()),
        replaced.kind.as_str(),
        numbers(&replaced.supersedes)
    )
}

/// The one line that says where an adopted copy fell and where it came from.
#[must_use]
pub fn adopted_line(adopted: &Adopted) -> String {
    format!(
        "saved #{} | drawer {} | {} | kind {} | origin {}",
        adopted.id,
        adopted.drawer,
        task_part(adopted.task.as_ref()),
        adopted.kind.as_str(),
        adopted.origin
    )
}

/// The numbers of some memories in one line, each with its `#`.
#[must_use]
pub fn numbers(list: &[i64]) -> String {
    list.iter()
        .map(|number| format!("#{number}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A text cut to `letters` letters, with `...` after it when it was longer, and escaped after the cut, so that an
/// escape is never left half written.
pub(crate) fn cut_escaped(text: &str, letters: usize) -> String {
    if text.chars().nth(letters).is_none() {
        return escape_line(text);
    }
    let kept: String = text.chars().take(letters).collect();
    format!("{}...", escape_line(&kept))
}

/// The day of a stored time: its first ten letters, `YYYY-MM-DD`.
pub(crate) fn day_of(time: &str) -> String {
    time.chars().take(10).collect()
}

/// The kind of a thing as the answers write it: `no kind` when it has none.
pub(crate) fn kind_said(kind: Option<&str>) -> &str {
    kind.unwrap_or("no kind")
}

/// The count followed by the noun: `one` when the count is 1, `many` otherwise.
pub(crate) fn plural<N: std::fmt::Display + PartialEq + From<u8> + Copy>(
    count: N,
    one: &str,
    many: &str,
) -> String {
    if count == N::from(1) {
        format!("{count} {one}")
    } else {
        format!("{count} {many}")
    }
}

/// The one line that says what a link did.
#[must_use]
pub fn linked_line(linked: Linked) -> String {
    match linked {
        Linked::Made(a, b) => format!("linked #{a} and #{b}"),
        Linked::Already(a, b) => format!("#{a} and #{b} were already linked"),
    }
}

/// The one line that says where a pinned memory lives, and where it lived before when that changed.
#[must_use]
pub fn pinned_line(pinned: &Pinned) -> String {
    let mut line = format!(
        "pinned #{} | lives in {}",
        pinned.id,
        escape_line(&pinned.paper)
    );
    if let Some(was) = &pinned.was {
        line.push_str(" | was ");
        line.push_str(&escape_line(was));
    }
    line
}

/// The history of a memory: each replacement with who, when and why, each time a memory of the chain was pinned
/// and the memory that counts today.
#[must_use]
pub fn history_report(history: &History) -> String {
    let mut out = format!("history of memory #{}\n", history.number);
    if history.steps.is_empty() {
        writeln!(
            out,
            "no replacements: memory #{} has not replaced or been replaced by another (state {})",
            history.number, history.state
        )
        .ok();
    }
    for step in &history.steps {
        writeln!(
            out,
            "#{} -> #{} | {} | {} | {}",
            step.old,
            step.new,
            step.agent,
            step.at,
            escape_line(&step.reason)
        )
        .ok();
    }
    for pin in &history.pins {
        writeln!(
            out,
            "#{} pinned | {} | {} | {}",
            pin.memory,
            escape_line(&pin.agent),
            pin.at,
            escape_line(&pin.paper)
        )
        .ok();
    }
    if !history.steps.is_empty() {
        writeln!(out, "valid today: #{}", history.today).ok();
    }
    out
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
    if let Some(task) = &memory.task {
        writeln!(out, "task: {task}").ok();
    }
    if let Some(commit) = &memory.commit_hash {
        writeln!(out, "commit: {commit}").ok();
    }
    if let Some(origin) = &memory.origin {
        writeln!(out, "origin: {}", escape_line(origin)).ok();
    }
    if !memory.supersedes.is_empty() {
        writeln!(out, "supersedes: {}", numbers(&memory.supersedes)).ok();
    }
    if let Some(step) = &memory.superseded_by {
        writeln!(out, "superseded by: #{}", step.new).ok();
        writeln!(out, "reason: {}", escape_line(&step.reason)).ok();
    }
    if let Some(today) = memory.valid_today {
        writeln!(out, "valid today: #{today}").ok();
    }
    for correction in &memory.corrected {
        writeln!(
            out,
            "corrected by {} in #{} | {} | {}",
            correction.agent,
            correction.id,
            correction.day,
            escape_line(&correction.reason)
        )
        .ok();
    }
    if !memory.see_also.is_empty() {
        writeln!(out, "see also: {}", numbers(&memory.see_also)).ok();
    }
    if let Some(paper) = &memory.pinned {
        writeln!(out, "lives in: {}", escape_line(paper)).ok();
    }
    out.push_str(&crate::render_dispute::dispute_lines(&memory.disputes));
    writeln!(out, "title: {}", escape_line(&memory.title)).ok();
    out.push_str("body:\n");
    out.push_str(&quote_body(&memory.body));
    out.push_str(&crate::render_hanging::from_this(memory));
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
    fn a_count_of_one_takes_the_singular_and_any_other_the_plural() {
        assert_eq!(plural(1_usize, "more jot", "more jots"), "1 more jot");
        assert_eq!(plural(0_usize, "more jot", "more jots"), "0 more jots");
        assert_eq!(plural(2_i64, "day", "days"), "2 days");
    }

    #[test]
    fn a_word_is_protected_for_the_terminal_unless_it_is_plain() {
        assert_eq!(shell_word("kappa14"), "kappa14");
        assert_eq!(shell_word("o'clock"), "'o'\\''clock'");
        assert_eq!(shell_word("a b"), "'a b'");
        assert_eq!(shell_word("$(x)"), "'$(x)'");
        assert_eq!(shell_word("d\u{e9}j\u{e0}"), "'d\u{e9}j\u{e0}'");
        assert_eq!(shell_word(""), "''");
    }

    #[test]
    fn every_line_of_a_body_is_quoted() {
        assert_eq!(quote_body("one\n\ttwo\u{1b}"), "> one\n> \ttwo\\u{1b}\n");
        assert_eq!(quote_body("x\r\ny"), "> x\n> y\n");
        assert_eq!(quote_body("x\n"), "> x\n");
        assert_eq!(quote_body("x\n\n"), "> x\n> \n");
    }
}
