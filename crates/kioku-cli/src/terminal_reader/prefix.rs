//! Finding the word that names the command: what is skipped in front of it is a closed list.

use super::scope::Scope;
use super::words::Word;

/// The options of `sudo` that take a value.
const SUDO_VALUES: [&str; 10] = ["-u", "-g", "-h", "-p", "-C", "-r", "-t", "-T", "-U", "-D"];
/// The options of `env` that take a value.
const ENV_VALUES: [&str; 3] = ["-u", "-C", "-S"];
/// The words that open a block or a condition, and the wrappers that take no option.
const SKIPPED: [&str; 13] = [
    "if", "then", "else", "elif", "do", "while", "until", "!", "{", "}", "time", "nohup", "command",
];

/// The place of the word that names the command: after the assignments, the words of blocks and conditions, and the
/// wrappers `time`, `nohup`, `command`,
/// `exec`, `env`, `sudo`, `nice` and `uv run`, with the options of those that take them. With any other word in front,
/// that word is the command. When `record` is set the assignments are given to the scope.
pub(super) fn command_index(words: &[Word], scope: &mut Scope<'_>, record: bool) -> usize {
    let mut at = 0_usize;
    loop {
        let Some(word) = words.get(at) else {
            return at;
        };
        if let Some((name, value)) = word.assignment() {
            if record {
                let known = scope.expand(&value);
                scope.assign(&name, known);
            }
            at = at.saturating_add(1);
            continue;
        }
        let Some(text) = word.text() else {
            return at;
        };
        let after = at.saturating_add(1);
        at = match text.as_str() {
            "export" | "local" | "declare" | "readonly" | "typeset" => {
                return declared(words, skip_options(words, after, &[]), scope, record);
            }
            "exec" => after,
            "env" => skip_options(words, after, &ENV_VALUES),
            "sudo" => skip_options(words, after, &SUDO_VALUES),
            "nice" => skip_options(words, after, &["-n"]),
            "uv" if words.get(after).and_then(Word::text).as_deref() == Some("run") => {
                skip_options(words, after.saturating_add(1), &[])
            }
            other if SKIPPED.contains(&other) => after,
            _ => return at,
        };
    }
}

/// The place after a declaration: it names variables, with a value or without, and runs no command, so no word of it
/// names one. The assignments in it are given to the scope when `record` is set.
fn declared(words: &[Word], from: usize, scope: &mut Scope<'_>, record: bool) -> usize {
    for word in words.iter().skip(from) {
        if let (true, Some((name, value))) = (record, word.assignment()) {
            let known = scope.expand(&value);
            scope.assign(&name, known);
        }
    }
    words.len()
}

/// Skips the options that start at `at`; those in `with_value` take the word after them as their value.
fn skip_options(words: &[Word], mut at: usize, with_value: &[&str]) -> usize {
    while let Some(text) = words.get(at).and_then(Word::text) {
        if !text.starts_with('-') || text == "-" {
            break;
        }
        at = at.saturating_add(if with_value.contains(&text.as_str()) {
            2
        } else {
            1
        });
    }
    at
}
