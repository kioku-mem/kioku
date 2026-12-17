//! What the hookup checks about the program it shows: which executable it is, that it and its folders can be trusted
//! and that its path can be written in a setting: whole where the setting holds it as a value, and between double quotes,
//! without a sign that a shell reads there, where it goes in a line of shell. The executable is the one that is running
//! and not the first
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

/// The text of a path of Windows as a line shows it: without the long form `\\?\` that a resolved path has, and with `/`
/// where it has `\`, which Windows reads as the same path. A line doubles every `\`.
fn slashed(text: &str) -> String {
    let short = match text.strip_prefix(r"\\?\") {
        Some(rest) => rest
            .strip_prefix(r"UNC\")
            .map_or_else(|| rest.to_owned(), |share| format!(r"\\{share}")),
        None => text.to_owned(),
    };
    short.replace('\\', "/")
}

/// The text of a path for a line that a person reads, before the line escapes it.
pub(crate) fn seen(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) { slashed(&text) } else { text }
}

fn cannot(path: &Path, why: &str) -> Failure {
    Failure::refused(format!(
        "the executable cannot be hooked up: {} {why}\nhint: {TRUST_HINT}",
        plain(&seen(path))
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
    // On Windows the file of a program ends in `.exe`.
    let beside = exe.with_file_name(format!("{MCP_NAME}{}", std::env::consts::EXE_SUFFIX));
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

/// What a shell reads inside double quotes: `sh` reads `"`, `$`, a backtick and `\`, and `cmd.exe` reads `"` and `%`.
const READ_IN_QUOTES: [char; 5] = ['"', '$', '`', '\\', '%'];

/// Why a path does not fit between double quotes in a line of settings, and what to do.
const NOT_QUOTED: &str = "it has a character that a shell reads inside double quotes: \" $ ` \\ % or a control character\nhint: move the program or the house to a path without those characters";

/// Why a path cannot be written in a setting at all, and what to do.
#[cfg(unix)]
const NOT_TEXT: &str =
    "it is not UTF-8 text\nhint: move the program or the house to a path whose name is UTF-8 text";
#[cfg(not(unix))]
const NOT_TEXT: &str = "it is not UTF-8 text on a disk with a letter\nhint: move the program or the house to a path on a disk with a letter";

/// The path as a setting writes it whole, as a value of JSON, a word of a list of arguments or a literal of JavaScript.
#[cfg(unix)]
fn whole_text(path: &Path) -> Option<String> {
    path.to_str().map(str::to_owned)
}

/// The path as a setting writes it whole. Only a path on a disk with a letter is written; the long form `\\?\` that a
/// resolved path has is taken away, and `\` is written `/`, which Windows reads as the same path.
#[cfg(not(unix))]
fn whole_text(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let text = text
        .strip_prefix(r"\\?\")
        .unwrap_or(text)
        .replace('\\', "/");
    text.strip_prefix(|letter: char| letter.is_ascii_alphabetic())?
        .strip_prefix(":/")?;
    Some(text)
}

/// Whether the text of a path, as `whole_text` writes it, goes between double quotes in a line of `sh` and of `cmd.exe`
/// as it is.
fn fits_in_quotes(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c.is_control() || READ_IN_QUOTES.contains(&c))
}

/// The path as text for a setting that holds it whole: the hooks of Claude Code, the plugin of `OpenCode` and every
/// block of the program for assistants. A refusal that says `what` when it is not text.
pub(crate) fn path_text(what: &str, path: &Path) -> Result<String, Failure> {
    whole_text(path).ok_or_else(|| {
        Failure::refused(format!("{what} cannot be written in a setting: {NOT_TEXT}"))
    })
}

/// The path between double quotes, for a line of shell; a refusal that says `what` when it has a character that the
/// shell would read there as something else.
pub(crate) fn quoted(what: &str, text: &str) -> Result<String, Failure> {
    if fits_in_quotes(text) {
        Ok(format!("\"{text}\""))
    } else {
        Err(Failure::refused(format!(
            "{what} cannot be written in a settings line: {NOT_QUOTED}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // between double quotes a path fits with a space, a quote or a letter outside ASCII, and not with what `sh` or
    // `cmd.exe` reads there.
    #[test]
    fn what_a_shell_reads_inside_double_quotes_does_not_fit() {
        for good in [
            "/usr/bin/kioku",
            "/a_b/c.d/e+f-g/h9",
            "/with space/kioku",
            "/it's/kioku",
            "/caf\u{e9}/kioku",
            "/a;b",
            "/a(b)",
            "/a*b",
            "/a~b",
            "/a=b",
            "C:/with space/kioku.exe",
        ] {
            assert!(fits_in_quotes(good), "{good}");
        }
        for bad in [
            "/a$b/kioku",
            "/a\"b",
            "/a\nb",
            "/a\\b",
            "/a`b",
            "/a%b",
            "/a\u{1b}b",
        ] {
            assert!(!fits_in_quotes(bad), "{bad}");
        }
        assert_eq!(
            quoted("x", "/with space/kioku").ok().as_deref(),
            Some("\"/with space/kioku\"")
        );
    }

    // a text that goes in a refusal has no byte outside ASCII and no control byte.
    #[test]
    fn a_text_in_a_refusal_is_plain() {
        let text = plain("a\nb\u{1b}[0m caf\u{e9} \\");
        assert!(text.bytes().all(|b| (0x20..0x7f).contains(&b)), "{text}");
        assert_eq!(text, "a\\nb\\u{1b}[0m caf\\u{e9} \\\\");
    }

    // a line shows a path of Windows with `/` and without its long form, on a disk and on a server; a path that has
    // no `\` stays as it is.
    #[test]
    fn a_line_shows_a_path_of_windows_with_slashes() {
        assert_eq!(slashed(r"C:\a\b.exe"), "C:/a/b.exe");
        assert_eq!(slashed(r"\\?\C:\a\b.exe"), "C:/a/b.exe");
        assert_eq!(slashed(r"\\server\x\b"), "//server/x/b");
        assert_eq!(slashed(r"\\?\UNC\server\x\b"), "//server/x/b");
        assert_eq!(slashed("C:/a/b"), "C:/a/b");
    }

    // on Windows a path on a disk with a letter is written with `/`, also when it comes in its long form; a path of a
    // server and one in the long form of a server are not written, one with a space is written whole and fits between
    // double quotes, and the text is the same path.
    #[cfg(not(unix))]
    #[test]
    fn a_path_of_windows_is_written_with_slashes() {
        let text = |path: &str| whole_text(Path::new(path));
        assert_eq!(text(r"C:\a\b").as_deref(), Some("C:/a/b"));
        assert_eq!(text(r"\\?\C:\a").as_deref(), Some("C:/a"));
        for bad in [r"\\server\x", r"\\?\UNC\server\x", r"a\b", "C:"] {
            assert_eq!(text(bad), None, "{bad}");
        }
        let spaced = text(r"C:\with space\kioku.exe").expect("written whole");
        assert_eq!(spaced, "C:/with space/kioku.exe");
        assert!(fits_in_quotes(&spaced));
        assert_eq!(Path::new("C:/a/b"), Path::new(r"C:\a\b"));
    }
}
