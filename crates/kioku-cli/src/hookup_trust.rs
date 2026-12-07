//! What the hookup checks about the program it shows: which executable it is, that it and its folders can be trusted
//! and that its path can be written in a line of settings. The executable is the one that is running and not the first
//! one that a search path would find, so what is shown is what will be started.

use crate::failure::Failure;
use std::fmt::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The name of the program for assistants, which has to be in the same folder as `kioku`.
const MCP_NAME: &str = "kioku-mcp";
/// The permission bits of the group and of everybody else that write.
const OTHERS_WRITE: u32 = 0o022;
/// The sticky bit of a folder.
const STICKY: u32 = 0o1000;
/// The bits of a mode that are permissions.
const MODE_BITS: u32 = 0o7777;
/// The user that owns what is trusted besides the one that runs the program.
const ROOT: u32 = 0;

/// Why something cannot be trusted.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Untrusted {
    /// It belongs to a user that is neither the one that runs the program nor root.
    NotOwned,
    /// The group or everybody else can write it.
    Writable,
}

/// Whether a file or a folder can be trusted: it belongs to `me` or to root and nobody else can write it. The one
/// exception is a folder of root with the sticky bit, which is how the folder for temporary files is made.
pub(crate) fn judge(is_dir: bool, owner: u32, mode: u32, me: u32) -> Result<(), Untrusted> {
    if owner != me && owner != ROOT {
        return Err(Untrusted::NotOwned);
    }
    let sticky_of_root = is_dir && owner == ROOT && mode & STICKY != 0;
    if mode & OTHERS_WRITE != 0 && !sticky_of_root {
        return Err(Untrusted::Writable);
    }
    Ok(())
}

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
        "the executable cannot be hooked up: {} {why}\nhint: take the write permission of the group and of others away with chmod, or install the program in a folder that only you or root can write",
        plain(&path.display().to_string())
    ))
}

/// The user that runs the program, which the folder `/proc/self` belongs to. Nothing else tells it safely: the
/// environment can be changed by whoever starts the program. A system without `/proc` (macOS) tells it by the owner of a
/// file that the program itself creates, new, in the folder for temporary files.
pub(crate) fn process_owner() -> Result<u32, Failure> {
    if let Ok(meta) = std::fs::metadata("/proc/self") {
        return Ok(meta.uid());
    }
    owner_of_a_new_file().ok_or_else(|| {
        Failure::refused(
            "the executable cannot be hooked up: the user that runs the program cannot be known here, because neither /proc/self nor a new file in the folder for temporary files can be read\nhint: run the hookup on a system that has /proc or a folder for temporary files that you can write",
        )
    })
}

