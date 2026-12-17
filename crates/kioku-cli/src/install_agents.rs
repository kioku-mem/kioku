//! The table of the tools that Kioku goes into: where each one keeps its program and its settings on each system, and how
//! the installer makes the plan of what it writes in them. `detect`, `install`, `sync` and `uninstall` read the tools from
//! here; no other list of them is written.

use crate::admin_hookup::{Setup, Shown};
use crate::failure::Failure;
use crate::install_plan::{Built, Folders, antigravity, claude, opencode};

/// How the plan of a tool is made: from what `hookup` shows for its agent and the folders of the settings.
pub(crate) type Plan = fn(&Shown, &Setup<'_>, &Folders) -> Result<Built, Failure>;

/// One tool on one system. Every relative path is under the home folder of the user.
pub(crate) struct Platform {
    pub(crate) name: &'static str,
    /// The file name of the program.
    pub(crate) program: &'static str,
    /// The places of the program besides `PATH`.
    pub(crate) default_programs: &'static [&'static str],
    /// The environment variable that moves the configuration folder, when the tool has one.
    pub(crate) config_var: Option<&'static str>,
    /// The configuration folders, in the order they are looked for.
    pub(crate) config_dirs: &'static [&'static str],
    pub(crate) plan: Plan,
}

const CLAUDE_CODE: Platform = Platform {
    name: "claude-code",
    program: "claude",
    default_programs: &[".local/bin/claude"],
    config_var: Some("CLAUDE_CONFIG_DIR"),
    config_dirs: &[".claude"],
    plan: claude,
};

const ANTIGRAVITY: Platform = Platform {
    name: "antigravity",
    program: "agy",
    default_programs: &[".local/bin/agy"],
    config_var: None,
    config_dirs: &[".gemini/config", ".gemini/antigravity-cli"],
    plan: antigravity,
};

const OPENCODE: Platform = Platform {
    name: "opencode",
    program: "opencode",
    default_programs: &[".opencode/bin/opencode"],
    config_var: None,
    config_dirs: &[".config/opencode"],
    plan: opencode,
};

/// The tools on Linux and macOS.
static UNIX: [Platform; 3] = [CLAUDE_CODE, ANTIGRAVITY, OPENCODE];

/// The tools on Windows: only Claude Code, whose places its documentation names. Where Antigravity and `OpenCode` keep
/// their configuration on Windows has not been measured.
static WINDOWS: [Platform; 1] = [Platform {
    default_programs: &[".local/bin/claude.exe"],
    ..CLAUDE_CODE
}];

/// The table of the system the program runs on.
pub(crate) fn platforms() -> &'static [Platform] {
    if cfg!(windows) { &WINDOWS } else { &UNIX }
}

/// The row of a tool, by its name.
pub(crate) fn platform(name: &str) -> Option<&'static Platform> {
    platforms().iter().find(|row| row.name == name)
}

#[cfg(test)]
mod tests {
    use super::{Platform, UNIX, WINDOWS};
    use crate::admin_hookup::builder;

    fn names(table: &[Platform]) -> Vec<&'static str> {
        table.iter().map(|row| row.name).collect()
    }

    // a tool has one row in the table of each system, a row of Windows is a tool of the table of the other systems, and the
    // plan of a tool that hookup shows is made from what hookup shows for it.
    #[test]
    fn each_tool_has_one_row_and_a_plan() {
        for table in [&UNIX[..], &WINDOWS[..]] {
            let names = names(table);
            for (at, name) in names.iter().enumerate() {
                assert!(
                    !names.iter().take(at).any(|before| before == name),
                    "{name} has two rows"
                );
            }
        }
        let unix = names(&UNIX);
        for name in names(&WINDOWS) {
            assert!(unix.contains(&name), "{name} is only on Windows");
        }
        for row in &UNIX {
            assert!(builder(row.name).is_some(), "{} has no plan", row.name);
        }
    }
}
