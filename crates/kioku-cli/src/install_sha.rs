//! The SHA-256 of bytes and of values of JSON, as text in lower-case hexadecimal.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write;

/// The SHA-256 of `bytes`.
pub(crate) fn of_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let raw: &[u8] = digest.as_ref();
    let mut text = String::with_capacity(raw.len().saturating_mul(2));
    for byte in raw {
        write!(text, "{byte:02x}").ok();
    }
    text
}

/// The SHA-256 of the compact text of a value.
pub(crate) fn of_value(value: &Value) -> String {
    of_bytes(value.to_string().as_bytes())
}
