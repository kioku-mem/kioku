//! The checks of a package after `kioku admin install --yes` has written everything: each check of the platforms of the run
//! runs with its input, and one line says whether it passed, with what was wanted and what came out. Then each file of
//! settings that has entries of the package is read back from the disk, to see that each entry is where it has to be. A check
//! that fails leaves what was installed, so that it can be mended, and the run ends with its own status.

use crate::admin::say;
use crate::admin_install::Planned;
use crate::failure::{CHECKS, Failure};
use crate::hookup_trust::plain;
use crate::install_apply::apply;
use crate::install_checks::Check;
use crate::install_command::{LAST_LINES, TICK, end_of, lowered, said, stop};
use crate::install_file::{Verdict, Want, shown};
use crate::install_package::Package;
use crate::install_package_plan::{folder_of, pairs_of, settings_of, want_of};
use crate::install_requires_run::{Marks, shown as command_line, words_of};
use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Instant;

/// The variable that lowers the deadline of a check.
pub(crate) const DEADLINE_VAR: &str = "KIOKU_CHECK_DEADLINE";
/// The deadline of a check, in seconds.
const DEADLINE: u64 = 60;
/// The most of the output of a check that is kept, in bytes.
const KEPT: usize = 1_048_576;
/// The most of the output of a check that a line shows, in letters.
const SHOWN: usize = 300;

/// How a check ended.
enum Came {
    /// It ended by itself, with its status (none when a signal stopped it).
    Status(Option<i32>),
    /// It did not end within the deadline and was stopped.
    Late(u64),
    /// It could not be started, with why.
    NotStarted(String),
}

/// Runs the command with `input` on its input, and gives how it ended and what it wrote, on its output and on its errors.
fn run(words: &[String], input: &str, seconds: u64) -> (Came, Vec<u8>) {
    let Some((program, args)) = words.split_first() else {
        return (Came::NotStarted("it has no program".to_owned()), Vec::new());
    };
    let pipe =
        std::io::pipe().and_then(|(reader, writer)| Ok((reader, writer.try_clone()?, writer)));
    let (mut reader, errors, output) = match pipe {
        Ok(ends) => ends,
        Err(error) => return (Came::NotStarted(plain(&error.to_string())), Vec::new()),
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(output)
        .stderr(errors);
    let spawned = command.spawn();
    // The command holds the ends that write; without them gone, the reader would never see the end of the output.
    drop(command);
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => return (Came::NotStarted(plain(&error.to_string())), Vec::new()),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = input.as_bytes().to_vec();
        std::thread::spawn(move || stdin.write_all(&bytes).ok());
    }
    let (send, chunks) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buffer = vec![0_u8; 8192];
        while let Ok(count @ 1..) = reader.read(&mut buffer) {
            if send
                .send(buffer.get(..count).unwrap_or_default().to_vec())
                .is_err()
            {
                break;
            }
        }
    });
    let mut kept = Vec::new();
    let mut keep = |chunk: Vec<u8>| {
        let room = KEPT.saturating_sub(kept.len());
        kept.extend(chunk.into_iter().take(room));
    };
    let end = end_of(seconds);
    loop {
        match chunks.recv_timeout(TICK) {
            Ok(chunk) => keep(chunk),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(TICK),
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                while let Ok(chunk) = chunks.recv_timeout(LAST_LINES) {
                    keep(chunk);
                }
                return (Came::Status(status.code()), kept);
            }
            Ok(None) if Instant::now() < end => {}
            _ => {
                stop(&mut child);
                return (Came::Late(seconds), kept);
            }
        }
    }
}

/// What a check wrote, in a line: its letters as they are, cut after a few hundred.
fn output_line(text: &str) -> String {
    let trimmed = text.trim_end_matches(['\n', '\r']);
    if trimmed.is_empty() {
        return "nothing".to_owned();
    }
    let cut: String = trimmed.chars().take(SHOWN).collect();
    let mut line = said(&cut);
    if trimmed.chars().nth(SHOWN).is_some() {
        line.push_str(" ...");
    }
    line
}

/// Whether the check passed, and its line.
fn judged(check: &Check, came: &Came, output: &[u8]) -> (bool, String) {
    let mut wanted = format!("status {}", check.status);
    if let Some(part) = &check.contains {
        write!(wanted, ", with \"{}\"", said(part)).ok();
    }
    if let Some(part) = &check.lacks {
        write!(wanted, ", without \"{}\"", said(part)).ok();
    }
    let text = String::from_utf8_lossy(output);
    let has = |part: &Option<String>| part.as_ref().map(|part| text.contains(part.as_str()));
    let (passed, got) = match came {
        Came::Status(code) => (
            code.is_some_and(|code| i64::from(code) == check.status)
                && has(&check.contains) != Some(false)
                && has(&check.lacks) != Some(true),
            code.map_or_else(
                || "no status: a signal stopped it".to_owned(),
                |code| format!("status {code}"),
            ),
        ),
        Came::Late(seconds) => (
            false,
            format!("no status: it did not end in {seconds} seconds and was stopped"),
        ),
        Came::NotStarted(why) => (false, format!("no status: it could not be started: {why}")),
    };
    let verdict = if passed { "passed" } else { "failed" };
    let line = format!(
        "check {} | {verdict} | wanted {wanted} | got {got} | said {}\n",
        plain(&check.name),
        output_line(&text)
    );
    (passed, line)
}

