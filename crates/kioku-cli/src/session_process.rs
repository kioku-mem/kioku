//! The pointer from a process to a session. The hook of the start of a session of Claude Code leaves, in the house, one
//! file for the process that launched it, with the session of its input; a command launched by the same process and
//! with no session of its own reads it. The process is the first one above the command that is not a shell, and a
//! pointer counts only while a process with that number and that start time is alive. On Linux the process table comes
//! from `/proc`; on macOS it comes from `/bin/ps`; on other systems (Windows), nothing is written and nothing is read.

#[cfg(any(target_os = "macos", test))]
mod ps;

use crate::nucleus_disk::Folder;
use kioku_core::platform::CreateMode;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;

/// The environment variable in which Claude Code gives its session to the processes it launches.
pub(crate) const CLAUDE_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const POINTERS: &str = "process";
const HEADER: &str = "kioku-pointer 1";
/// How many processes up the search for the launcher goes.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
const MOST_HOPS: usize = 8;
/// The names of the shells that stand between a platform and the command it runs.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
const SHELLS: [&str; 11] = [
    "sh", "bash", "dash", "zsh", "ksh", "mksh", "ash", "fish", "busybox", "csh", "tcsh",
];

/// A running process: its number and its start stamp (ticks since boot on Linux, UTC `lstart` on macOS).
#[derive(Clone, Debug, Eq, PartialEq)]
struct Process {
    pid: u32,
    start: String,
}

/// Whether `comm` names one of the shells in `SHELLS` (ignoring any leading path or login `-`).
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn is_shell_name(comm: &str) -> bool {
    let base = comm.rsplit('/').next().unwrap_or(comm);
    let plain = base.strip_prefix('-').unwrap_or(base);
    SHELLS.contains(&plain)
}

/// The parent and the start time of a process, from `/proc/<pid>/stat`.
#[cfg(target_os = "linux")]
fn stat_proc(pid: u32) -> Option<(u32, String)> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let parent = fields.get(1)?.parse().ok()?;
    let start: u64 = fields.get(19)?.parse().ok()?;
    Some((parent, start.to_string()))
}

#[cfg(target_os = "linux")]
fn is_shell_proc(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .is_ok_and(|name| is_shell_name(name.trim_end_matches('\n')))
}

/// A view of the running processes for one `pointed` or `leave` call.
#[cfg(target_os = "macos")]
struct Snapshot(std::collections::HashMap<u32, ps::PsEntry>);

#[cfg(not(target_os = "macos"))]
struct Snapshot;

#[cfg(target_os = "linux")]
impl Snapshot {
    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches macOS and Windows where taking a snapshot may return None"
    )]
    fn take() -> Option<Self> {
        Some(Self)
    }

    #[expect(
        clippy::unused_self,
        reason = "matches the macOS snapshot which holds the parsed ps table"
    )]
    fn launcher(&self) -> Option<Process> {
        let mut pid = std::os::unix::process::parent_id();
        for _ in 0..MOST_HOPS {
            let (parent, start) = stat_proc(pid)?;
            if !is_shell_proc(pid) {
                return Some(Process { pid, start });
            }
            if parent == 0 || parent == pid {
                return None;
            }
            pid = parent;
        }
        None
    }

    #[expect(
        clippy::unused_self,
        reason = "matches the macOS snapshot which holds the parsed ps table"
    )]
    fn is_alive(&self, process: &Process) -> bool {
        stat_proc(process.pid).is_some_and(|(_, start)| start == process.start)
    }
}

#[cfg(target_os = "macos")]
impl Snapshot {
    fn take() -> Option<Self> {
        ps::snapshot().map(Self)
    }

    fn launcher(&self) -> Option<Process> {
        ps::launcher_in(&self.0, std::os::unix::process::parent_id())
    }

