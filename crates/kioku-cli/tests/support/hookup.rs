//! Helpers for the tests of `kioku admin hookup`, which run the executable from outside. The hookup only shows a program
//! that can be trusted, so the tests copy the executable (and the program for assistants, when it was built) to a folder
//! of their own that only the user writes, and run it from there.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::{Out, Sandbox, TestResult};
use serde_json::Value;
use std::error::Error;
use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// What a test that needs the program for assistants says when it was not built.
pub const BUILD_FIRST: &str = "build the workspace first: the program for assistants (kioku-mcp) is not next to the executable of the tests (cargo test at the root of the repository, or cargo xtask check, builds it)";

/// The constant that the program says to the model when the house does not answer.
pub const NO_ANSWER: &str = "Kioku does not answer: this session runs without memory, and the owner of the house does not know yet. Whether something is in Kioku cannot be known today.";

/// Copies a program and waits until it can be started. Another thread of the tests that starts a process while the copy is
/// open for writing hands the open file to its child until the child starts its own program, and in that time the system
/// answers "text file busy" to anybody who starts the copy; the wait ends with the first start that is not refused.
pub fn copy_settled(from: &Path, to: &Path) -> TestResult {
    const BUSY: i32 = 26;
    std::fs::copy(from, to)?;
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755))?;
    for _ in 0..200 {
        let started = Command::new(to)
            .env_clear()
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match started {
            Err(error) if error.raw_os_error() == Some(BUSY) => {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            _ => return Ok(()),
        }
    }
    Err("the copy of the program stayed busy".into())
}

/// A copy of the program in a folder of its own, which only the user writes.
pub struct Installed {
    pub dir: PathBuf,
}

impl Installed {
    /// Copies the executable and, when `mcp` is asked for, the program for assistants that is next to it.
    pub fn new(mcp: bool) -> Result<Self, Box<dyn Error>> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("kioku-hookup-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let dir = std::fs::canonicalize(&dir)?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))?;
        let installed = Self { dir };
        let source = Path::new(env!("CARGO_BIN_EXE_kioku"));
        installed.copy(source, "kioku")?;
        if mcp {
            let beside = source.with_file_name("kioku-mcp");
            assert!(beside.is_file(), "{BUILD_FIRST}");
            installed.copy(&beside, "kioku-mcp")?;
        }
        Ok(installed)
    }

    fn copy(&self, from: &Path, name: &str) -> TestResult {
        copy_settled(from, &self.dir.join(name))
    }

    pub fn exe(&self) -> PathBuf {
        self.dir.join("kioku")
    }

    pub fn mcp(&self) -> PathBuf {
        self.dir.join("kioku-mcp")
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

/// One run of an executable, described before it starts.
pub struct Call<'a> {
    sandbox: &'a Sandbox,
    exe: PathBuf,
    args: Vec<OsString>,
    agent: Option<OsString>,
    home: Option<OsString>,
    dir: PathBuf,
    path: OsString,
    stdin: Vec<u8>,
    user: UserHome,
    /// Other variables of the run.
    vars: Vec<(OsString, OsString)>,
}

/// What `HOME` is in a run.
enum UserHome {
    /// The home of the user of the sandbox.
    Sandbox,
    /// Another one.
    Is(OsString),
    /// None.
    Missing,
}

impl<'a> Call<'a> {
    /// A run of `exe` with `args`, in the folder of the house, with the house in `KIOKU_HOME` and no agent.
    pub fn new(sandbox: &'a Sandbox, exe: &Path, args: &[&str]) -> Self {
        Self {
            sandbox,
            exe: exe.to_path_buf(),
            args: args.iter().map(OsString::from).collect(),
            agent: None,
            home: Some(sandbox.house().into_os_string()),
            dir: sandbox.house(),
            path: OsString::new(),
            stdin: Vec::new(),
            user: UserHome::Sandbox,
            vars: Vec::new(),
        }
    }

    /// Runs with this `HOME`, or without one.
    pub fn user_home(mut self, value: Option<&str>) -> Self {
        self.user = value.map_or(UserHome::Missing, |home| UserHome::Is(OsString::from(home)));
        self
    }

