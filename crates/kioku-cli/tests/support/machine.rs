//! A machine for the tests of `kioku admin install`: a house, the program installed in a folder that can be trusted, an
//! empty home of the user and a `PATH` of programs that the test makes, which leave a mark if they are ever started.
#![allow(dead_code, reason = "each test file uses its own part of the machine")]

use crate::harness::{Out, TestResult};
use crate::hookup::{Call, Rig};
use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// What a program of the test does if it is ever started: it leaves a mark in the home of the user.
pub const STARTS: &str = "#!/bin/sh\necho started > \"$HOME/started\"\n";
/// What the `claude` of the test does: nothing, and it ends well.
pub const QUIET: &str = "#!/bin/sh\nexit 0\n";
/// What the `opencode` of the test does: answers a 2.x version to `--version` and leaves a mark on any other call.
pub const OPENCODE_V2: &str = "#!/bin/sh\n[ \"$1\" = --version ] && { echo 'opencode v2.4.4'; exit 0; }\necho started > \"$HOME/started\"\n";
/// The three tools, each one a program that the test makes.
pub const ALL: &[&str] = &["claude", "agy", "opencode"];
/// Where Claude Code keeps its settings, from the home of the user.
pub const SETTINGS: &str = ".claude/settings.json";

pub fn text(path: &Path) -> String {
    path.display().to_string()
}

pub fn put(path: &Path, content: &[u8]) -> TestResult {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)?;
    Ok(())
}

pub fn stub(path: &Path) -> TestResult {
    let body = if path.file_name().is_some_and(|name| name == "opencode") {
        OPENCODE_V2
    } else {
        STARTS
    };
    put(path, body.as_bytes())?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// Everything under `dir`: each path with its kind, mode and content (or the target of a link).
pub fn tree(dir: &Path, found: &mut Vec<String>) -> TestResult {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let meta = std::fs::symlink_metadata(&path)?;
        let mode = meta.permissions().mode();
        if meta.is_dir() {
            found.push(format!("{} dir {mode:o}", text(&path)));
            tree(&path, found)?;
        } else if meta.is_symlink() {
            let target = text(&std::fs::read_link(&path)?);
            found.push(format!("{} link {target}", text(&path)));
        } else {
            let content = std::fs::read(&path)?;
            found.push(format!("{} file {mode:o} {content:?}", text(&path)));
        }
    }
    Ok(())
}

pub fn world(dirs: &[&Path]) -> Result<Vec<String>, Box<dyn Error>> {
    let mut found = Vec::new();
    for dir in dirs {
        tree(dir, &mut found)?;
    }
    Ok(found)
}

/// Gives every folder under `dir` its permissions back, so that a test folder can be removed.
pub fn open_folders(dir: &Path) -> TestResult {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if std::fs::symlink_metadata(&path)?.is_dir() {
            open_folders(&path)?;
        }
    }
    Ok(())
}

/// A machine with a house (owner `pat`, agent `bo`), the program installed in a folder that can be trusted, and a `PATH`
/// of stub programs.
pub struct Machine {
    pub rig: Rig,
    pub bin: PathBuf,
}

impl Machine {
    pub fn new(tools: &[&str]) -> Result<Self, Box<dyn Error>> {
        let rig = Rig::new(true)?;
        let bin = rig.sandbox.root().join("bin");
        let machine = Self { rig, bin };
        machine.reset(tools)?;
        Ok(machine)
    }

    pub fn user(&self) -> PathBuf {
        self.rig.sandbox.user_home()
    }

    pub fn house(&self) -> String {
        text(&self.rig.sandbox.house())
    }

    /// An empty home for the user, and the stub programs of `tools` and no other.
    pub fn reset(&self, tools: &[&str]) -> TestResult {
        open_folders(&self.user())?;
        std::fs::remove_dir_all(self.user())?;
        std::fs::create_dir_all(self.user())?;
        std::fs::remove_dir_all(&self.bin).ok();
        std::fs::create_dir_all(&self.bin)?;
        for tool in tools {
            stub(&self.bin.join(tool))?;
        }
        if tools.contains(&"claude") {
            // `install --yes` has Claude Code add its server, so this one is started and answers yes without a mark.
            let claude = self.bin.join("claude");
            put(&claude, QUIET.as_bytes())?;
        }
        Ok(())
    }

    /// A run of `kioku admin <command>` with `args`, with the stub programs on its `PATH`.
    pub fn call_of(&self, command: &str, args: &[&str]) -> Call<'_> {
        let mut words = vec!["admin", command];
        words.extend_from_slice(args);
        self.rig.call(&words).path(&text(&self.bin))
    }

    pub fn call(&self, args: &[&str]) -> Call<'_> {
        self.call_of("install", args)
    }

    pub fn install(&self, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        self.call(args).run()
    }

    pub fn uninstall(&self, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        self.call_of("uninstall", args).run()
    }
}
