//! Telling an order of Kioku from other words: which orders move the ladder of tasks, and which take a task.

use super::words::Word;

/// The orders of Kioku that move the ladder.
pub(crate) const MOVING: [&str; 11] = [
    "save",
    "note",
    "open",
    "park",
    "close",
    "reopen",
    "edit",
    "move",
    "supersede",
    "adopt",
    "pin",
];

/// What an order of Kioku does to the ladder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Order {
    /// It is one of the eleven that move the ladder.
    Moves,
    /// It is `take`, which opens a new step and moves nothing.
    Takes,
    /// Any other: it reads, or does something else that does not count.
    Other,
}

/// What an order of Kioku does, by its first word.
pub(crate) fn classify(word: &str) -> Order {
    if MOVING.contains(&word) {
        Order::Moves
    } else if word == "take" {
        Order::Takes
    } else {
        Order::Other
    }
}

/// The last part of the path that a word names, when the word can be read. Splits on both `/` and `\`.
pub(super) fn base_name(word: &Word) -> Option<String> {
    let text = word.text()?;
    let trimmed = text.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return None;
    }
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
}

/// Whether `name` names the Kioku executable (`kioku`, or `kioku.exe` on Windows regardless of ASCII case).
pub(super) fn is_kioku(name: &str) -> bool {
    name == "kioku" || name.eq_ignore_ascii_case("kioku.exe")
}

/// The order of Kioku whose word is at `at`: a word whose last part is `kioku` (or `kioku.exe`), and the word right after it.
pub(super) fn order_at(words: &[Word], at: usize) -> Option<Order> {
    if !is_kioku(&base_name(words.get(at)?)?) {
        return None;
    }
    let next = words.get(at.saturating_add(1))?.text()?;
    Some(classify(&next))
}

/// The letters of a word that is a group of options (`-` and lowercase letters), when it is one.
fn option_letters(word: &Word) -> Option<String> {
    let text = word.text()?;
    let letters = text.strip_prefix('-')?;
    (!letters.is_empty() && letters.chars().all(|c| c.is_ascii_lowercase()))
        .then(|| letters.to_owned())
}

/// The string that `bash -c` or `sh -c` runs, when the word at `at` is one of them. The option is any group of
/// letters that holds a `c`. A shell with the option `n` (alone or in a group, before the string) only checks the
/// syntax and runs nothing, so it gives no string.
pub(super) fn shell_string(words: &[Word], at: usize) -> Option<String> {
    let name = base_name(words.get(at)?)?;
    if name != "bash" && name != "sh" {
        return None;
    }
    let rest = words.get(at.saturating_add(1)..)?;
    let flag = rest
        .iter()
        .position(|word| option_letters(word).is_some_and(|letters| letters.contains('c')))?;
    let checks_only = rest
        .iter()
        .take(flag.saturating_add(1))
        .any(|word| option_letters(word).is_some_and(|letters| letters.contains('n')));
    if checks_only {
        return None;
    }
    rest.get(flag.saturating_add(1))?.text()
}
