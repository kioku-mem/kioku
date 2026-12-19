//! The table of the tools that Kioku goes into: where each one keeps its program and its settings on each system, and how
//! the installer makes the plan of what it writes in them. `detect`, `install`, `sync` and `uninstall` read the tools from
//! here; no other list of them is written.

use crate::admin_hookup::{Setup, Shown, builder, servers_block, unknown_platform};
use crate::failure::Failure;
use crate::install_paper::{self, Paper};
use crate::install_plan::{Built, Folders, antigravity, claude, opencode};

/// How the plan of a tool is made from what `hookup` shows for its agent and the folders of the settings.
pub(crate) type Plan = fn(&Shown, &Setup<'_>, &Folders) -> Result<Built, Failure>;

/// What the installer writes in a tool.
pub(crate) enum Form {
    /// What `hookup` shows for the tool, made into a plan: its hooks, its server and its paper.
    Hookup(Plan),
    /// The server for assistants in `mcpServers` of the file of JSON `file`, in the folder of the settings, and the paper of
    /// Kioku where `paper` says, when the tool loads one.
    Servers {
        file: &'static str,
        paper: Option<Paper>,
    },
    /// The server for assistants in a block of TOML at the end of this file, in the folder of the settings.
    Toml(&'static str),
}

/// The form of a tool that takes the server in `file` and, when it is given, the paper.
const fn servers(file: &'static str, paper: Option<Paper>) -> Form {
    Form::Servers { file, paper }
}

/// The folder that the configuration or default program folders of a tool are under.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Under {
    /// The home folder of the user.
    Home,
    /// The folder of the data of the applications of the user, `APPDATA`, which only Windows has.
    AppData,
    /// The local application data folder of the user, `LOCALAPPDATA`, which only Windows has.
    LocalAppData,
}

/// One tool on one system.
pub(crate) struct Platform {
    pub(crate) name: &'static str,
    /// The file names of its programs: any one of them is the tool.
    pub(crate) programs: &'static [&'static str],
    /// The base folder for `default_programs`.
    pub(crate) default_programs_under: Under,
    /// The places of a program besides `PATH`.
    pub(crate) default_programs: &'static [&'static str],
    /// The environment variable that moves the configuration folder, when the tool has one.
    pub(crate) config_var: Option<&'static str>,
    pub(crate) config_under: Under,
    /// The configuration folders, in the order they are looked for. The installer writes in the first one.
    pub(crate) config_dirs: &'static [&'static str],
    /// The file that a configuration folder holds when it is this tool's and not another tool's that shares the folder.
    pub(crate) config_mark: Option<&'static str>,
    /// Whether the configuration folder alone says the tool is there: an application may put no program in `PATH`.
    pub(crate) found_by_config: bool,
    /// Whether a program alone says the tool is there; a program whose name other programs have too needs the folder.
    pub(crate) found_by_program: bool,
    /// What the installer writes, for a tool that it writes in.
    pub(crate) form: Option<Form>,
}

const CLAUDE_CODE: Platform = Platform {
    name: "claude-code",
    programs: &["claude"],
    default_programs_under: Under::Home,
    default_programs: &[".local/bin/claude"],
    config_var: Some("CLAUDE_CONFIG_DIR"),
    config_under: Under::Home,
    config_dirs: &[".claude"],
    config_mark: None,
    found_by_config: false,
    found_by_program: true,
    form: Some(Form::Hookup(claude)),
};

const ANTIGRAVITY: Platform = Platform {
    name: "antigravity",
    programs: &["agy"],
    default_programs_under: Under::Home,
    default_programs: &[".local/bin/agy"],
    config_var: None,
    config_under: Under::Home,
    config_dirs: &[".gemini/config", ".gemini/antigravity-cli"],
    config_mark: None,
    found_by_config: false,
    found_by_program: true,
    form: Some(Form::Hookup(antigravity)),
};

const OPENCODE: Platform = Platform {
    name: "opencode",
    programs: &["opencode"],
    default_programs_under: Under::Home,
    default_programs: &[".opencode/bin/opencode"],
    config_var: Some("OPENCODE_CONFIG_DIR"),
    config_under: Under::Home,
    config_dirs: &[".config/opencode"],
    config_mark: None,
    found_by_config: false,
    found_by_program: true,
    form: Some(Form::Hookup(opencode)),
};