    pub fn agent(mut self, name: &str) -> Self {
        self.agent = Some(OsString::from(name));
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

    pub fn path(mut self, value: &str) -> Self {
        self.path = OsString::from(value);
        self
    }

    /// Runs with the variable `name` set to `value` too.
    pub fn var(mut self, name: &str, value: &str) -> Self {
        self.vars
            .push((OsString::from(name), OsString::from(value)));
        self
    }

    pub fn stdin(mut self, bytes: &[u8]) -> Self {
        self.stdin = bytes.to_vec();
        self
    }

    pub fn run(self) -> Result<Out, Box<dyn Error>> {
        let mut command = Command::new(&self.exe);
        command
            .args(&self.args)
            .env_clear()
            .env("PATH", &self.path)
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        match &self.user {
            UserHome::Sandbox => command.env("HOME", self.sandbox.user_home()),
            UserHome::Is(value) => command.env("HOME", value),
            UserHome::Missing => &mut command,
        };
        if let Some(home) = &self.home {
            command.env("KIOKU_HOME", home);
        }
        command.envs(self.vars.iter().map(|(name, value)| (name, value)));
        if let Some(agent) = &self.agent {
            command.env("KIOKU_AGENT", agent);
        }
        let mut child = command.spawn()?;
        if let Some(mut input) = child.stdin.take() {
            std::io::Write::write_all(&mut input, &self.stdin).ok();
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
}

/// A house with the owner `pat`, the agents `bo` and `ana` (who may write in the personal drawer), the worker `wil`, the
/// drawer `app` and `tia`, who is tied to it; and the program installed in a folder that can be trusted.
pub struct Rig {
    pub sandbox: Sandbox,
    pub installed: Installed,
}

impl Rig {
    pub fn new(mcp: bool) -> Result<Self, Box<dyn Error>> {
        let sandbox = Sandbox::new()?;
        sandbox.open_house("pat", &["bo", "wil:worker"])?;
        for words in [
            ["admin", "agent", "add", "ana", "--personal"].as_slice(),
            ["admin", "drawer", "add", "app", "--path", "projects/app"].as_slice(),
            ["admin", "agent", "add", "tia", "--drawer", "app"].as_slice(),
        ] {
            if words.contains(&"app")
                && words.first() == Some(&"admin")
                && words.get(1) == Some(&"drawer")
            {
                std::fs::create_dir_all(sandbox.house().join("projects").join("app"))?;
            }
            let done = sandbox.kioku(words).run()?;
            assert_eq!(done.code, 0, "{done:?}");
        }
        Ok(Self {
            sandbox,
            installed: Installed::new(mcp)?,
        })
    }

    /// A run of the installed program with `args`.
    pub fn call(&self, args: &[&str]) -> Call<'_> {
        Call::new(&self.sandbox, &self.installed.exe(), args)
    }

    /// Runs `kioku admin hookup <platform> --agent <agent>` as the owner and gives the answer, checked for its form.
    pub fn show(&self, platform: &str, agent: &str) -> Result<Shown, Box<dyn Error>> {
        let out = self
            .call(&["admin", "hookup", platform, "--agent", agent])
            .run()?;
        parse(&out)
    }

    /// Everything that a command that only shows may not change: the rows of every table of the base, and the files of the
    /// sandbox (the house, the folder of the user and the folder outside) and of the folder of the program.
    pub fn snapshot(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let conn = self.sandbox.raw()?;
        let names: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut lines = Vec::new();
        for name in names {
            let count: i64 =
                conn.query_row(&format!("SELECT count(*) FROM \"{name}\""), [], |row| {
                    row.get(0)
                })?;
            lines.push(format!("table {name} {count}"));
        }
        let agents: String = conn.query_row(
            "SELECT group_concat(name || ':' || kind, ',') FROM agent",
            [],
            |row| row.get(0),
        )?;
        lines.push(format!("agents {agents}"));
        lines.extend(files_of(self.sandbox.root())?);
        lines.extend(files_of(&self.installed.dir)?);
        Ok(lines)
    }

    /// The same, as `caller` and without any check: what the program said.
    pub fn raw(
        &self,
        platform: &str,
        agent: &str,
        caller: Option<&str>,
    ) -> Result<Out, Box<dyn Error>> {
        let call = self.call(&["admin", "hookup", platform, "--agent", agent]);
        match caller {
            Some(name) => call.agent(name).run(),
            None => call.run(),
        }
    }
}

/// One block that the hookup shows.
#[derive(Debug)]
pub struct Block {
    pub name: String,
    pub place: String,
    pub body: String,
}

impl Block {
    /// The body, read as JSON.
    pub fn json(&self) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&self.body)?)
    }
}

/// What the hookup shows, taken apart.
#[derive(Debug)]
pub struct Shown {
    pub platform: String,
    pub agent: String,
    pub exe: String,
    pub blocks: Vec<Block>,
    pub notes: Vec<String>,
}

impl Shown {
    /// The block with this name.
    pub fn block(&self, name: &str) -> Result<&Block, Box<dyn Error>> {
        self.blocks
            .iter()
            .find(|block| block.name == name)
            .ok_or_else(|| format!("no block named {name}").into())
    }

    /// The first note that has `word`, or an error that lists the notes.
    pub fn note_with(&self, word: &str) -> Result<&str, Box<dyn Error>> {
        self.notes
            .iter()
            .map(String::as_str)
            .find(|note| note.contains(word))
            .ok_or_else(|| format!("no note has {word}: {:?}", self.notes).into())
    }
}

/// The names of the blocks of a platform, in order.
pub fn block_names(platform: &str) -> &'static [&'static str] {
    match platform {
        "claude-code" => &["settings", "mcp"],
        "antigravity" | "codex" => &["hooks", "mcp"],
        _ => &["plugin", "mcp"],
    }
}

