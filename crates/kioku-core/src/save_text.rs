//! The text of a memory that is saved: a title and a body that are not empty, not too long and without a NUL character.

use crate::error::{Error, Result};
use crate::memory::{MAX_BODY_BYTES, MAX_TITLE_BYTES};

/// Checks the title and the body of a memory.
///
/// # Errors
/// Returns `Usage` when one is empty, too long or holds a NUL character.
pub(crate) fn check_text(title: &str, body: &str) -> Result<()> {
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err(Error::Usage(
            "a memory needs a title and a body that are not empty".to_owned(),
        ));
    }
    if title.len() > MAX_TITLE_BYTES || body.len() > MAX_BODY_BYTES {
        return Err(Error::Usage(format!(
            "the text is too long: a title has at most {MAX_TITLE_BYTES} bytes and a body {MAX_BODY_BYTES}"
        )));
    }
    if title.contains('\0') || body.contains('\0') {
        return Err(Error::Usage(
            "the text cannot hold a NUL character".to_owned(),
        ));
    }
    Ok(())
}
