//! What the hookup checks about the program it shows: which executable it is, that it and its folders can be trusted
//! and that its path can be written in a line of settings. The executable is the one that is running and not the first
//! one that a search path would find, so what is shown is what will be started.

use crate::failure::Failure;
use std::fmt::Write;
use std::path::{Path, PathBuf};

#[cfg(unix)]
mod owner;
#[cfg(not(unix))]
mod place;

#[cfg(unix)]
pub(crate) use owner::{check_trusted, process_owner};
#[cfg(not(unix))]
pub(crate) use place::check_trusted;

/// The name of the program for assistants, which has to be in the same folder as `kioku`.
const MCP_NAME: &str = "kioku-mcp";

/// What to do with a program that cannot be trusted.
#[cfg(unix)]
const TRUST_HINT: &str = "take the write permission of the group and of others away with chmod, or install the program in a folder that only you or root can write";
#[cfg(not(unix))]
const TRUST_HINT: &str =
    "install the program under the folder of the user (USERPROFILE) or under Program Files";

/// What the hookup and the installer say about the trust where they cannot check it all.
#[cfg(unix)]
const TRUST_NOTES: &[&str] = &[];
#[cfg(not(unix))]
const TRUST_NOTES: &[&str] = &[
    "on Windows the owner and the permissions of the program and of its folders are not checked: it is trusted because it is under the folder of the user (USERPROFILE) or under Program Files",
];

/// Text for a refusal that cannot hold a control byte or a letter outside ASCII, whatever the text was.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in kioku_core::render::escape_line(text).chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            write!(out, "\\u{{{:x}}}", u32::from(c)).ok();
        }
    }
    out
}

fn cannot(path: &Path, why: &str) -> Failure {
    Failure::refused(format!(
        "the executable cannot be hooked up: {} {why}\nhint: {TRUST_HINT}",
        plain(&path.display().to_string())
    ))
}

/// The notes about what the check of trust could not see on this system.
pub(crate) fn trust_notes() -> Vec<String> {
    TRUST_NOTES.iter().map(|note| (*note).to_owned()).collect()
}

/// The executable that is running, resolved: no link, no `.` and no `..`.
pub(crate) fn running_executable() -> Result<PathBuf, Failure> {
    std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|error| {
            Failure::refused(format!(
                "the executable cannot be hooked up: the path of the running program cannot be read: {}",
                plain(&error.to_string())
            ))
        })
}

/// The program for assistants that is in the same folder as the executable, resolved; `None` when there is none.
pub(crate) fn mcp_beside(exe: &Path) -> Result<Option<PathBuf>, Failure> {
    let beside = exe.with_file_name(MCP_NAME);
    match std::fs::canonicalize(&beside) {
        Ok(found) if found.is_file() => Ok(Some(found)),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(cannot(
            &beside,
            "cannot be looked at, so it is not known whether it is owned by you or root and not writable by other users",
        )),
    }
}

/// Whether every byte of a path can be written inside a text of JSON, a command with single quotes and a file of
/// JavaScript without any change.
fn is_plain_path(text: &str) -> bool {
    text.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'/' | b'+' | b'-'))
}

/// Why a path does not fit in a line of settings, and what to do.
#[cfg(unix)]
const NOT_PLAIN: &str = "it has characters outside A-Za-z0-9_./+-\nhint: move the program or the house to a path that only has letters, digits and the signs _ . / + -";
#[cfg(not(unix))]
const NOT_PLAIN: &str = "it is not on a disk with a letter, or it has characters outside A-Za-z0-9_.+-\\\nhint: move the program or the house to a path on a disk with a letter, with only letters, digits and the signs _ . + -";

/// The path as it is written in a line of settings, when every byte fits.
#[cfg(unix)]
fn settings_text(text: &str) -> Option<String> {
    is_plain_path(text).then(|| text.to_owned())
}

/// The path as it is written in a line of settings, when every byte fits. Only a path on a disk with a letter fits; the
/// long form `\\?\` that a resolved path has is taken away, and `\` is written `/`, which Windows reads as the same
/// path: so the text needs no escape in JSON, in a command or in JavaScript.
#[cfg(not(unix))]
fn settings_text(text: &str) -> Option<String> {
    let text = text
        .strip_prefix(r"\\?\")
        .unwrap_or(text)
        .replace('\\', "/");
    let rest = text
        .strip_prefix(|letter: char| letter.is_ascii_alphabetic())?
        .strip_prefix(":/")?;
    is_plain_path(rest).then_some(text)
}

/// The path as text for a line of settings; a refusal that says `what` when a byte does not fit.
pub(crate) fn line_text(what: &str, path: &Path) -> Result<String, Failure> {
    path.to_str().and_then(settings_text).ok_or_else(|| {
        Failure::refused(format!(
            "{what} cannot be written in a settings line: {NOT_PLAIN}"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // only letters, digits and _ . / + - fit in a line of settings.
    #[test]
    fn only_a_few_signs_fit_in_a_line_of_settings() {
        for good in ["/usr/bin/kioku", "/a_b/c.d/e+f-g/h9"] {
            assert!(is_plain_path(good), "{good}");
        }
        for bad in [
            "/with space/kioku",
            "/it's/kioku",
            "/a$b/kioku",
            "/a\"b",
            "/caf\u{e9}/kioku",
            "/a;b",
            "/a\nb",
            "/a\\b",
            "/a`b",
            "/a(b)",
            "/a*b",
            "/a~b",
            "/a=b",
            "/a:b",
            "/a,b",
            "/a%b",
        ] {
            assert!(!is_plain_path(bad), "{bad}");
        }
    }

    // a text that goes in a refusal has no byte outside ASCII and no control byte.
    #[test]
    fn a_text_in_a_refusal_is_plain() {
        let text = plain("a\nb\u{1b}[0m caf\u{e9} \\");
        assert!(text.bytes().all(|b| (0x20..0x7f).contains(&b)), "{text}");
        assert_eq!(text, "a\\nb\\u{1b}[0m caf\\u{e9} \\\\");
    }

    // on Windows a path on a disk with a letter is written with `/`, also when it comes in its long form; a path of a
    // server, one in the long form of a server and one with a space do not fit, and the text is the same path.
    #[cfg(not(unix))]
    #[test]
    fn a_path_of_windows_is_written_with_slashes() {
        assert_eq!(settings_text(r"C:\a\b").as_deref(), Some("C:/a/b"));
        assert_eq!(settings_text(r"\\?\C:\a").as_deref(), Some("C:/a"));
        for bad in [
            r"\\server\x",
            r"\\?\UNC\server\x",
            r"C:\with space\kioku.exe",
            r"a\b",
            "C:",
        ] {
            assert_eq!(settings_text(bad), None, "{bad}");
        }
        assert_eq!(Path::new("C:/a/b"), Path::new(r"C:\a\b"));
    }
}