/// The owner of a file that is created here and now, and taken away after: the user the program runs as. The file is
/// created only if nothing has that name, so a link or a file put there by another user is never what is looked at.
fn owner_of_a_new_file() -> Option<u32> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let path = std::env::temp_dir().join(format!("kioku-owner-{}-{stamp}", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .ok()?;
    let owner = file.metadata().ok().map(|meta| meta.uid());
    drop(file);
    std::fs::remove_file(&path).ok()?;
    owner
}

/// Checks a path and every folder above it, up to `/`: the first that cannot be trusted refuses.
fn check_chain(path: &Path, me: u32) -> Result<(), Failure> {
    let mut current = Some(path);
    while let Some(here) = current {
        let meta = std::fs::metadata(here).map_err(|_| {
            cannot(
                here,
                "cannot be looked at, so it is not known whether it is owned by you or root and not writable by other users",
            )
        })?;
        match judge(meta.is_dir(), meta.uid(), meta.mode() & MODE_BITS, me) {
            Ok(()) => {}
            Err(Untrusted::NotOwned) => return Err(cannot(here, "is not owned by you or root")),
            Err(Untrusted::Writable) => return Err(cannot(here, "is writable by other users")),
        }
        current = here.parent();
    }
    Ok(())
}

/// Checks that the executable, the program for assistants when there is one, and every folder above them can be
/// trusted. A path that is a link has been resolved before: what is looked at is where it leads.
pub(crate) fn check_trusted(exe: &Path, mcp: Option<&Path>) -> Result<(), Failure> {
    let me = process_owner()?;
    check_chain(exe, me)?;
    match mcp {
        Some(path) => check_chain(path, me),
        None => Ok(()),
    }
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

/// The path as text for a line of settings; a refusal that says `what` when a byte does not fit.
pub(crate) fn line_text(what: &str, path: &Path) -> Result<String, Failure> {
    match path.to_str() {
        Some(text) if is_plain_path(text) => Ok(text.to_owned()),
        _ => Err(Failure::refused(format!(
            "{what} cannot be written in a settings line: it has characters outside A-Za-z0-9_./+-\nhint: move the program or the house to a path that only has letters, digits and the signs _ . / + -"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: u32 = 1000;
    const OTHER: u32 = 1001;

    // a file or a folder of the user or of root that nobody else writes is trusted.
    #[test]
    fn what_is_of_the_user_or_root_and_not_written_by_others_is_trusted() {
        for owner in [ME, ROOT] {
            for mode in [0o755, 0o700, 0o644, 0o600, 0o555] {
                assert_eq!(judge(false, owner, mode, ME), Ok(()), "{owner} {mode:o}");
                assert_eq!(judge(true, owner, mode, ME), Ok(()), "{owner} {mode:o}");
            }
        }
    }

    // what belongs to another user is not trusted, whatever its mode.
    #[test]
    fn what_belongs_to_another_user_is_not_trusted() {
        for mode in [0o755, 0o700, 0o777, 0o1777] {
            for is_dir in [false, true] {
                assert_eq!(judge(is_dir, OTHER, mode, ME), Err(Untrusted::NotOwned));
            }
        }
    }

    // the write bit of the group and the one of everybody else are each enough to refuse, in a file and in a folder.
    #[test]
    fn the_write_bit_of_the_group_or_of_the_rest_is_refused() {
        for owner in [ME, ROOT] {
            for mode in [0o775, 0o757, 0o777, 0o664, 0o646, 0o666, 0o720, 0o702] {
                for is_dir in [false, true] {
                    let expected = if is_dir && owner == ROOT && mode & STICKY != 0 {
                        Ok(())
                    } else {
                        Err(Untrusted::Writable)
                    };
                    assert_eq!(judge(is_dir, owner, mode, ME), expected, "{mode:o}");
                }
            }
        }
    }

    // the sticky bit saves only a folder of root: the one of the user is refused, and so is a file of root.
    #[test]
    fn the_sticky_bit_saves_only_a_folder_of_root() {
        assert_eq!(judge(true, ROOT, 0o1777, ME), Ok(()));
        assert_eq!(judge(true, ME, 0o1777, ME), Err(Untrusted::Writable));
        assert_eq!(judge(false, ROOT, 0o1777, ME), Err(Untrusted::Writable));
        assert_eq!(judge(true, ROOT, 0o777, ME), Err(Untrusted::Writable));
        assert_eq!(judge(true, OTHER, 0o1777, ME), Err(Untrusted::NotOwned));
    }

    // the user of root is root also when the program runs as root.
    #[test]
    fn root_that_runs_the_program_trusts_only_itself() {
        assert_eq!(judge(false, ROOT, 0o755, ROOT), Ok(()));
        assert_eq!(judge(false, ME, 0o755, ROOT), Err(Untrusted::NotOwned));
    }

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

    // the one that runs the program is a real user, and what is in the folder for temporary files is looked at.
    #[test]
    fn a_path_is_looked_at_from_its_file_up_to_the_root() {
        let me = process_owner().expect("an owner");
        let dir = std::env::temp_dir().join(format!("kioku-trust-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("program");
        std::fs::write(&file, "").expect("a file");
        let mode = |bits: u32| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("mode");
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(bits)).expect("mode");
        };
        mode(0o755);
        assert!(check_chain(&file, me).is_ok());
        mode(0o775);
        let refused = check_chain(&file, me).expect_err("the group writes it");
        assert!(refused.message.contains("is writable by other users"));
        assert!(refused.message.contains(&file.display().to_string()));
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
