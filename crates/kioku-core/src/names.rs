//! Rules for the names that people choose: agents, drawers, aliases and drawer paths.

use crate::error::{Error, Result};

/// The most letters a name can have.
pub const NAME_MAX: usize = 64;

fn simple_name(text: &str, what: &str) -> Result<()> {
    let ok = !text.is_empty()
        && text.len() <= NAME_MAX
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(Error::Usage(format!(
            "invalid {what} '{}': use 1 to {NAME_MAX} lowercase letters, digits, '-' or '_', with no spaces and no leading '-'",
            text.escape_debug()
        )))
    }
}

/// Whether `text` is a job label: 1 to 64 lowercase letters, digits, `-` and `_`.
#[must_use]
pub fn is_job(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= NAME_MAX
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Checks the name of an agent.
///
/// # Errors
/// Returns a usage error when the name is not allowed.
pub fn check_agent(name: &str) -> Result<()> {
    simple_name(name, "agent name")
}

/// Checks the id or the alias of a drawer.
///
/// # Errors
/// Returns a usage error when the name is not allowed.
pub fn check_drawer(id: &str) -> Result<()> {
    simple_name(id, "drawer name")
}

/// Checks the path of a drawer: relative to the house, with no leading or trailing slash, no `.` or `..`
/// part and no doubled slash.
///
/// # Errors
/// Returns a usage error when the path is not clean.
pub fn check_path(path: &str) -> Result<()> {
    let clean = !path.is_empty()
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..");
    if clean {
        Ok(())
    } else {
        Err(Error::Usage(format!(
            "invalid drawer path '{}': it must be relative to the house, with no leading or trailing '/', no '.' or '..' parts and no doubled '/'",
            path.escape_debug()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_names_pass() {
        for name in ["a", "app", "my-app_2", "x9"] {
            assert!(check_drawer(name).is_ok(), "{name}");
            assert!(check_agent(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn bad_names_fail() {
        for name in ["", "App", "my app", "-x", "a/b", "caf\u{e9}", " a"] {
            assert!(check_drawer(name).is_err(), "{name:?}");
        }
        assert!(check_drawer(&"a".repeat(65)).is_err());
    }

    #[test]
    fn a_job_label_is_one_to_sixty_four_plain_characters() {
        for label in ["a", "night-run_2", "-x", "9", &"j".repeat(64)] {
            assert!(is_job(label), "{label}");
        }
        for label in ["", "Night", "a b", "a/b", "caf\u{e9}", &"j".repeat(65)] {
            assert!(!is_job(label), "{label}");
        }
    }

    #[test]
    fn clean_paths_pass() {
        for path in ["a", "a/b", "projects/app", "a.b/c"] {
            assert!(check_path(path).is_ok(), "{path}");
        }
    }

    #[test]
    fn unclean_paths_fail() {
        for path in [
            "", "/a", "a/", "a//b", "./a", "a/./b", "..", "../a", "a/../b", "a/..", ".", "a\\b",
            "a\nb",
        ] {
            assert!(check_path(path).is_err(), "{path:?}");
        }
    }
}
