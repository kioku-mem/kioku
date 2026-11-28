//! The done-when of a task: what it may hold.

use crate::error::{Error, Result};

/// The most letters in the done-when of a task: a sentence, so that
/// showing a task stays of fixed size.
pub const MAX_ROD_LETTERS: usize = 300;

fn check(what: &str, text: &str, how: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::Usage(format!("{what} cannot be blank; {how}")));
    }
    if text.chars().count() > MAX_ROD_LETTERS || text.contains('\0') {
        return Err(Error::Usage(format!(
            "{what} has at most {MAX_ROD_LETTERS} letters and no NUL character; keep the long text in a file or a memory and name it here"
        )));
    }
    Ok(())
}

/// The refusal for a done-when that is blank, too long or holds a NUL character.
pub(crate) fn check_done_when(text: &str) -> Result<()> {
    check(
        "the done-when (--done-when)",
        text,
        "say in one sentence when the task is done",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_or_long_text_is_refused_and_a_sentence_is_not() {
        assert!(check_done_when("The gate swings free").is_ok());
        assert!(check_done_when("   ").is_err());
        assert!(check_done_when(&"a".repeat(MAX_ROD_LETTERS)).is_ok());
        assert!(check_done_when(&"a".repeat(MAX_ROD_LETTERS + 1)).is_err());
        assert!(check_done_when("with\0nul").is_err());
    }
}
