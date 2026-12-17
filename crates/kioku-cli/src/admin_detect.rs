//! `kioku admin detect`: says which of the tools that Kioku hooks into (Claude Code, Antigravity and `OpenCode`) are on the
//! machine, and whether their settings already have another memory set up. It only reads: it looks at file and folder names
//! and at the settings of the tools, opens no file of another memory, starts no tool, writes nothing and needs no house.

use crate::admin::say;
use crate::failure::Failure;
use crate::install_other::{Watch, others_in, others_named};
use crate::session::{current_dir, declared_agent, locate_home};
use kioku_core::Store;
use kioku_core::platform::user_home;
use kioku_core::render::escape_line;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Where a platform keeps its program and its configuration on one system. Every relative path is under the home folder of
/// the user.
pub(crate) struct Platform {
    pub(crate) name: &'static str,
    /// The file name of the program.
    program: &'static str,
    /// The places of the program besides `PATH`.
    default_programs: &'static [&'static str],
    /// The environment variable that moves the configuration folder, when the platform has one.
    config_var: Option<&'static str>,
    /// The configuration folders, in the order they are looked for.
    config_dirs: &'static [&'static str],
}

/// The places on Linux. The places of another system are a table of their own, chosen in `platforms`.
static LINUX: [Platform; 3] = [
    Platform {
        name: "claude-code",
        program: "claude",
        default_programs: &[".local/bin/claude"],
        config_var: Some("CLAUDE_CONFIG_DIR"),
        config_dirs: &[".claude"],
    },
    Platform {
        name: "antigravity",
        program: "agy",
        default_programs: &[".local/bin/agy"],
        config_var: None,
        config_dirs: &[".gemini/config", ".gemini/antigravity-cli"],
    },
    Platform {
        name: "opencode",
        program: "opencode",
        default_programs: &[".opencode/bin/opencode"],
        config_var: None,
        config_dirs: &[".config/opencode"],
    },
];

/// The places on Windows: only Claude Code, whose places its documentation names. Where Antigravity and `OpenCode` keep
/// their configuration on Windows has not been measured.
static WINDOWS: [Platform; 1] = [Platform {
    name: "claude-code",
    program: "claude",
    default_programs: &[".local/bin/claude.exe"],
    config_var: Some("CLAUDE_CONFIG_DIR"),
    config_dirs: &[".claude"],
}];

/// The table of the system the program runs on.
pub(crate) fn platforms() -> &'static [Platform] {
    if cfg!(windows) { &WINDOWS } else { &LINUX }
}

/// What the program runs in: the home folder of the user, the folders of `PATH` and the folder of the command.
pub(crate) struct Surroundings {
    pub(crate) home: Option<PathBuf>,
    path: Vec<PathBuf>,
    pub(crate) cwd: PathBuf,
}

impl Surroundings {
    pub(crate) fn read() -> Result<Self, Failure> {
        let home = user_home();
        let path = std::env::var_os("PATH").map_or_else(Vec::new, |value| {
            std::env::split_paths(&value)
                .filter(|dir| dir.is_absolute())
                .collect()
        });
        Ok(Self {
            home,
            path,
            cwd: current_dir()?,
        })
    }

    fn under_home(&self, relative: &[&str]) -> Vec<PathBuf> {
        match &self.home {
            Some(home) => relative.iter().map(|name| home.join(name)).collect(),
            None => Vec::new(),
        }
    }
}

/// What was found of one platform.
pub(crate) enum Status {
    Found {
        program: PathBuf,
        config: Option<PathBuf>,
    },
    ConfigOnly(PathBuf),
    Absent,
}

/// A file that can run: a file, once links are followed, with a permission to run.
#[cfg(unix)]
fn runs(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && kioku_core::platform::mode_of(&meta) & 0o111 != 0)
}

/// A file that can run: on Windows a file runs by its name, and only names that can run are looked for.
#[cfg(not(unix))]
fn runs(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

/// The names that a program has in a folder: on Windows, its name with each ending of `PATHEXT`.
fn names_of(program: &str) -> Vec<String> {
    if !cfg!(windows) {
        return vec![program.to_owned()];
    }
    let endings = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_owned());
    endings
        .split(';')
        .filter(|ending| !ending.is_empty())
        .map(|ending| format!("{program}{}", ending.to_ascii_lowercase()))
        .collect()
}

fn program_of(platform: &Platform, around: &Surroundings) -> Option<PathBuf> {
    let names = names_of(platform.program);
    let in_path = around
        .path
        .iter()
        .flat_map(|dir| names.iter().map(|name| dir.join(name)));
    let in_default = around.under_home(platform.default_programs).into_iter();
    in_path.chain(in_default).find(|path| runs(path))
}

fn config_of(platform: &Platform, around: &Surroundings) -> Option<PathBuf> {
    let given = platform
        .config_var
        .and_then(std::env::var_os)
        .filter(|value| !value.is_empty());
    if let Some(value) = given {
        let dir = around.cwd.join(value);
        return dir.is_dir().then_some(dir);
    }
    around
        .under_home(platform.config_dirs)
        .into_iter()
        .find(|dir| dir.is_dir())
}

