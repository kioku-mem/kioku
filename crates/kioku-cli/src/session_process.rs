//! The pointer from a process to a session. The hook of the start of a session of Claude Code leaves, in the house, one
//! file for the process that launched it, with the session of its input; a command launched by the same process and
//! with no session of its own reads it. The process is the first one above the command that is not a shell, and a
//! pointer counts only while a process with that number and that start time is alive. Where the system has no
//! `/proc`, or gives no parent (Windows), nothing is written and nothing is read.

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
const MOST_HOPS: usize = 8;
/// The names of the shells that stand between a platform and the command it runs.
const SHELLS: [&str; 11] = [
    "sh", "bash", "dash", "zsh", "ksh", "mksh", "ash", "fish", "busybox", "csh", "tcsh",
];

/// A running process: its number and its start time, in ticks since the system started.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Process {
    pid: u32,
    start: u64,
}

/// The parent and the start time of a process, from `/proc/<pid>/stat`.
fn stat(pid: u32) -> Option<(u32, u64)> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, rest) = text.rsplit_once(')')?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let parent = fields.get(1)?.parse().ok()?;
    let start = fields.get(19)?.parse().ok()?;
    Some((parent, start))
}

fn is_shell(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .is_ok_and(|name| SHELLS.contains(&name.trim_end_matches('\n')))
}

/// The number of the process that started this one.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "it answers as the one of Windows, which has no parent to give"
)]
fn parent() -> Option<u32> {
    Some(std::os::unix::process::parent_id())
}

/// The number of the process that started this one: stable Rust does not give it on Windows.
#[cfg(not(unix))]
fn parent() -> Option<u32> {
    None
}

/// The process that launched this one: the first one above it that is not a shell.
fn launcher() -> Option<Process> {
    let mut pid = parent()?;
    for _ in 0..MOST_HOPS {
        let (parent, start) = stat(pid)?;
        if !is_shell(pid) {
            return Some(Process { pid, start });
        }
        pid = parent;
    }
    None
}

fn is_alive(process: Process) -> bool {
    stat(process.pid).is_some_and(|(_, start)| start == process.start)
}

fn pointers(folder: &Folder) -> PathBuf {
    folder.dir.join(POINTERS)
}

/// The process and the session a pointer file holds, when it was made by `leave`.
fn decode(text: &str) -> Option<(u64, String)> {
    let mut lines = text.split_terminator('\n');
    if lines.next()? != HEADER {
        return None;
    }
    let start = lines.next()?.parse().ok()?;
    let session = lines.next()?.to_owned();
    let sound = lines.next().is_none() && kioku_core::task_session::is_session(&session);
    sound.then_some((start, session))
}

/// The session that the launcher of this process points to; `None` when there is no pointer, it is damaged or it was
/// left by another process that had the same number.
pub(crate) fn pointed(folder: &Folder) -> Option<String> {
    let process = launcher()?;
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
    let Some(process) = launcher() else {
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
                .is_some_and(|(start, _)| is_alive(Process { pid, start }))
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
