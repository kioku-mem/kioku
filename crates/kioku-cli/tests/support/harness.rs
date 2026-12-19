//! Shared helpers for the tests that run the `kioku` executable from outside.
#![allow(dead_code, reason = "each test file uses its own part of the harness")]

use kioku_core::platform::USER_HOME_VAR;
use std::error::Error;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

pub type TestResult = Result<(), Box<dyn Error>>;

/// What a program needs from the environment to start on Windows, kept when the environment of a run is emptied.
const KEPT: &[&str] = if cfg!(windows) {
    &["SystemRoot", "TEMP", "TMP"]
} else {
    &[]
};

/// Empties the environment of `command` but for what the system needs to start a program.
pub fn emptied(command: &mut Command) -> &mut Command {
    command.env_clear();
    for name in KEPT {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// A text that is not Unicode: a byte that is not UTF-8.
#[cfg(unix)]
pub fn not_unicode() -> OsString {
    std::os::unix::ffi::OsStringExt::from_vec(vec![0xff])
}

/// A text that is not Unicode: half of a pair of UTF-16.
#[cfg(windows)]
pub fn not_unicode() -> OsString {
    std::os::windows::ffi::OsStringExt::from_wide(&[0xd800])
}

static NEXT: AtomicU32 = AtomicU32::new(0);

/// What a run of the program left behind.
#[derive(Debug)]
pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Out {
    /// Both streams in one text.
    pub fn all(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

/// A folder tree for one test: a house folder, a folder outside it and an empty user home.
pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("kioku-test-{}-{n}", std::process::id()));
        let root = {
            std::fs::create_dir_all(&root)?;
            std::fs::canonicalize(&root)?
        };
        for name in ["house", "outside", "user"] {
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

    pub fn database(&self) -> PathBuf {
        self.house().join(".kioku").join("kioku.db")
    }

    /// Starts a command that runs in the house, with the house in `KIOKU_HOME` and no agent.
    pub fn kioku(&self, args: &[&str]) -> Run<'_> {
        Run {
            sandbox: self,
            args: args.iter().map(OsString::from).collect(),
            agent: None,
            home: Some(self.house().into_os_string()),
            dir: self.house(),
            stdin: Vec::new(),
            path: std::env::var_os("PATH"),
            extra_env: Vec::new(),
        }
    }

    /// Opens a house with `owner` as its owner and registers the given agents (`name` or `name:worker`).
    pub fn open_house(&self, owner: &str, agents: &[&str]) -> TestResult {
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

    /// Runs `git` in `dir` with a fixed identity and returns what it printed. Long paths are allowed: on Windows git
    /// refuses a path past 260 letters, and a test may put a repository in a folder with a long name.
    pub fn git(&self, dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let done = Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "core.longpaths=true"])
            .args(args)
            .current_dir(dir)
            .env("HOME", self.user_home())
            .env(USER_HOME_VAR, self.user_home())
            .output()?;
        assert!(done.status.success(), "git {args:?} failed");
        Ok(String::from_utf8_lossy(&done.stdout).trim().to_owned())
    }
}

impl Sandbox {
    /// Saves a memory as `agent` in the drawer of the house folder and checks that it was saved.
    pub fn save(&self, agent: &str, kind: &str, title: &str, body: &str) -> TestResult {
        let saved = self
            .kioku(&["save", "--kind", kind, "--", title, body])
            .agent(agent)
            .past_the_door()?;
        assert_eq!(saved.code, 0, "{saved:?}");
        Ok(())
    }

    /// Adds a drawer for the folder `path` of the house, creating the folder, and returns the folder.
    pub fn add_drawer(&self, id: &str, path: &str) -> Result<PathBuf, Box<dyn Error>> {
        let folder = self.house().join(path);
        std::fs::create_dir_all(&folder)?;
        let added = self
            .kioku(&["admin", "drawer", "add", id, "--path", path])
            .run()?;
        assert_eq!(added.code, 0, "{added:?}");
        Ok(folder)
    }

    /// A raw connection that skips every rule of the program.
    pub fn raw(&self) -> Result<rusqlite::Connection, Box<dyn Error>> {
        Ok(rusqlite::Connection::open(self.database())?)
    }
}

/// The numbers of the memories listed in the output of a search, in the order they appear.
pub fn numbers(out: &Out) -> Vec<i64> {
    out.stdout
        .lines()
        .filter_map(|line| line.trim_start_matches(' ').strip_prefix('#'))
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// A text from the `fixtures` folder, without its final line break.
pub fn fixture(name: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    Ok(std::fs::read_to_string(path)?
        .trim_end_matches('\n')
        .to_owned())
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

/// One run of the program, described before it starts.
#[derive(Clone)]
pub struct Run<'a> {
    sandbox: &'a Sandbox,
    args: Vec<OsString>,
    agent: Option<OsString>,
    home: Option<OsString>,
    dir: PathBuf,
    stdin: Vec<u8>,
    path: Option<OsString>,
    extra_env: Vec<(OsString, OsString)>,
}

impl Run<'_> {
    pub fn agent(mut self, name: &str) -> Self {
        self.agent = Some(OsString::from(name));
        self
    }

    pub fn agent_os(mut self, name: OsString) -> Self {
        self.agent = Some(name);
        self
    }

    pub fn no_home(mut self) -> Self {
        self.home = None;
        self
    }

    pub fn home_var(mut self, value: &str) -> Self {
        self.home = Some(OsString::from(value));
        self
    }

    pub fn dir(mut self, dir: &Path) -> Self {
        self.dir = dir.to_path_buf();
        self
    }

    pub fn stdin(mut self, bytes: &[u8]) -> Self {
        self.stdin = bytes.to_vec();
        self
    }

    /// Sets one more environment variable for this run.
    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.extra_env
            .push((OsString::from(name), OsString::from(value)));
        self
    }

    /// Says the session of the caller, as the launcher does.
    pub fn session(self, name: &str) -> Self {
        self.env("KIOKU_SESSION", name)
    }

    pub fn env_path(mut self, path: &str) -> Self {
        self.path = Some(OsString::from(path));
        self
    }

    pub fn arg_os(mut self, arg: OsString) -> Self {
        self.args.push(arg);
        self
    }

    pub fn run(self) -> Result<Out, Box<dyn Error>> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kioku"));
        emptied(&mut command)
            .args(&self.args)
            .env(USER_HOME_VAR, self.sandbox.user_home())
            .env("PATH", self.path.clone().unwrap_or_default())
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(home) = &self.home {
            command.env("KIOKU_HOME", home);
        }
        for (name, value) in &self.extra_env {
            command.env(name, value);
        }
        if let Some(agent) = &self.agent {
            command.env("KIOKU_AGENT", agent);
        }
        let mut child = command.spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(&self.stdin).ok();
        }
        let done = child.wait_with_output()?;
        let out = Out {
            code: done.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&done.stderr).into_owned(),
        };
        let both = out.all();
        assert!(
            !both.contains("panicked") && !both.contains("RUST_BACKTRACE"),
            "the program showed a panic trace: {both}"
        );
        Ok(out)
    }

    /// Runs a `save` and, when the door stops it for alike memories, runs it again with the ticket of the stop after the
    /// word `save`, as one who saw the stop and saves anyway.
    pub fn past_the_door(self) -> Result<Out, Box<dyn Error>> {
        let again = self.clone();
        let out = self.run()?;
        let ticket = out.stdout.lines().last().and_then(|line| {
            line.strip_prefix("if it is another matter, repeat the command with --new ")
        });
        let (4, Some(ticket)) = (out.code, ticket) else {
            return Ok(out);
        };
        let at = again
            .args
            .iter()
            .position(|arg| arg == "save")
            .map_or(0, |at| at.saturating_add(1));
        let mut again = again;
        again.args.insert(at, OsString::from(ticket));
        again.args.insert(at, OsString::from("--new"));
        again.run()
    }
}
