//! The most letters that a phrase of a cable has, looked at before the order is resolved: a phrase that is too long is badly
//! written whatever else the order does, so it is told before any thing, alias or cable is looked for.

use crate::error::{Error, Result};
use crate::map_cable::MemoryText;
use crate::map_cable_text::{CableSpec, MAX_PHRASE_LETTERS, split_phrases};
use rusqlite::Connection;

/// Refuses as badly written the first phrase or second phrase of the cables that has more than the most letters. A phrase that
/// is not in the memory is not looked at here: it is refused later as one that is not in the memory.
///
/// # Errors
/// Returns a usage error that names the phrase or the second phrase and the most letters, and an error when the memory cannot be
/// read.
pub(crate) fn check_phrases(conn: &Connection, memory: i64, cables: &[CableSpec]) -> Result<()> {
    if cables.is_empty() {
        return Ok(());
    }
    let text = MemoryText::read(conn, memory)?.text;
    for spec in cables {
        let Ok((first, second)) = split_phrases(&spec.phrases, &text) else {
            continue;
        };
        let which = if first.chars().count() > MAX_PHRASE_LETTERS {
            "phrase"
        } else if second
            .as_ref()
            .is_some_and(|rest| rest.chars().count() > MAX_PHRASE_LETTERS)
        {
            "second phrase"
        } else {
            continue;
        };
        return Err(Error::Usage(format!(
            "the {which} of a cable has at most {MAX_PHRASE_LETTERS} letters"
        )));
    }
    Ok(())
}