/// Checks the form of what `hookup` says and takes it apart: status 0, nothing on the errors, ASCII with no control byte,
/// and every line outside a block one of the four forms.
pub fn parse(out: &Out) -> Result<Shown, Box<dyn Error>> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(
        out.stdout
            .bytes()
            .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
        "a control byte or a letter outside ASCII: {}",
        out.stdout
    );
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    let mut lines = out.stdout.lines();
    let first = lines.next().ok_or("no first line")?;
    let parts: Vec<&str> = first.split(" | ").collect();
    let [head, agent, count] = parts.as_slice() else {
        return Err(format!("the first line is not the contract: {first}").into());
    };
    let platform = head
        .strip_prefix("hookup ")
        .ok_or("the first line does not start with hookup")?;
    let agent = agent
        .strip_prefix("agent ")
        .ok_or("no agent in the first line")?;
    let count: usize = count
        .strip_suffix(" blocks")
        .ok_or("no blocks in the first line")?
        .parse()?;
    let exe = lines
        .next()
        .and_then(|line| line.strip_prefix("executable "))
        .ok_or("the second line is not the executable")?;
    let mut shown = Shown {
        platform: platform.to_owned(),
        agent: agent.to_owned(),
        exe: exe.to_owned(),
        blocks: Vec::new(),
        notes: Vec::new(),
    };
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("block ") {
            let (name, place) = rest.split_once(" | ").ok_or("a block without its place")?;
            let mut body = String::new();
            loop {
                let next = lines.next().ok_or("a block that does not end")?;
                if next == "end block" {
                    break;
                }
                body.push_str(next);
                body.push('\n');
            }
            assert!(!body.is_empty(), "an empty block: {name}");
            shown.blocks.push(Block {
                name: name.to_owned(),
                place: place.to_owned(),
                body,
            });
        } else if let Some(note) = line.strip_prefix("note: ") {
            assert!(!note.is_empty(), "an empty note");
            shown.notes.push(note.to_owned());
        } else {
            return Err(format!("a line outside the four forms: {line}").into());
        }
    }
    assert_eq!(shown.blocks.len(), count, "{out:?}");
    let names: Vec<&str> = shown
        .blocks
        .iter()
        .map(|block| block.name.as_str())
        .collect();
    assert_eq!(
        Some(&names[..]),
        block_names(platform).get(..names.len()),
        "{out:?}"
    );
    Ok(shown)
}

/// Every command of a hook that a setting of `claude-code` or `antigravity` holds, with its timeout, in the order that
/// they are found. A hook in the executable form is its program and its words, joined by spaces.
pub fn commands(value: &Value) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    collect(value, &mut found);
    found
}

fn collect(value: &Value, found: &mut Vec<(String, u64)>) {
    match value {
        Value::Object(object) => {
            if let (Some(Value::String(command)), Some(Value::Number(seconds))) =
                (object.get("command"), object.get("timeout"))
            {
                let mut line = command.clone();
                for word in words_of(object.get("args")) {
                    line.push(' ');
                    line.push_str(&word);
                }
                found.push((line, seconds.as_u64().unwrap_or(0)));
            }
            for inner in object.values() {
                collect(inner, found);
            }
        }
        Value::Array(list) => {
            for inner in list {
                collect(inner, found);
            }
        }
        _ => {}
    }
}

/// The words of a list of arguments of a hook, as text.
pub fn words_of(args: Option<&Value>) -> Vec<String> {
    args.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Runs a command with `sh -c` in `dir` with only the variables given, as a platform would, and says what it did.
pub fn sh(
    order: &str,
    dir: &Path,
    env: &[(&str, &str)],
    input: &[u8],
) -> Result<Out, Box<dyn Error>> {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(order)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in env {
        command.env(name, value);
    }
    let mut child = command.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        std::io::Write::write_all(&mut stdin, input).ok();
    }
    let done = child.wait_with_output()?;
    Ok(Out {
        code: done.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&done.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&done.stderr).into_owned(),
    })
}

/// A sorted list of what is inside `dir`: each path with its size, mode and whether it is a folder; the files of the base
/// that any command writes when it opens the house (its lock, journal and the base itself) are left out.
pub fn files_of(dir: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut found = Vec::new();
    walk(dir, dir, &mut found)?;
    found.sort();
    Ok(found)
}

fn walk(root: &Path, dir: &Path, found: &mut Vec<String>) -> TestResult {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = std::fs::symlink_metadata(&path)?;
        let relative = path.strip_prefix(root)?.display().to_string();
        let writes_itself = name.starts_with("kioku.db")
            || Path::new(&name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lock"));
        if !writes_itself {
            found.push(format!(
                "{relative} {} {:o} {}",
                meta.len(),
                meta.permissions().mode(),
                meta.is_dir()
            ));
        }
        if meta.is_dir() {
            walk(root, &path, found)?;
        }
    }
    Ok(())
}
