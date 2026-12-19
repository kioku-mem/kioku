//! Process table parsing from macOS `/bin/ps -A -o pid=,ppid=,lstart=,comm=` (with `LC_ALL=C` and `TZ=UTC`),
//! avoiding `unsafe` and `/proc`.

use super::{MOST_HOPS, Process, is_shell_name};
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};

/// One row of the macOS `/bin/ps` table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct PsEntry {
    parent: u32,
    start: String,
    comm: String,
}

fn take_token(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(end) => Some((trimmed.get(..end)?, trimmed.get(end..)?)),
        None => Some((trimmed, "")),
    }
}

/// Parses one line of `/bin/ps -A -o pid=,ppid=,lstart=,comm=` (with `LC_ALL=C` and `TZ=UTC`).
fn parse_ps_line(line: &str) -> Option<(u32, PsEntry)> {
    let (pid_text, rest) = take_token(line)?;
    let (parent_text, rest) = take_token(rest)?;
    let (dow, rest) = take_token(rest)?;
    let (mon, rest) = take_token(rest)?;
    let (day, rest) = take_token(rest)?;
    let (hms, rest) = take_token(rest)?;
    let (year, rest) = take_token(rest)?;
    let comm = rest.trim();
    if comm.is_empty()
        || !hms.contains(':')
        || year.len() != 4
        || !year.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let entry = PsEntry {
        parent: parent_text.parse().ok()?,
        start: format!("{dow} {mon} {day} {hms} {year}"),
        comm: comm.to_owned(),
    };
    Some((pid_text.parse().ok()?, entry))
}

pub(super) fn parse_table(text: &str) -> HashMap<u32, PsEntry> {
    text.lines().filter_map(parse_ps_line).collect()
}

pub(super) fn launcher_in(table: &HashMap<u32, PsEntry>, start_pid: u32) -> Option<Process> {
    let mut pid = start_pid;
    for _ in 0..MOST_HOPS {
        if pid == 0 {
            return None;
        }
        let entry = table.get(&pid)?;
        if !is_shell_name(&entry.comm) {
            return Some(Process {
                pid,
                start: entry.start.clone(),
            });
        }
        if entry.parent == 0 || entry.parent == pid {
            return None;
        }
        pid = entry.parent;
    }
    None
}

pub(super) fn is_alive_in(table: &HashMap<u32, PsEntry>, process: &Process) -> bool {
    table
        .get(&process.pid)
        .is_some_and(|entry| entry.start == process.start)
}

#[cfg(target_os = "macos")]
pub(super) fn snapshot() -> Option<HashMap<u32, PsEntry>> {
    let out = Command::new("/bin/ps")
        .args(["-A", "-o", "pid=,ppid=,lstart=,comm="])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let table = out
        .status
        .success()
        .then(|| parse_table(&String::from_utf8_lossy(&out.stdout)))?;
    (!table.is_empty()).then_some(table)
}
