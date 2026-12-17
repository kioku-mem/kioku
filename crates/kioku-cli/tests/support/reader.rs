//! Helpers for the tests of what the command-line reader says when it refuses a command line.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox};
use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

/// Who calls: an agent the house knows, nobody at all, or somebody who runs outside any house.
#[derive(Clone, Copy, Debug)]
pub enum Caller {
    Agent,
    Nobody,
    NoHouse,
}

pub const CALLERS: [Caller; 3] = [Caller::Agent, Caller::Nobody, Caller::NoHouse];

/// Runs the program as `caller`.
pub fn run_as(sandbox: &Sandbox, caller: Caller, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    match caller {
        Caller::Agent => sandbox.kioku(args).agent("ana").run(),
        Caller::Nobody => sandbox.kioku(args).run(),
        Caller::NoHouse => sandbox.kioku(args).no_home().dir(&sandbox.outside()).run(),
    }
}

/// Every file and folder under `root`, with its bytes (nothing for a folder).
pub fn tree(root: &Path) -> Result<BTreeMap<String, Vec<u8>>, Box<dyn Error>> {
    fn walk(
        base: &Path,
        at: &Path,
        into: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<(), Box<dyn Error>> {
        for entry in std::fs::read_dir(at)? {
            let path = entry?.path();
            let name = path.strip_prefix(base)?.display().to_string();
            if path.is_dir() {
                into.insert(name, Vec::new());
                walk(base, &path, into)?;
            } else {
                into.insert(
                    name,
                    std::fs::read(&path).unwrap_or_else(|_| b"unreadable".to_vec()),
                );
            }
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    walk(root, root, &mut found)?;
    Ok(found)
}

/// A refusal of the reader: status 2, nothing on the standard output, `first` as the first line of the errors, and
/// after it only lines that start with `hint: `, in plain ASCII with no control byte. Returns the lines of the way.
pub fn refusal<'a>(out: &'a Out, first: &str) -> Vec<&'a str> {
    refusal_with(out, 2, first)
}

/// The same refusal, with the status `code`.
pub fn refusal_with<'a>(out: &'a Out, code: i32, first: &str) -> Vec<&'a str> {
    assert_eq!(out.code, code, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let mut lines = out.stderr.lines();
    assert_eq!(lines.next(), Some(first), "{out:?}");
    let hints: Vec<&str> = lines.collect();
    assert!(!hints.is_empty(), "no way is given: {out:?}");
    for line in &hints {
        assert!(line.starts_with("hint: "), "{out:?}");
    }
    assert!(out.stderr.ends_with('\n'), "{out:?}");
    assert!(
        out.stderr
            .bytes()
            .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
        "a control byte or a letter that is not ASCII: {out:?}"
    );
    hints
}

/// What the way of an unknown option has to say: where the usage is read, how to write a text that starts with a
/// dash, nothing about a comment or a hash, no help, and nothing of what the caller wrote (`typed`, when it is plain).
pub fn check_unknown_way(hints: &[&str], typed: Option<&str>, out: &Out) {
    let text = hints.join("\n");
    assert!(text.to_lowercase().contains("usage"), "{out:?}");
    assert!(has_dashes_word(&text), "{out:?}");
    assert_plain_way(&text, out);
    if let Some(typed) = typed {
        assert!(
            !text.contains(typed),
            "the way repeats what was typed: {out:?}"
        );
    }
}

/// What the way of a missing value has to say: the option and its value between angle brackets.
pub fn check_missing_way(hints: &[&str], option: &str, out: &Out) {
    let text = hints.join("\n");
    assert!(text.contains(&format!("--{option} <")), "{out:?}");
    if matches!(option, "proof" | "decision" | "merge") {
        assert!(text.contains("comment"), "{out:?}");
        assert!(text.contains(&format!("--{option} 5")), "{out:?}");
        assert!(!text.contains("#5"), "{out:?}");
    } else {
        assert_plain_way(&text, out);
    }
    assert!(!text.to_lowercase().contains("help"), "{out:?}");
}

