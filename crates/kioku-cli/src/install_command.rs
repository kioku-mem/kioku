//! Runs a command of a requirement of a package: a list of words, the first one the program, with no shell and nothing on its
//! input. A command that does not end within the deadline is stopped. The deadline is ten minutes; `KIOKU_REQUIRE_DEADLINE`
//! (whole seconds from 1 to 600, written with digits only) lowers it, and any other value of it is not read.

use crate::hookup_trust::plain;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The variable that lowers the deadline.
pub(crate) const DEADLINE_VAR: &str = "KIOKU_REQUIRE_DEADLINE";
/// The deadline, in seconds, when the variable does not lower it.
const DEADLINE: u64 = 600;
/// How long the program waits between two looks at a command that runs.
pub(crate) const TICK: Duration = Duration::from_millis(20);
/// How long the program waits for the last lines of a command that ended.
pub(crate) const LAST_LINES: Duration = Duration::from_millis(200);

/// How a command that puts a requirement ended.
pub(crate) enum Ended {
    /// It ended by itself, well or not.
    InTime,
    /// It did not end within the deadline and was stopped.
    Late,
    /// It could not be started, with why.
    NotStarted(String),
}

/// The seconds of the deadline.
pub(crate) fn deadline() -> u64 {
    lowered(DEADLINE_VAR, DEADLINE)
}

/// The seconds that the variable `var` says, whole seconds from 1 to `most` written with digits only, or `most`.
pub(crate) fn lowered(var: &str, most: u64) -> u64 {
    let given = std::env::var(var).ok();
    given
        .filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|text| text.parse::<u64>().ok())
        .filter(|seconds| (1..=most).contains(seconds))
        .unwrap_or(most)
}

/// What a command wrote, for a line: with its letters as they are, and with a control character, a line separator or a
/// change of direction written as an escape, so that it cannot act on a terminal or look like another line.
pub(crate) fn said(text: &str) -> String {
    kioku_core::render::escape_line(text)
}

/// The moment at which a command that starts now is stopped.
pub(crate) fn end_of(seconds: u64) -> Instant {
    let now = Instant::now();
    now.checked_add(Duration::from_secs(seconds)).unwrap_or(now)
}

fn command(words: &[String]) -> Option<Command> {
    let (program, args) = words.split_first()?;
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null());
    Some(command)
}

/// Stops a command that runs, and waits for it.
pub(crate) fn stop(child: &mut Child) {
    child.kill().ok();
    child.wait().ok();
}

/// Whether the command ends well within `seconds`. One that cannot be started, or that is stopped, does not. What it says is
/// not shown.
pub(crate) fn ends_well(words: &[String], seconds: u64) -> bool {
    let Some(mut command) = command(words) else {
        return false;
    };
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let end = end_of(seconds);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(TICK),
            _ => {
                stop(&mut child);
                return false;
            }
        }
    }
}

/// Runs the command, with each line that it writes, on its output or on its errors, shown in `out` as `  said | <line>` while
/// it runs, and says how it ended.
pub(crate) fn run_shown(words: &[String], seconds: u64, out: &mut dyn Write) -> Ended {
    let Some(mut command) = command(words) else {
        return Ended::NotStarted("it has no program".to_owned());
    };
    let pipe =
        std::io::pipe().and_then(|(reader, writer)| Ok((reader, writer.try_clone()?, writer)));
    let (reader, errors, output) = match pipe {
        Ok(ends) => ends,
        Err(error) => return Ended::NotStarted(plain(&error.to_string())),
    };
    command.stdout(output).stderr(errors);
    let spawned = command.spawn();
    // The command holds the ends that write; without them gone, the reader would never see the end of the output.
    drop(command);
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return Ended::NotStarted(plain(&error.to_string())),
    };
    let (send, lines) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        loop {
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) if send.send(line).is_err() => break,
                Ok(_) => {}
            }
        }
    });
    let mut show = |line: Vec<u8>| {
        let text = String::from_utf8_lossy(&line);
        writeln!(
            out,
            "  said | {}",
            said(text.trim_end_matches(['\n', '\r']))
        )
        .ok();
        out.flush().ok();
    };
    let end = end_of(seconds);
    loop {
        match lines.recv_timeout(TICK) {
            Ok(line) => show(line),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(TICK),
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            while let Ok(line) = lines.recv_timeout(LAST_LINES) {
                show(line);
            }
            return Ended::InTime;
        }
        if Instant::now() >= end {
            stop(&mut child);
            return Ended::Late;
        }
    }
}
