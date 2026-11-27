//! Core library of Kioku.

/// Returns the version of the package.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
