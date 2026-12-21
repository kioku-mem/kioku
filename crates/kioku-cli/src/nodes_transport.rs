//! Running a command of kioku in another machine, by ssh or by a command that is called as ssh is.

use crate::failure::Failure;
use crate::nodes_file;
use kioku_core::render::escape_line;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

/// How many of the last lines that the other side said about a failure are repeated.
const LINES_OF_FAILURE: usize = 5;
/// How much of what the other side says about a failure is read.
const MAX_FAILURE_BYTES: u64 = 64 * 1024;
/// The status of a shell that does not find the command.
const NOT_FOUND: i32 = 127;

/// How another machine is reached.
pub(crate) struct Way<'a> {
    /// The words of the command that reaches it.
    pub(crate) transport: &'a [String],
    /// The machine.
    pub(crate) remote: &'a str,
    /// How kioku is called there.
    pub(crate) program: &'a str,
}

impl Way<'_> {
    fn failed(&self, line: &str, status: std::process::ExitStatus, said: &str) -> Failure {
        let said: Vec<&str> = said
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let last = said.len().saturating_sub(LINES_OF_FAILURE);
        let mut message = format!(
            "`{}` failed at '{}' ({status})",
            escape_line(line),
            escape_line(self.remote)
        );
        for line in said.get(last..).unwrap_or_default() {
            message.push_str("\n  there: ");
            message.push_str(&escape_line(line));
        }
        if status.code() == Some(NOT_FOUND) {
            message.push_str(
                "\nhint: say how kioku is called there with --program, for example --program /usr/local/bin/kioku",
            );
        }
        Failure::refused(message)
    }

    /// Runs `kioku <words>` in the other machine, gives it `input` and returns what it printed.
    pub(crate) fn run(&self, words: &str, input: Option<&str>) -> Result<String, Failure> {
        let line = format!("{} {words}", self.program);
        let (first, rest) = self
            .transport
            .split_first()
            .ok_or_else(|| Failure::usage("--transport is a command and got none"))?;
        let mut child = Command::new(first)
            .args(rest)
            .arg(self.remote)
            .arg(&line)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                Failure::refused(format!(
                    "cannot start '{}' to reach '{}': {error}; say another command with --transport",
                    escape_line(first),
                    escape_line(self.remote)
                ))
            })?;
        let (stdin, stdout, stderr) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let (printed, said) = std::thread::scope(|scope| {
            // The three go at once, or a side that fills its pipe waits for the other one for ever.
            scope.spawn(move || {
                if let (Some(mut pipe), Some(text)) = (stdin, input) {
                    // A side that ends without reading all says why with its status.
                    pipe.write_all(text.as_bytes()).ok();
                }
            });
            let said = scope.spawn(move || {
                let mut bytes = Vec::new();
                if let Some(mut pipe) = stderr {
                    pipe.by_ref()
                        .take(MAX_FAILURE_BYTES)
                        .read_to_end(&mut bytes)
                        .ok();
                    std::io::copy(&mut pipe, &mut std::io::sink()).ok();
                }
                String::from_utf8_lossy(&bytes).into_owned()
            });
            let printed = stdout.map_or_else(
                || Ok(String::new()),
                |mut pipe| {
                    let read =
                        nodes_file::read(&mut pipe, &format!("'{}'", escape_line(self.remote)));
                    drop(pipe);
                    read
                },
            );
            (printed, said.join().unwrap_or_default())
        });
        let status = child.wait().map_err(|error| {
            Failure::refused(format!(
                "cannot know how '{}' ended: {error}",
                escape_line(first)
            ))
        })?;
        if !status.success() {
            return Err(self.failed(&line, status, &said));
        }
        printed
    }
}
