//! `kioku admin detect`: says which of the tools that Kioku hooks into (Claude Code, Antigravity and `OpenCode`) are on the
//! machine. It only reads: it looks at file and folder names, starts no tool, writes nothing and needs no house.

use crate::admin::say;
use crate::failure::Failure;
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

fn shown(path: &Path) -> String {
    escape_line(&path.display().to_string())
}

fn line(name: &str, status: &Status) -> String {
    match status {
        Status::Found { program, config } => {
            let mut text = format!("{name} | found | program {}", shown(program));
            if let Some(config) = config {
                write!(text, " | config {}", shown(config)).ok();
            }
            text
        }
        Status::ConfigOnly(config) => format!("{name} | config-only | config {}", shown(config)),
        Status::Absent => format!("{name} | absent"),
    }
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
    say(out, &text)
}
