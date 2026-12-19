//! Folders for one test, and the terminal program to compare with.
#![allow(
    dead_code,
    reason = "each test file uses its own part of the support code"
)]

use super::speak::Launch;
use std::error::Error;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// What a run of the terminal program left behind.
#[derive(Debug)]
pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Out {
    /// Both streams in one text, the normal output first.
    pub fn all(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

/// A folder tree for one test: a house, a folder outside it, an empty user home and a folder for temporary files.
pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("kioku-mcp-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        let root = std::fs::canonicalize(&root)?;
        for name in ["house", "outside", "user", "tmp"] {
            std::fs::create_dir_all(root.join(name))?;
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn house(&self) -> PathBuf {
        self.root.join("house")
    }

    pub fn outside(&self) -> PathBuf {
        self.root.join("outside")
    }

    pub fn user_home(&self) -> PathBuf {
        self.root.join("user")
    }

    pub fn tmp(&self) -> PathBuf {
        self.root.join("tmp")
    }

    pub fn database(&self) -> PathBuf {
        self.house().join(".kioku").join("kioku.db")
    }

    /// The server as it starts by default: in the house, with the house in `KIOKU_HOME` and no caller.
    pub fn launch(&self) -> Launch {
        Launch {
            house: Some(self.house()),
            agent: None,
            session: None,
            dir: self.house(),
            user_home: self.user_home(),
            tmp: self.tmp(),
        }
    }

    /// The terminal program, run in the house with the house in `KIOKU_HOME` and no caller.
    pub fn kioku(&self, args: &[&str]) -> Run {
        Run {
            args: args.iter().map(OsString::from).collect(),
            agent: None,
            home: Some(self.house()),
            dir: self.house(),
            stdin: Vec::new(),
            session: None,
            user_home: self.user_home(),
            tmp: self.tmp(),
        }
    }

    /// Opens a house with `owner` as its owner and registers the agents (`name` or `name:worker`).
    pub fn open_house(&self, owner: &str, agents: &[&str]) -> Result<(), Box<dyn Error>> {
        let init = self.kioku(&["admin", "init", "--owner", owner]).run()?;
        assert_eq!(init.code, 0, "{init:?}");
        for spec in agents {
            let (name, kind) = spec.split_once(':').unwrap_or((spec, "agent"));
            let added = self
                .kioku(&["admin", "agent", "add", name, "--kind", kind])
                .run()?;
            assert_eq!(added.code, 0, "{added:?}");
        }
        Ok(())
    }

    /// Adds a drawer for a folder of the house, creating the folder, and returns the folder.
    pub fn add_drawer(&self, id: &str, path: &str) -> Result<PathBuf, Box<dyn Error>> {
        let folder = self.house().join(path);
        std::fs::create_dir_all(&folder)?;
        let added = self
            .kioku(&["admin", "drawer", "add", id, "--path", path])
            .run()?;
        assert_eq!(added.code, 0, "{added:?}");
        Ok(folder)
    }

    /// Saves a memory as `agent` and checks that it was saved.
    pub fn save(&self, agent: &str, title: &str, body: &str) -> Result<(), Box<dyn Error>> {
        let saved = self
            .kioku(&["save", "--kind", "lesson", "--", title, body])
            .agent(agent)
            .run()?;
        assert_eq!(saved.code, 0, "{saved:?}");
        Ok(())
    }

    /// A copy of the house in a folder of its own, for a run that must start from the same state.
    pub fn copy_house(&self, name: &str) -> Result<PathBuf, Box<dyn Error>> {
        let target = self.root.join(name);
        std::fs::remove_dir_all(&target).ok();
        copy_tree(&self.house(), &target)?;
        Ok(target)
    }
}

impl Sandbox {
    /// A house with the owner `pat`, `ana` (who may use the personal drawer), `bo`, the worker `wil`, `tia` (tied to
    /// the drawer `app`) and the drawers `app` and `other`.
    pub fn full_house(&self) -> Result<(), Box<dyn Error>> {
        for folder in ["projects/app", "projects/other"] {
            std::fs::create_dir_all(self.house().join(folder))?;
        }
        let steps: [&[&str]; 7] = [
            &["admin", "init", "--owner", "pat"],
            &["admin", "agent", "add", "ana", "--personal"],
            &["admin", "agent", "add", "bo"],
            &["admin", "agent", "add", "wil", "--kind", "worker"],
            &["admin", "drawer", "add", "app", "--path", "projects/app"],
            &[
                "admin",
                "drawer",
                "add",
                "other",
                "--path",
                "projects/other",
            ],
            &["admin", "agent", "add", "tia", "--drawer", "app"],
        ];
        for step in steps {
            let done = self.kioku(step).run()?;
            assert_eq!(done.code, 0, "{step:?}: {done:?}");
        }
        Ok(())
    }

    /// Runs a command by the terminal as `agent` and checks that it went well.
    pub fn ok(&self, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        let done = self.kioku(args).agent(agent).run()?;
        assert_eq!(done.code, 0, "{args:?}: {done:?}");
        Ok(done)
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

/// The executable of the terminal program: it sits next to the server in the same build folder.
pub fn terminal_program() -> Result<PathBuf, Box<dyn Error>> {
    let path = Launch::program().with_file_name(format!("kioku{}", std::env::consts::EXE_SUFFIX));
    if path.exists() {
        Ok(path)
    } else {
        Err(format!(
            "the terminal program {} is not built: run `cargo build -p kioku-cli --bin kioku` first",
            path.display()
        )
        .into())
    }
}

/// One run of the terminal program, described before it starts.
#[derive(Clone)]
pub struct Run {
    args: Vec<OsString>,
    agent: Option<OsString>,
    home: Option<PathBuf>,
    dir: PathBuf,
    stdin: Vec<u8>,
    session: Option<String>,
    user_home: PathBuf,
    tmp: PathBuf,
}

impl Run {
    pub fn agent(mut self, name: &str) -> Self {
        self.agent = Some(OsString::from(name));
        self
    }

    pub fn house(mut self, house: &Path) -> Self {
        self.home = Some(house.to_path_buf());
        self
    }

    pub fn dir(mut self, dir: &Path) -> Self {
        self.dir = dir.to_path_buf();
        self
    }

    /// Runs without `KIOKU_HOME` when `yes` is true.
    pub fn no_house_if(mut self, yes: bool) -> Self {
        if yes {
            self.home = None;
        }
        self
    }

    pub fn stdin(mut self, bytes: &[u8]) -> Self {
        self.stdin = bytes.to_vec();
        self
    }

    pub fn session(mut self, name: &str) -> Self {
        self.session = Some(name.to_owned());
        self
    }

    pub fn run(self) -> Result<Out, Box<dyn Error>> {
        let mut command = Command::new(terminal_program()?);
        command.env_clear();
        if cfg!(windows) {
            for name in ["SystemRoot", "TEMP", "TMP"] {
                if let Some(value) = std::env::var_os(name) {
                    command.env(name, value);
                }
            }
            command.env("TEMP", &self.tmp).env("TMP", &self.tmp);
        }
        let home_var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        command
            .args(&self.args)
            .env(home_var, &self.user_home)
            .env("TMPDIR", &self.tmp)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(home) = &self.home {
            command.env("KIOKU_HOME", home);
        }
        if let Some(agent) = &self.agent {
            command.env("KIOKU_AGENT", agent);
        }
        if let Some(session) = &self.session {
            command.env("KIOKU_SESSION", session);
        }
        let mut child = command.spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(&self.stdin).ok();
        }
        let done = child.wait_with_output()?;
        Ok(Out {
            code: done.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&done.stderr).into_owned(),
        })
    }
}

impl Out {
    /// The second word of the first line: the id a command prints after `opened`.
    pub fn task_id(&self) -> String {
        self.stdout
            .split_whitespace()
            .nth(1)
            .unwrap_or_default()
            .to_owned()
    }

    /// The number after `saved #` in the first line.
    pub fn memory_number(&self) -> String {
        self.stdout
            .strip_prefix("saved #")
            .map_or_default(|rest| rest.chars().take_while(char::is_ascii_digit).collect())
    }
}
