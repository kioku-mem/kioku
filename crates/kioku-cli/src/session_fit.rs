//! The text of a note of a session that does not fit: the refusal says how many letters it has and the most that fit,
//! and gives the command again with the text cut at its last whole word that fits, ready to run.

use crate::failure::Failure;
use crate::nucleus::{self, MOST_TEXT_LETTERS};

/// Puts a text in single quotes for the shell, whatever it holds.
pub(crate) fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The longest start of `text` that fits and ends at a whole word; the first letters that fit when no word ends there.
fn cut(text: &str) -> &str {
    let end = text
        .char_indices()
        .nth(MOST_TEXT_LETTERS)
        .map_or(text.len(), |(at, _)| at);
    let Some((head, rest)) = text.split_at_checked(end) else {
        return text;
    };
    if rest.starts_with(char::is_whitespace) {
        return head.trim_end();
    }
    match head.rfind(char::is_whitespace) {
        Some(at) => head.get(..at).unwrap_or(head).trim_end(),
        None => head,
    }
}

/// The text of a line of the notes. `words` is the command up to the text and `tail` what follows it, so that a text
/// that does not fit comes back as the same command with the text cut.
///
/// # Errors
/// Returns a usage failure when the text is blank, has a line break or does not fit.
pub(crate) fn text(given: &str, words: &str, tail: &str) -> Result<String, Failure> {
    let trimmed = given.trim();
    let letters = trimmed.chars().count();
    if letters <= MOST_TEXT_LETTERS || trimmed.contains(['\n', '\r']) {
        return nucleus::text(given);
    }
    Err(Failure::usage(format!(
        "the text does not fit ({letters} letters, {MOST_TEXT_LETTERS} at most): say it shorter, or run it again cut at its last whole word that fits:\nkioku {words} {}{tail}",
        quoted(cut(trimmed))
    )))
}
