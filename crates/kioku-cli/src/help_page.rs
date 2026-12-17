//! The page of the commands in the documentation, `docs/reference/commands.md`, is the text of the tables that `kioku help`
//! answers from: a test builds the page and compares it with the file, so a command that changes cannot leave the page behind.
//! With `KIOKU_WRITE_REFERENCE` set, the test writes the file and compares nothing.

use crate::help_admin::ADMIN;
use crate::help_table::{Entry, MEMORY, SETUP};
use crate::help_tasks::TASKS;
use std::path::{Path, PathBuf};

/// The variable that makes the test write the page.
const WRITE: &str = "KIOKU_WRITE_REFERENCE";

/// The first lines of the page.
const HEAD: &str = "# Commands\n\n\
Every command of `kioku`, with each form of its command line and all its options. `kioku help <command>` says the same\n\
in the terminal.\n\n\
This page is written from the program and a test compares the two. Do not edit it: change the command, then run\n\
`KIOKU_WRITE_REFERENCE=1 cargo test -p kioku-cli help_page`.\n";

/// The parts of the page: the title of each and its commands.
const PARTS: [(&str, &[Entry]); 4] = [
    ("Setting Kioku up", SETUP),
    ("Memories, the map and the search", MEMORY),
    ("Tasks, the session and the hooks", TASKS),
    ("The owner of the house", ADMIN),
];

/// `text` with the characters that Markdown reads as marks made plain.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if matches!(letter, '\\' | '<' | '>' | '*' | '_' | '`' | '[' | ']') {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

/// One command: its words as a heading, what it does and its usage lines. An entry with no usage line is the
/// opening of its part and has no heading.
fn block(entry: &Entry) -> String {
    if entry.usage.is_empty() {
        return format!("{}\n", plain(entry.about));
    }
    let lines: Vec<String> = entry
        .usage
        .iter()
        .map(|line| format!("kioku {line}\n"))
        .collect();
    format!(
        "### `{}`\n\n{}\n\n```text\n{}```\n",
        entry.words,
        plain(entry.about),
        lines.concat()
    )
}

/// The whole page.
fn page() -> String {
    let parts: Vec<String> = PARTS
        .iter()
        .map(|(title, entries)| {
            let blocks: Vec<String> = entries.iter().map(block).collect();
            format!("\n## {title}\n\n{}", blocks.join("\n"))
        })
        .collect();
    format!("{HEAD}{}", parts.concat())
}

/// Where the page lives in the repository.
fn file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/commands.md")
}

/// The number of the first line where `kept` is not `page`, when they are not the same text. The ends of line that a
/// checkout of Windows writes count as plain ones.
fn difference(kept: &str, page: &str) -> Option<usize> {
    let kept = kept.replace("\r\n", "\n");
    if kept == page {
        return None;
    }
    let shorter = kept.lines().count().min(page.lines().count());
    let same = kept
        .lines()
        .zip(page.lines())
        .position(|(one, other)| one != other)
        .unwrap_or(shorter);
    Some(same.saturating_add(1))
}

// a command with two forms has both under its heading, and the marks of Markdown in what it does are made plain.
#[test]
fn a_command_is_a_heading_what_it_does_and_its_forms() {
    let entry = crate::help_table::entry(
        "save",
        "Saves with --new <ticket> in KIOKU_HOME.",
        &["save <title>", "save --task <task> <title>"],
    );
    assert_eq!(
        block(&entry),
        "### `save`\n\nSaves with --new \\<ticket\\> in KIOKU\\_HOME.\n\n\
         ```text\nkioku save <title>\nkioku save --task <task> <title>\n```\n"
    );
}

// an entry with no usage line opens its part: it is a paragraph with no heading.
#[test]
fn an_entry_with_no_form_is_a_paragraph() {
    let entry = crate::help_table::entry("admin", "The commands of the owner.", &[]);
    assert_eq!(block(&entry), "The commands of the owner.\n");
}

// every command of the tables is on the page, under the title of its part.
#[test]
fn the_page_has_every_command_under_its_part() {
    let page = page();
    for (title, entries) in PARTS {
        assert!(page.contains(&format!("\n## {title}\n")), "{title}");
        for entry in entries.iter().filter(|entry| !entry.usage.is_empty()) {
            assert!(
                page.contains(&format!("\n### `{}`\n", entry.words)),
                "{}",
                entry.words
            );
        }
    }
}

// the ends of line of a checkout of Windows are not a difference, and a real one names its first line.
#[test]
fn the_difference_is_the_first_line_that_is_not_the_same() {
    assert_eq!(difference("a\r\nb\r\n", "a\nb\n"), None);
    assert_eq!(difference("a\nb\n", "a\nc\n"), Some(2));
    assert_eq!(difference("a\n", "a\nb\n"), Some(2));
    assert_eq!(difference("", "a\n"), Some(1));
}

// the file of the repository is the page: a command that changes without its page fails here.
#[test]
fn the_page_of_the_repository_is_what_the_tables_say() {
    let (file, page) = (file(), page());
    if std::env::var_os(WRITE).is_some() {
        let folder = file.parent().expect("the page has a folder");
        std::fs::create_dir_all(folder).expect("the folder of the page is made");
        std::fs::write(&file, page).expect("the page is written");
        return;
    }
    let again = format!("run {WRITE}=1 cargo test -p kioku-cli help_page");
    let Ok(kept) = std::fs::read_to_string(&file) else {
        panic!("docs/reference/commands.md cannot be read: {again}");
    };
    if let Some(line) = difference(&kept, &page) {
        panic!("docs/reference/commands.md is not what the program says from line {line}: {again}");
    }
}
