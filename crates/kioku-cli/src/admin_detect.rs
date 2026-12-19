//! `kioku admin detect`: says which of the tools of the table of `install_agents` are on the machine, and whether their
//! settings already have another memory set up. It only reads: it looks at file and folder names and at the settings of the
//! tools, opens no file of another memory, starts no tool, writes nothing and needs no house.

use crate::admin::say;
use crate::failure::Failure;
use crate::hookup_trust::seen;
use crate::install_agents::{Platform, Under, platforms};
use crate::install_folders::opencode_dir;
use crate::install_other::{Watch, others_in, others_named};
use crate::session::{current_dir, declared_agent, locate_home};
use kioku_core::Store;
use kioku_core::platform::user_home;
use kioku_core::render::escape_line;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// What the program runs in: user home, Windows app data folders, `PATH` entries and working folder.
pub(crate) struct Surroundings {
    pub(crate) home: Option<PathBuf>,
    pub(crate) app_data: Option<PathBuf>,
    local_app_data: Option<PathBuf>,
    path: Vec<PathBuf>,
    pub(crate) cwd: PathBuf,
}

impl Surroundings {
    pub(crate) fn read() -> Result<Self, Failure> {
        let path = std::env::var_os("PATH").map_or_else(Vec::new, |value| {
            std::env::split_paths(&value)
                .filter(|dir| dir.is_absolute())
                .collect()
        });
        Ok(Self {
            home: user_home(),
            app_data: app_data(),
            local_app_data: win_dir("LOCALAPPDATA"),
            path,
            cwd: current_dir()?,
        })
    }

    fn under(&self, base: Under, relative: &[&str]) -> Vec<PathBuf> {
        let root = match base {
            Under::Home => self.home.as_ref(),
            Under::AppData => self.app_data.as_ref(),
            Under::LocalAppData => self.local_app_data.as_ref(),
        };
        root.map_or_else(Vec::new, |r| relative.iter().map(|n| r.join(n)).collect())
    }
}

/// What was found of one platform.
pub(crate) enum Status {
    Found {
        program: PathBuf,
        config: Option<PathBuf>,
    },
    /// The configuration folder of a tool that its folder alone shows to be there.
    Configured(PathBuf),
    ConfigOnly(PathBuf),
    /// The program of a tool that its program alone does not show to be there, without the configuration folder.
    ProgramOnly(PathBuf),
    Absent,
}

impl Status {
    /// Whether the tool is on the machine.
    pub(crate) fn found(&self) -> bool {
        matches!(self, Self::Found { .. } | Self::Configured(_))
    }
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
    let names: Vec<String> = platform
        .programs
        .iter()
        .flat_map(|program| names_of(program))
        .collect();
    let in_path = around
        .path
        .iter()
        .flat_map(|dir| names.iter().map(|name| dir.join(name)));
    let in_default = around
        .under(platform.default_programs_under, platform.default_programs)
        .into_iter();
    in_path.chain(in_default).find(|path| runs(path))
}

/// Whether `dir` is a configuration folder of the tool: a folder, holding the file that marks it when the tool has one.
fn holds_config(platform: &Platform, dir: &Path) -> bool {
    dir.is_dir()
        && platform
            .config_mark
            .is_none_or(|mark| dir.join(mark).is_file())
}

/// The folder that the variable of a tool gives, when it is set and not empty, from the folder of the command.
pub(crate) fn given_folder(platform: &Platform, cwd: &Path) -> Option<PathBuf> {
    platform
        .config_var
        .and_then(std::env::var_os)
        .filter(|value| !value.is_empty())
        .map(|value| cwd.join(value))
}

fn win_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|_| cfg!(windows))
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
}

/// The folder of the data of the applications of the user, which only Windows has.
pub(crate) fn app_data() -> Option<PathBuf> {
    win_dir("APPDATA")
}

fn config_of(platform: &Platform, around: &Surroundings) -> Option<PathBuf> {
    if platform.name == "opencode" {
        return opencode_dir(around.home.as_deref(), &around.cwd)
            .filter(|dir| holds_config(platform, dir));
    }
    if let Some(dir) = given_folder(platform, &around.cwd) {
        return holds_config(platform, &dir).then_some(dir);
    }
    around
        .under(platform.config_under, platform.config_dirs)
        .into_iter()
        .find(|dir| holds_config(platform, dir))
}

pub(crate) fn status_of(platform: &Platform, around: &Surroundings) -> Status {
    match (program_of(platform, around), config_of(platform, around)) {
        (Some(program), None) if !platform.found_by_program => Status::ProgramOnly(program),
        (Some(program), config) => Status::Found { program, config },
        (None, Some(config)) if platform.found_by_config => Status::Configured(config),
        (None, Some(config)) => Status::ConfigOnly(config),
        (None, None) => Status::Absent,
    }
}

/// The path in a line, escaped as any text of a line is: a letter outside ASCII stays as it is.
fn escaped(path: &Path) -> String {
    escape_line(&seen(path))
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
        Status::Configured(config) => format!("{name} | found | config {}", escaped(config)),
        Status::ConfigOnly(config) => format!("{name} | config-only | config {}", escaped(config)),
        Status::ProgramOnly(program) => {
            format!("{name} | program-only | program {}", escaped(program))
        }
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
    let Some(home) = around.home.as_ref() else {
        return looks;
    };
    let gemini = home.join(".gemini").join("config");
    looks.push((gemini.join("hooks.json"), Watch::Hooks(Vec::new())));
    looks.push((
        gemini.join("mcp_config.json"),
        Watch::Servers(places(&["mcpServers"])),
    ));
    if !cfg!(windows)
        && let Some(opencode) = opencode_dir(around.home.as_deref(), &around.cwd)
    {
        for name in ["opencode.json", "opencode.jsonc"] {
            let file = opencode.join(name);
            looks.push((file.clone(), Watch::Servers(places(&["mcp", "servers"]))));
            looks.push((file.clone(), Watch::Servers(places(&["mcp"]))));
            looks.push((file.clone(), Watch::Listed(places(&["plugins"]))));
            looks.push((file, Watch::Listed(places(&["plugin"]))));
        }
    }
    looks
}

/// The notes of the other memories that the settings of the tools have, one for each file and name.
pub(crate) fn others(around: &Surroundings) -> Vec<String> {
    let mut notes = Vec::new();
    let notes_for = |path: &Path, names: Vec<String>, notes: &mut Vec<String>| {
        for name in names {
            notes.push(format!(
                "note: another memory is set up in {}: {name}",
                escaped(path)
            ));
        }
    };
    for (path, watch) in looks(around) {
        notes_for(&path, others_in(&path, &watch), &mut notes);
    }
    if !cfg!(windows)
        && let Some(opencode) = opencode_dir(around.home.as_deref(), &around.cwd)
    {
        let plugins = opencode.join("plugins");
        notes_for(&plugins, others_named(&plugins), &mut notes);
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
    let found = rows.iter().filter(|(_, status)| status.found()).count();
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