/// A tool that is found by one of its programs in `PATH` or by its folder alone, under the home folder of the user.
const fn tool(
    name: &'static str,
    programs: &'static [&'static str],
    (config_var, config_dirs): (Option<&'static str>, &'static [&'static str]),
    form: Option<Form>,
) -> Platform {
    Platform {
        name,
        programs,
        default_programs_under: Under::Home,
        default_programs: &[],
        config_var,
        config_under: Under::Home,
        config_dirs,
        config_mark: None,
        found_by_config: true,
        found_by_program: true,
        form,
    }
}

/// The application has no program to look for; its folder is the one of its documentation for each system.
const CLAUDE_DESKTOP: Platform = tool(
    "claude-desktop",
    &[],
    (
        None,
        if cfg!(target_os = "macos") {
            &["Library/Application Support/Claude"]
        } else {
            &[".config/Claude"]
        },
    ),
    Some(servers("claude_desktop_config.json", None)),
);

const CODEX: Platform = tool(
    "codex",
    &["codex"],
    (Some("CODEX_HOME"), &[".codex"]),
    Some(Form::Toml("config.toml")),
);

/// The folder `.gemini` is Antigravity's too: it is Gemini CLI's only when it holds the settings of Gemini CLI.
const GEMINI_CLI: Platform = Platform {
    config_mark: Some("settings.json"),
    ..tool(
        "gemini-cli",
        &["gemini"],
        (None, &[".gemini"]),
        Some(servers("settings.json", None)),
    )
};

/// The folder is the one of the application; `grok` is the program of its terminal, and a name that other programs have.
const CURSOR: Platform = Platform {
    found_by_program: false,
    ..tool(
        "cursor",
        &["grok"],
        (None, &[".cursor"]),
        Some(servers("mcp.json", Some(install_paper::CURSOR))),
    )
};

/// The folder is the one that Copilot in VS Code shares with the other tools of Copilot.
const VSCODE: Platform = tool(
    "vscode",
    &["code"],
    (Some("COPILOT_HOME"), &[".copilot"]),
    Some(servers("mcp-config.json", Some(install_paper::VSCODE))),
);

const DEVIN: Platform = tool(
    "devin",
    &["devin", "devin-desktop"],
    (None, &[".config/devin"]),
    Some(servers("mcp_config.json", Some(install_paper::DEVIN))),
);

const KIRO: Platform = tool(
    "kiro",
    &["kiro", "kiro-cli"],
    (Some("KIRO_HOME"), &[".kiro"]),
    Some(servers("settings/mcp.json", Some(install_paper::KIRO))),
);

/// `pi` is a name that other programs have.
const PI: Platform = Platform {
    found_by_program: false,
    ..tool(
        "pi",
        &["pi"],
        (Some("PI_CODING_AGENT_DIR"), &[".pi/agent"]),
        Some(servers("mcp.json", Some(install_paper::PI))),
    )
};

/// The tools on Linux and macOS.
static UNIX: [Platform; 11] = [
    CLAUDE_CODE,
    ANTIGRAVITY,
    OPENCODE,
    CLAUDE_DESKTOP,
    CODEX,
    GEMINI_CLI,
    CURSOR,
    VSCODE,
    DEVIN,
    KIRO,
    PI,
];

/// The tools on Windows whose settings places are documented or measured. The documentation of Cursor, Kiro and Pi does
/// not say where they keep them on Windows; the one of Devin does not say where it loads its rules there, so Devin gets
/// no paper.
static WINDOWS: [Platform; 8] = [
    Platform {
        default_programs: &[".local/bin/claude.exe"],
        ..CLAUDE_CODE
    },
    Platform {
        default_programs_under: Under::LocalAppData,
        default_programs: &["agy/bin/agy.exe"],
        ..ANTIGRAVITY
    },
    Platform {
        default_programs: &[".opencode/bin/opencode.exe"],
        ..OPENCODE
    },
    Platform {
        config_under: Under::AppData,
        config_dirs: &["Claude"],
        ..CLAUDE_DESKTOP
    },
    CODEX,
    GEMINI_CLI,
    VSCODE,
    Platform {
        config_under: Under::AppData,
        config_dirs: &["devin"],
        form: Some(servers("mcp_config.json", None)),
        ..DEVIN
    },
];

/// The table of the system the program runs on.
pub(crate) fn platforms() -> &'static [Platform] {
    if cfg!(windows) { &WINDOWS } else { &UNIX }
}

/// The row of a tool that the installer writes in, by its name.
pub(crate) fn installable(name: &str) -> Option<&'static Platform> {
    platforms()
        .iter()
        .find(|row| row.name == name && row.form.is_some())
}

/// What `hookup` shows for the agent of a tool: the blocks of its own code for the tools that it knows, and for the others
/// the block of the server, made by the same code as theirs.
pub(crate) fn hookup_of(name: &str, setup: &Setup<'_>) -> Result<Shown, Failure> {
    let row = installable(name).ok_or_else(|| unknown_platform(name))?;
    if let Some(Form::Servers { file, .. } | Form::Toml(file)) = row.form {
        let mut shown = Shown {
            blocks: Vec::new(),
            notes: Vec::new(),
        };
        servers_block(setup, file, &mut shown)?;
        return Ok(shown);
    }
    let make = builder(name).ok_or_else(|| unknown_platform(name))?;
    make(setup)
}

#[cfg(test)]
mod tests {
    use super::{Form, Platform, UNIX, WINDOWS};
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
            if let Some(Form::Hookup(_)) = row.form {
                assert!(builder(row.name).is_some(), "{} has no plan", row.name);
            }
        }
        let agy = WINDOWS
            .iter()
            .find(|row| row.name == "antigravity")
            .expect("antigravity on Windows");
        assert_eq!(agy.default_programs_under, super::Under::LocalAppData);
        assert_eq!(agy.default_programs, &["agy/bin/agy.exe"]);
        let oc = WINDOWS
            .iter()
            .find(|row| row.name == "opencode")
            .expect("opencode on Windows");
        assert_eq!(oc.config_under, super::Under::Home);
        assert_eq!(oc.config_dirs, &[".config/opencode"]);
    }
}
