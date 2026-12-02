//! The most letters that a phrase of a cable or of a retirement has, looked at before the order is resolved: a phrase that is too
//! long is badly written whatever else the order does, so it is told before any thing, alias or cable is looked for.

use crate::error::{Error, Result};
use crate::map_cable::MemoryText;
use crate::map_cable_text::{CableSpec, MAX_PHRASE_LETTERS, RetireSpec, split_phrases};
use rusqlite::Connection;

/// The word for the first phrase or the second phrase of `rest` when it has more than the most letters. A text that is not in the
/// memory is not looked at here: it is refused later as one that is not in the memory.
fn too_long(rest: &str, memory: &str) -> Option<&'static str> {
    let (first, second) = split_phrases(rest, memory).ok()?;
    if first.chars().count() > MAX_PHRASE_LETTERS {
        Some("phrase")
    } else if second
        .as_ref()
        .is_some_and(|text| text.chars().count() > MAX_PHRASE_LETTERS)
    {
        Some("second phrase")
    } else {
        None
    }
}

/// Refuses as badly written the first phrase or second phrase of the cables and of the retirements that has more than the most
/// letters.
///
/// # Errors
/// Returns a usage error that names the phrase or the second phrase, what it belongs to and the most letters, and an error when the
/// memory cannot be read.
pub(crate) fn check_phrases(
    conn: &Connection,
    memory: i64,
    (cables, retires): (&[CableSpec], &[RetireSpec]),
) -> Result<()> {
    if cables.is_empty() && retires.is_empty() {
        return Ok(());
    }
    let text = MemoryText::read(conn, memory)?.text;
    let cable_texts = cables.iter().map(|spec| (spec.phrases.as_str(), "a cable"));
    let retire_texts = retires
        .iter()
        .filter_map(|spec| spec.phrases.as_deref())
        .map(|rest| (rest, "a retirement"));
    for (rest, of) in cable_texts.chain(retire_texts) {
        if let Some(which) = too_long(rest, &text) {
            return Err(Error::Usage(format!(
                "the {which} of {of} has at most {MAX_PHRASE_LETTERS} letters"
            )));
        }
    }
    Ok(())
}
