//! Where a memory came from: a number of the old store, or a copy made by adopting another agent's memory.

use crate::error::{Error, Result};

/// The prefix of an origin that names a memory of the old store.
const ENGRAM_PREFIX: &str = "engram:";
/// The most digits of an old-store number.
pub const MAX_ENGRAM_DIGITS: usize = 18;

fn digits_ok(digits: &str) -> bool {
    !digits.is_empty()
        && digits.len() <= MAX_ENGRAM_DIGITS
        && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// The origin a caller may give when saving: exactly `engram:` and 1 to 18 digits, in lower case.
///
/// # Errors
/// Returns a refusal that points at `kioku adopt` for any other form.
pub fn check_given(text: &str) -> Result<&str> {
    match text.strip_prefix(ENGRAM_PREFIX) {
        Some(digits) if digits_ok(digits) => Ok(text),
        _ => Err(Error::Refused(format!(
            "the origin '{}' is not allowed: use engram:<1 to {MAX_ENGRAM_DIGITS} digits>; to copy the memory of another agent use `kioku adopt <number>`",
            crate::render::escape_line(text)
        ))),
    }
}

/// The origin that a typed search names, when the whole search is one `engram:<number>` word. Capitals and
/// spaces around it do not matter.
#[must_use]
pub fn engram_query(typed: &str) -> Option<String> {
    let lower = typed.trim().to_lowercase();
    let digits = lower.strip_prefix(ENGRAM_PREFIX)?;
    digits_ok(digits).then(|| lower.clone())
}

/// The origin of a copy: the owner and the number of the memory that was copied.
#[must_use]
pub fn adopted(owner: &str, number: i64) -> String {
    format!("adopted:{owner}#{number}")
}

/// The most bytes in the source name of an imported origin.
pub const MAX_SOURCE_BYTES: usize = 32;
/// The most bytes in the external id part of an imported origin.
pub const MAX_IMPORT_ID_BYTES: usize = 128;

/// Whether `source` is a valid imported origin source name (1..=32 `[a-z0-9-]`, starting with `[a-z0-9]`, not `adopted`).
#[must_use]
pub fn import_source_ok(source: &str) -> bool {
    let Some(first) = source.as_bytes().first() else {
        return false;
    };
    source.len() <= MAX_SOURCE_BYTES
        && source != "adopted"
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && source
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether `id` is a valid external id part of an imported origin (1..=128 ASCII `[A-Za-z0-9._:/#-]`).
#[must_use]
pub fn import_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_IMPORT_ID_BYTES
        && id.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'#' | b'-')
        })
}

/// Checks an imported origin of the form `<source>:<id>`.
///
/// # Errors
/// Returns `Usage` when the source or the external id does not fit the rules.
pub fn check_imported(text: &str) -> Result<&str> {
    if let Some((source, id)) = text.split_once(':')
        && import_source_ok(source)
        && import_id_ok(id)
    {
        return Ok(text);
    }
    Err(Error::Usage(format!(
        "invalid import origin '{}': expected <source>:<id> with a lowercase source (1..={MAX_SOURCE_BYTES} chars, not 'adopted') and an ASCII id (1..={MAX_IMPORT_ID_BYTES} chars)",
        crate::render::escape_line(text)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_form_may_be_given() {
        assert!(check_given("engram:1").is_ok());
        assert!(check_given("engram:123456789012345678").is_ok());
        for bad in [
            "",
            "engram:",
            "ENGRAM:1",
            "engram: 1",
            "engram:12a",
            "engram:1234567890123456789",
            "adopted:ana#1",
            "engram:\u{663}",
        ] {
            assert!(check_given(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_search_names_an_origin_only_when_it_is_the_bare_form() {
        assert_eq!(engram_query("engram:5199").as_deref(), Some("engram:5199"));
        assert_eq!(
            engram_query("  ENGRAM:5199 ").as_deref(),
            Some("engram:5199")
        );
        for other in [
            "5199",
            "engram",
            "engram:",
            "engram:51a",
            "engram:1234567890123456789",
            "#5199",
        ] {
            assert_eq!(engram_query(other), None, "{other:?}");
        }
    }

    #[test]
    fn an_adopted_origin_names_the_owner_and_the_number() {
        assert_eq!(adopted("ana", 7), "adopted:ana#7");
    }
}
