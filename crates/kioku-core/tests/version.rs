//! Tests of the public version function.

#[test]
fn version_is_the_package_version() {
    assert_eq!(kioku_core::version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn version_has_three_numeric_parts() {
    let parts: Vec<&str> = kioku_core::version().split('.').collect();
    assert_eq!(parts.len(), 3);
    assert!(
        parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    );
}
