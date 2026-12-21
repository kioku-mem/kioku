//! The global keys of the sync: a key is worked out from what a row says, so two nodes that hold the same row give it the
//! same key without asking each other, and two houses that began as copies of one never give one key to two rows.

use sha2::{Digest, Sha256};
use std::fmt::Write as _;

/// How many hexadecimal digits a key has.
const KEY_DIGITS: usize = 32;

/// The SHA-256 of a text, in lowercase hexadecimal.
pub(crate) fn digest(text: &str) -> String {
    let hash = Sha256::digest(text.as_bytes());
    let raw: &[u8] = hash.as_ref();
    let mut out = String::with_capacity(raw.len().saturating_mul(2));
    for byte in raw {
        write!(out, "{byte:02x}").ok();
    }
    out
}

/// The key of a row of this kind that says `text`.
pub(crate) fn key(kind: &str, text: &str) -> String {
    let mut out = digest(&format!("{kind}\n{text}"));
    out.truncate(KEY_DIGITS);
    out
}

/// Whether a text is only lowercase hexadecimal digits, `digits` of them.
pub(crate) fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether a text has the form of a key, which is also the form of the id of a node.
pub(crate) fn is_key(text: &str) -> bool {
    is_hex(text, KEY_DIGITS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_depends_on_the_kind_and_the_text_and_on_nothing_else() {
        assert_eq!(key("note", "a"), key("note", "a"));
        assert_ne!(key("note", "a"), key("step", "a"));
        assert_ne!(key("note", "a"), key("note", "b"));
        assert!(is_key(&key("note", "a")));
    }

    #[test]
    fn a_key_is_32_lowercase_digits() {
        assert!(!is_key("abc"));
        assert!(!is_key(&"A".repeat(32)));
        assert!(!is_key(&"g".repeat(32)));
        assert!(is_key(&"0f".repeat(16)));
    }
}