    fn is_alive(&self, process: &Process) -> bool {
        ps::is_alive_in(&self.0, process)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
impl Snapshot {
    fn take() -> Option<Self> {
        None
    }

    #[expect(clippy::unused_self, reason = "matches Linux and macOS")]
    fn launcher(&self) -> Option<Process> {
        None
    }

    #[expect(clippy::unused_self, reason = "matches Linux and macOS")]
    fn is_alive(&self, _process: &Process) -> bool {
        false
    }
}

fn pointers(folder: &Folder) -> PathBuf {
    folder.dir.join(POINTERS)
}

/// The process start stamp and the session a pointer file holds, when it was made by `leave`.
fn decode(text: &str) -> Option<(String, String)> {
    let mut lines = text.split_terminator('\n');
    if lines.next()? != HEADER {
        return None;
    }
    let start = lines.next()?;
    if start.is_empty() || start.bytes().any(|byte| byte.is_ascii_control()) {
        return None;
    }
    let session = lines.next()?.to_owned();
    let sound = lines.next().is_none() && kioku_core::task_session::is_session(&session);
    sound.then_some((start.to_owned(), session))
}

/// The session that the launcher of this process points to; `None` when there is no pointer, it is damaged or it was
/// left by another process that had the same number.
pub(crate) fn pointed(folder: &Folder) -> Option<String> {
    let snapshot = Snapshot::take()?;
    let process = snapshot.launcher()?;
    let text = fs::read_to_string(pointers(folder).join(process.pid.to_string())).ok()?;
    let (start, session) = decode(&text)?;
    (start == process.start).then_some(session)
}

/// Leaves the pointer from the launcher of this process to `session`, and takes away the pointers of processes that are
/// no longer alive.
///
/// # Errors
/// Returns the error of the system when the folder or the file cannot be written.
pub(crate) fn leave(folder: &Folder, session: &str) -> io::Result<()> {
    let Some(snapshot) = Snapshot::take() else {
        return Ok(());
    };
    let Some(process) = snapshot.launcher() else {
        return Ok(());
    };
    let dir = pointers(folder);
    folder.make_dir()?;
    match fs::DirBuilder::new().create(&dir) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    for entry in fs::read_dir(&dir)?.flatten() {
        let name = entry.file_name();
        let held = name.to_str().and_then(|pid| pid.parse::<u32>().ok());
        let alive = held.is_some_and(|pid| {
            fs::read_to_string(entry.path())
                .ok()
                .and_then(|text| decode(&text))
                .is_some_and(|(start, _)| snapshot.is_alive(&Process { pid, start }))
        });
        if !alive {
            fs::remove_file(entry.path()).ok();
        }
    }
    let temporary = dir.join(format!(".{}.tmp", process.pid));
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .create_mode(0o600)
        .open(&temporary)?;
    file.write_all(format!("{HEADER}\n{}\n{session}\n", process.start).as_bytes())?;
    fs::rename(&temporary, dir.join(process.pid.to_string()))
}

/// Whether `text` has the shape of a session id of Claude Code: 32 hexadecimal digits in groups of 8, 4, 4, 4 and 12,
/// joined by `-`.
fn is_claude_id(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.iter().map(|group| group.len()).eq([8, 4, 4, 4, 12])
        && groups
            .iter()
            .all(|group| group.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The session that Claude Code gives a command that has none of its own: the pointer of the process that launched
/// it and, without one, `CLAUDE_CODE_SESSION_ID` when it has the shape of a session id.
pub(crate) fn of_claude_code() -> Option<String> {
    let pointer = crate::session::locate_home()
        .ok()
        .and_then(|home| Folder::of(&home).ok())
        .and_then(|folder| pointed(&folder));
    pointer.or_else(|| {
        std::env::var(CLAUDE_VAR)
            .ok()
            .filter(|text| is_claude_id(text))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MACOS_PS: &str = "\
    1     0 Thu Dec 18 09:00:00 2026 /sbin/launchd
  200     1 Thu Dec 18 20:10:00 2026 /Applications/Google Antigravity.app/Contents/MacOS/Antigravity
  201   200 Thu Dec  8 20:15:03 2026 /bin/zsh
  202   201 Thu Dec 18 20:15:04 2026 -sh
  203   202 Thu Dec 18 20:15:05 2026 /usr/local/bin/kioku
  300     1 Thu Dec 18 20:20:00 2026 /bin/bash
";

    // parses macOS `/bin/ps -A -o pid=,ppid=,lstart=,comm=` output, skips shell wrappers (including paths and login
    // dashes), handles spaces in comm and single-digit days in lstart, and detects dead or restarted processes.
    #[test]
    fn macos_ps_table_resolves_launcher_and_liveness() {
        let table = ps::parse_table(MACOS_PS);
        assert_eq!(table.len(), 6);
        assert_eq!(
            ps::launcher_in(&table, 202),
            Some(Process {
                pid: 200,
                start: "Thu Dec 18 20:10:00 2026".to_owned(),
            })
        );
        assert!(ps::is_alive_in(
            &table,
            &Process {
                pid: 200,
                start: "Thu Dec 18 20:10:00 2026".to_owned(),
            }
        ));
        assert!(!ps::is_alive_in(
            &table,
            &Process {
                pid: 200,
                start: "Thu Dec 18 20:10:01 2026".to_owned(),
            }
        ));
        assert!(!ps::is_alive_in(
            &table,
            &Process {
                pid: 9999,
                start: "Thu Dec 18 20:10:00 2026".to_owned(),
            }
        ));
        // A chain made only of shells reaches launchd (pid 1) and does not loop at pid 0.
        assert_eq!(
            ps::launcher_in(&table, 300),
            Some(Process {
                pid: 1,
                start: "Thu Dec 18 09:00:00 2026".to_owned(),
            })
        );
    }

    // pointer files accept both numeric Linux start ticks and macOS lstart timestamps, and reject malformed input.
    #[test]
    fn pointer_decode_accepts_linux_ticks_and_macos_lstart() {
        assert_eq!(
            decode("kioku-pointer 1\n123456\nses_abc\n"),
            Some(("123456".to_owned(), "ses_abc".to_owned()))
        );
        assert_eq!(
            decode("kioku-pointer 1\nThu Dec 18 20:10:00 2026\nses_abc\n"),
            Some(("Thu Dec 18 20:10:00 2026".to_owned(), "ses_abc".to_owned()))
        );
        assert_eq!(decode("kioku-pointer 1\n\nses_abc\n"), None);
        assert_eq!(decode("kioku-pointer 2\n123\nses_abc\n"), None);
        assert_eq!(decode("kioku-pointer 1\n123\nnot a session\n"), None);
    }
}
