//! The tools that `kioku setup` leaves as they were, because their plan has a problem that is seen before anything is
//! written: the run goes on with the others, and the line of each of them says why.

use crate::admin_install::Planned;
use crate::hookup_opencode::{UNKNOWN_VERSION_STOP, UNSUPPORTED_VERSION_STOP};
use crate::install_file::Verdict;

/// A tool that the run leaves as it was.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Left {
    /// An earlier run had connected it, and what it wrote is still there.
    pub(crate) connected: bool,
    /// What its line says after its name.
    pub(crate) said: &'static str,
}

/// What stops a tool.
#[derive(Clone, Copy)]
enum Problem {
    /// A file has a form that Kioku does not read.
    Form,
    /// A file cannot be written.
    Locked,
    /// A file has a setting of Kioku that this setup did not put there.
    Taken,
    /// The program that adds the server of Kioku is not on the computer.
    NoProgram,
    /// The version of `OpenCode` could not be read.
    VersionUnknown,
    /// `OpenCode` answered a major version outside 1.x and 2.x.
    VersionUnsupported,
}

/// The causes of the verdicts that come from the disk, not from what a file says.
const LOCKED: [&str; 5] = [
    "cannot be written",
    "cannot be read",
    "cannot be looked at",
    "is a folder, not a file",
    "is a link that leads nowhere",
];

fn problem_of(platform: &Planned) -> Option<Problem> {
    let in_file = platform
        .files
        .iter()
        .find_map(|(_, judged)| match &judged.verdict {
            Verdict::Refused(cause) if LOCKED.contains(&cause.as_str()) => Some(Problem::Locked),
            Verdict::Refused(_) => Some(Problem::Taken),
            Verdict::Manual(cause) if cause == UNKNOWN_VERSION_STOP => {
                Some(Problem::VersionUnknown)
            }
            Verdict::Manual(cause) if cause == UNSUPPORTED_VERSION_STOP => {
                Some(Problem::VersionUnsupported)
            }
            Verdict::Manual(_) => Some(Problem::Form),
            _ => None,
        });
    let command = platform.command.as_ref().and_then(|server| {
        if server.taken {
            Some(Problem::Taken)
        } else if !server.added && server.program.is_none() {
            Some(Problem::NoProgram)
        } else {
            None
        }
    });
    in_file.or(command)
}

/// Whether the run leaves a tool as it was, and what its line says. `had` is whether an earlier run had connected it.
pub(crate) fn left_of(platform: &Planned, had: bool) -> Option<Left> {
    let said = match (problem_of(platform)?, had) {
        (Problem::Form, true) => {
            "connected. Its settings have a form Kioku does not understand, so Kioku left them as they are."
        }
        (Problem::Form, false) => {
            "not connected. Its settings have a form Kioku does not understand, so they were left as they were."
        }
        (Problem::Locked, true) => {
            "connected. Its settings cannot be written, so Kioku left them as they are."
        }
        (Problem::Locked, false) => {
            "not connected. Its settings cannot be written, so they were left as they were."
        }
        (Problem::Taken, true) => {
            "connected. You changed one of its Kioku settings by hand, so Kioku left it as it is."
        }
        (Problem::Taken, false) => {
            "not connected. Its settings already have a Kioku that kioku setup did not put there, so they were left as they were."
        }
        (Problem::NoProgram, true) => {
            "connected. Its program was not found on this computer, so Kioku left it as it is."
        }
        (Problem::NoProgram, false) => {
            "not connected. Its program was not found on this computer, so its settings were left as they were."
        }
        (Problem::VersionUnknown, true) => {
            "connected. Kioku could not tell which version of OpenCode this is, so Kioku left it as it is."
        }
        (Problem::VersionUnknown, false) => {
            "not connected. Kioku could not tell which version of OpenCode this is, so its settings were left as they were."
        }
        (Problem::VersionUnsupported, true) => {
            "connected. Kioku does not know this version of OpenCode, so Kioku left it as it is."
        }
        (Problem::VersionUnsupported, false) => {
            "not connected. Kioku does not know this version of OpenCode, so its settings were left as they were."
        }
    };
    Some(Left {
        connected: had,
        said,
    })
}