/// What the way of a value that is not wanted has to say: the option alone, and that it takes no value.
pub fn check_extra_way(hints: &[&str], option: &str, out: &Out) {
    let text = hints.join("\n");
    assert!(text.contains(&format!("--{option}")), "{out:?}");
    assert!(!text.contains(&format!("--{option}=")), "{out:?}");
    assert!(text.contains("value"), "{out:?}");
    assert_plain_way(&text, out);
}

fn assert_plain_way(text: &str, out: &Out) {
    assert!(!text.contains("comment"), "{out:?}");
    assert!(!text.contains('#'), "{out:?}");
    assert!(!text.to_lowercase().contains("help"), "{out:?}");
    assert!(!text.contains(" -h"), "{out:?}");
}

/// Whether `--` stands as a word of its own in the text (between quotes or loose).
fn has_dashes_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.match_indices("--").any(|(at, _)| {
        let before = at.checked_sub(1).and_then(|i| bytes.get(i)).copied();
        let after = bytes.get(at.saturating_add(2)).copied();
        let joined = |byte: Option<u8>| {
            byte.is_some_and(|b| b == b'-' || b == b'=' || b.is_ascii_alphanumeric())
        };
        !joined(before) && !joined(after)
    })
}

/// The commands the program has, taken from its README and its library and confirmed by the program itself: a
/// candidate is a command when the program does not say it is unknown. Forms of several words (`admin relocate`) come
/// whole.
pub fn commands(sandbox: &Sandbox) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let pages = library()?;
    let mut forms: Vec<Vec<String>> = Vec::new();
    for piece in pages.split("`kioku ").skip(1) {
        let words: Vec<String> = piece
            .split(' ')
            .take(3)
            .map(|word| {
                let name: String = word
                    .chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                    .collect();
                if name.starts_with(|c: char| c.is_ascii_lowercase()) {
                    name
                } else {
                    String::new()
                }
            })
            .take_while(|word| !word.is_empty())
            .collect();
        for count in 1..=words.len() {
            let form: Vec<String> = words.iter().take(count).cloned().collect();
            if !forms.contains(&form) {
                forms.push(form);
            }
        }
    }
    let mut known = Vec::new();
    for form in forms {
        let first = form.first().map_or("", String::as_str);
        let mut probe: Vec<&str> = vec![first];
        probe.extend([
            "zzq1", "zzq2", "zzq3", "zzq4", "zzq5", "zzq6", "zzq7", "zzq8",
        ]);
        let out = sandbox.kioku(&probe).run()?;
        if !out.stderr.contains("unknown command") {
            known.push(form);
        }
    }
    Ok(known)
}

/// The options the program has, taken from its README and its library and sorted by what the reader answers to
/// `list --x` and `open --x`: `(with a value, without one)`. `area` takes a value only in `open`, and comes out of both lists.
pub fn options(sandbox: &Sandbox) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
    let pages = library()?;
    let mut names: Vec<String> = Vec::new();
    for piece in pages.split("--").skip(1) {
        let name: String = piece
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '-')
            .collect();
        let name = name.trim_end_matches('-').to_owned();
        // `--help` is read before the command line is, and it is no option of any command.
        if !name.is_empty() && name != "help" && !names.contains(&name) {
            names.push(name);
        }
    }
    let (mut valued, mut plain) = (Vec::new(), Vec::new());
    for name in names {
        let flag = format!("--{name}");
        let in_list = sandbox.kioku(&["list", &flag]).run()?;
        let in_open = sandbox.kioku(&["open", &flag]).run()?;
        if in_list.stderr.contains("unknown option") {
            continue;
        }
        if in_list.stderr.contains("missing argument") {
            valued.push(name);
        } else if !in_open.stderr.contains("missing argument") {
            plain.push(name);
        }
    }
    Ok((valued, plain))
}

/// The text of the README and of every page of the library under `docs/`, one after the other.
pub fn library() -> Result<String, Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let mut text = std::fs::read_to_string(root.join("README.md"))?;
    let mut folders = vec![root.join("docs")];
    let mut pages = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                pages.push(path);
            }
        }
    }
    pages.sort();
    for page in pages {
        text.push('\n');
        text.push_str(&std::fs::read_to_string(page)?);
    }
    Ok(text)
}