/// Reads back each file of settings of the plan that has entries of the package, and says whether every entry is in place;
/// none when no file has one.
fn read_back(package: &Package, planned: &[Planned], marks: &Marks<'_>) -> Option<(bool, String)> {
    let (mut files, mut entries) = (0_usize, 0_usize);
    let mut missing: Vec<String> = Vec::new();
    for platform in planned {
        let dir = folder_of(platform.name, marks.folders);
        let pairs = pairs_of(package, dir);
        let wants: Vec<Want> = (package.settings.iter())
            .filter(|setting| setting.agent == platform.name)
            .map(|setting| want_of(setting, &package.name, &pairs).0)
            .collect();
        let found =
            (platform.files.iter()).find(|(target, _)| settings_of(platform.name, dir, target));
        let (Some((target, _)), false) = (found, wants.is_empty()) else {
            continue;
        };
        files = files.saturating_add(1);
        for want in &wants {
            let count = match want {
                Want::Keys { pairs, .. } => pairs.len(),
                Want::Items { items, .. } => items.len(),
                Want::Off { .. } => 0,
            };
            entries = entries.saturating_add(count);
        }
        let path = shown(&target.path);
        let bytes = std::fs::read(&target.path).unwrap_or_default();
        let mut root = match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(top)) => top,
            _ if bytes.is_empty() => Map::new(),
            _ => {
                missing.push(format!("{path} | is not a JSON object"));
                continue;
            }
        };
        match apply(&wants, &mut root) {
            Ok(added) if added.is_empty() => {}
            Ok(added) => missing.push(format!("{path} | lacks {}", added.join(", "))),
            Err(Verdict::Manual(cause) | Verdict::Refused(cause)) => {
                missing.push(format!("{path} | {cause}"));
            }
            Err(_) => missing.push(format!("{path} | cannot be read back")),
        }
    }
    if files == 0 {
        return None;
    }
    if missing.is_empty() {
        let line = format!(
            "read back | in place | {entries} entries of the package in {files} files of settings\n"
        );
        return Some((true, line));
    }
    Some((
        false,
        format!("read back | failed | {}\n", missing.join(" | ")),
    ))
}

/// The lines of the preview: each check that the run would run.
pub(crate) fn would(package: Option<&Package>, chosen: &[&str], marks: &Marks<'_>) -> String {
    let Some(package) = package else {
        return String::new();
    };
    let mut text = String::new();
    for check in package.checks.iter().filter(|check| check.taken(chosen)) {
        let words = words_of(&check.command, (package, marks), check.one_agent());
        writeln!(
            text,
            "check {} | would run {}",
            plain(&check.name),
            command_line(&words)
        )
        .ok();
    }
    text
}

/// Runs each check of the package for the platforms of the run, reads the settings back and says the count last.
///
/// # Errors
/// Returns the count as the last line, with its own status, when a check failed; and a failure to write the lines.
pub(crate) fn checked(
    package: Option<&Package>,
    (planned, chosen): (&[Planned], &[&str]),
    marks: &Marks<'_>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let Some(package) = package else {
        return Ok(());
    };
    let seconds = lowered(DEADLINE_VAR, DEADLINE);
    let (mut passed, mut failed) = (0_usize, 0_usize);
    let mut count = |ok: bool| {
        if ok {
            passed = passed.saturating_add(1);
        } else {
            failed = failed.saturating_add(1);
        }
    };
    for check in package.checks.iter().filter(|check| check.taken(chosen)) {
        let words = words_of(&check.command, (package, marks), check.one_agent());
        let (came, output) = run(&words, &check.input, seconds);
        let (ok, line) = judged(check, &came, &output);
        count(ok);
        say(out, &line)?;
    }
    if let Some((ok, line)) = read_back(package, planned, marks) {
        count(ok);
        say(out, &line)?;
    }
    if passed.saturating_add(failed) == 0 {
        return Ok(());
    }
    let last = format!("checks | passed {passed} | failed {failed}");
    if failed > 0 {
        return Err(Failure::answer(CHECKS, last));
    }
    say(out, &format!("{last}\n"))
}
