//! The tools that `kioku setup` leaves as they were, because their plan has a problem that is seen before anything is
//! written: the run goes on with the others, and the line of each of them says why.

use crate::admin_hookup::builder;
use crate::admin_install::Planned;
use crate::hookup_opencode::{UNKNOWN_VERSION_STOP, UNSUPPORTED_VERSION_STOP};
use crate::install_file::{Verdict, shown};
use crate::install_house::DEFAULT_AGENT;

/// A tool that the run leaves as it was.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Left {
    /// An earlier run had connected it, and what it wrote is still there.
    pub(crate) connected: bool,
    /// What its line says after its name.
    pub(crate) said: String,
}

/// What stops a tool.
enum Problem {
    /// A file has a form that Kioku does not read.
    Form,
    /// A file cannot be written, with its shown path and the disk cause.
    Locked { path: String, cause: String },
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
        .find_map(|(target, judged)| match &judged.verdict {
            Verdict::Refused(cause) if LOCKED.contains(&cause.as_str()) => Some(Problem::Locked {
                path: shown(&target.path),
                cause: cause.clone(),
            }),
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

/// What the person can do when a tool's settings file is locked on disk.
fn locked_said(name: &str, path: &str, cause: &str, had: bool) -> String {
    let lead = if had {
        format!(
            "connected. Its settings cannot be written ({path}), so Kioku left them as they are."
        )
    } else {
        format!(
            "not connected. Its settings cannot be written ({path}), so they were left as they were."
        )
    };
    let fix = match cause {
        "is a link that leads nowhere" => format!("Fix or remove the broken link at {path}"),
        "is a folder, not a file" => format!("Move or remove the folder at {path}"),
        _ => format!("Make {path} writable"),
    };
    let manual = match (builder(name).is_some(), had) {
        (true, false) => {
            format!(
                "run kioku admin hookup {name} --agent {DEFAULT_AGENT} for the blocks to paste by hand"
            )
        }
        (true, true) => {
            format!("run kioku admin hookup {name} --agent {DEFAULT_AGENT} to update them by hand")
        }
        (false, false) => "run kioku setup --other for the lines to paste by hand".to_owned(),
        (false, true) => "run kioku setup --other to update them by hand".to_owned(),
    };
    format!("{lead} {fix} and run kioku setup again, or {manual}.")
}

/// Whether the run leaves a tool as it was, and what its line says. `had` is whether an earlier run had connected it.
pub(crate) fn left_of(platform: &Planned, had: bool) -> Option<Left> {
    let said = match (problem_of(platform)?, had) {
        (Problem::Form, true) => {
            "connected. Its settings have a form Kioku does not understand, so Kioku left them as they are.".to_owned()
        }
        (Problem::Form, false) => {
            "not connected. Its settings have a form Kioku does not understand, so they were left as they were.".to_owned()
        }
        (Problem::Locked { path, cause }, had) => locked_said(platform.name, &path, &cause, had),
        (Problem::Taken, true) => {
            "connected. You changed one of its Kioku settings by hand, so Kioku left it as it is.".to_owned()
        }
        (Problem::Taken, false) => {
            "not connected. Its settings already have a Kioku that kioku setup did not put there, so they were left as they were.".to_owned()
        }
        (Problem::NoProgram, true) => {
            "connected. Its program was not found on this computer, so Kioku left it as it is.".to_owned()
        }
        (Problem::NoProgram, false) => {
            "not connected. Its program was not found on this computer, so its settings were left as they were.".to_owned()
        }
        (Problem::VersionUnknown, true) => {
            "connected. Kioku could not tell which version of OpenCode this is, so Kioku left it as it is.".to_owned()
        }
        (Problem::VersionUnknown, false) => {
            "not connected. Kioku could not tell which version of OpenCode this is, so its settings were left as they were.".to_owned()
        }
        (Problem::VersionUnsupported, true) => {
            "connected. Kioku does not know this version of OpenCode, so Kioku left it as it is.".to_owned()
        }
        (Problem::VersionUnsupported, false) => {
            "not connected. Kioku does not know this version of OpenCode, so its settings were left as they were.".to_owned()
        }
    };
    Some(Left {
        connected: had,
        said,
    })
}

#[cfg(test)]
mod tests {
    use super::locked_said;

    #[test]
    fn locked_said_gives_hookup_for_hook_tools_and_other_for_rest() {
        let claude = locked_said(
            "claude-code",
            "/u/.claude/settings.json",
            "cannot be written",
            false,
        );
        assert_eq!(
            claude,
            "not connected. Its settings cannot be written (/u/.claude/settings.json), so they were left as they were. Make /u/.claude/settings.json writable and run kioku setup again, or run kioku admin hookup claude-code --agent assistant for the blocks to paste by hand."
        );
        let cursor = locked_said("cursor", "/u/.cursor/mcp.json", "cannot be written", false);
        assert_eq!(
            cursor,
            "not connected. Its settings cannot be written (/u/.cursor/mcp.json), so they were left as they were. Make /u/.cursor/mcp.json writable and run kioku setup again, or run kioku setup --other for the lines to paste by hand."
        );
        let link = locked_said(
            "cursor",
            "/u/.cursor/mcp.json",
            "is a link that leads nowhere",
            false,
        );
        assert!(
            link.contains("Fix or remove the broken link at /u/.cursor/mcp.json"),
            "{link}"
        );
        let dir = locked_said(
            "opencode",
            "/u/.config/opencode/opencode.json",
            "is a folder, not a file",
            true,
        );
        assert!(
            dir.starts_with("connected.")
                && dir.contains("Move or remove the folder at /u/.config/opencode/opencode.json")
                && dir.contains(
                    "kioku admin hookup opencode --agent assistant to update them by hand"
                ),
            "{dir}"
        );
    }
}