pub(crate) fn status_of(platform: &Platform, around: &Surroundings) -> Status {
    match (program_of(platform, around), config_of(platform, around)) {
        (Some(program), config) => Status::Found { program, config },
        (None, Some(config)) => Status::ConfigOnly(config),
        (None, None) => Status::Absent,
    }
}

/// The path in a line, escaped as any text of a line is: a letter outside ASCII stays as it is.
fn escaped(path: &Path) -> String {
    escape_line(&path.display().to_string())
}

fn line(name: &str, status: &Status) -> String {
    match status {
        Status::Found { program, config } => {
            let mut text = format!("{name} | found | program {}", escaped(program));
            if let Some(config) = config {
                write!(text, " | config {}", escaped(config)).ok();
            }
            text
        }
        Status::ConfigOnly(config) => format!("{name} | config-only | config {}", escaped(config)),
        Status::Absent => format!("{name} | absent"),
    }
}

/// The folder that `CLAUDE_CONFIG_DIR` gives, when it is set and not empty, from the folder of the command.
fn claude_given(around: &Surroundings) -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(|value| around.cwd.join(value))
}

fn places(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// The files of the settings of the three platforms where another memory is looked for, each with what is looked at in it:
/// the hooks and the plugins of Claude Code and its servers in `.claude.json`, the hooks and the servers of Antigravity, and
/// the servers and the plugins of `OpenCode`.
fn looks(around: &Surroundings) -> Vec<(PathBuf, Watch)> {
    let given = claude_given(around);
    let mut looks = Vec::new();
    let claude = given
        .clone()
        .or_else(|| around.home.as_ref().map(|home| home.join(".claude")));
    if let Some(dir) = claude {
        let settings = dir.join("settings.json");
        looks.push((settings.clone(), Watch::Hooks(places(&["hooks"]))));
        looks.push((settings, Watch::Servers(places(&["enabledPlugins"]))));
    }
    if let Some(dir) = given.or_else(|| around.home.clone()) {
        looks.push((
            dir.join(".claude.json"),
            Watch::Servers(places(&["mcpServers"])),
        ));
    }
    // where Antigravity and OpenCode keep their settings on Windows has not been measured
    let Some(home) = around.home.as_ref().filter(|_| !cfg!(windows)) else {
        return looks;
    };
    let gemini = home.join(".gemini").join("config");
    looks.push((gemini.join("hooks.json"), Watch::Hooks(Vec::new())));
    looks.push((
        gemini.join("mcp_config.json"),
        Watch::Servers(places(&["mcpServers"])),
    ));
    let opencode = home.join(".config").join("opencode");
    for name in ["opencode.json", "opencode.jsonc"] {
        let file = opencode.join(name);
        looks.push((file.clone(), Watch::Servers(places(&["mcp", "servers"]))));
        looks.push((file, Watch::Listed(places(&["plugins"]))));
    }
    looks
}

/// The notes of the other memories that the settings of the tools have, one for each file and name.
fn others(around: &Surroundings) -> Vec<String> {
    let mut notes = Vec::new();
    for (path, watch) in looks(around) {
        for name in others_in(&path, &watch) {
            notes.push(format!(
                "note: another memory is set up in {}: {name}",
                escaped(&path)
            ));
        }
    }
    if let Some(home) = around.home.as_ref().filter(|_| !cfg!(windows)) {
        let plugins = home.join(".config").join("opencode").join("plugins");
        for name in others_named(&plugins) {
            notes.push(format!(
                "note: another memory is set up in {}: {name}",
                escaped(&plugins)
            ));
        }
    }
    notes
}

/// The owner runs it, as every `admin` command. Nobody is asked while the caller says nothing, and without a house there is
/// nobody to say who the owner is.
pub(crate) fn check_caller() -> Result<(), Failure> {
    let Some(caller) = declared_agent()? else {
        return Ok(());
    };
    let Ok(home) = locate_home() else {
        return Ok(());
    };
    Store::open(&home)?.require_owner(Some(&caller))?;
    Ok(())
}

/// Says what is on the machine.
///
/// # Errors
/// Returns a failure when the caller is not the owner of the house it is in, or when the folder cannot be read.
pub(crate) fn run(out: &mut dyn std::io::Write) -> Result<(), Failure> {
    check_caller()?;
    let around = Surroundings::read()?;
    let rows: Vec<(&str, Status)> = platforms()
        .iter()
        .map(|platform| (platform.name, status_of(platform, &around)))
        .collect();
    let found = rows
        .iter()
        .filter(|(_, status)| matches!(status, Status::Found { .. }))
        .count();
    let mut text = format!("detect | {} platforms | {found} found\n", rows.len());
    for (name, status) in &rows {
        text.push_str(&line(name, status));
        text.push('\n');
    }
    for note in others(&around) {
        text.push_str(&note);
        text.push('\n');
    }
    say(out, &text)
}
