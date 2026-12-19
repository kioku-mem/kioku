//! A client written by hand for the `kioku-mcp` executable: it writes messages on its pipe, one per line, and
//! reads what comes back.
#![allow(
    dead_code,
    reason = "each test file uses its own part of the support code"
)]

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::error::Error;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type TestResult = Result<(), Box<dyn Error>>;

/// The name of the generic tool, which runs a command given as a list of words.
pub const GENERIC: &str = "memory_command";

/// How long a test waits for the server before it gives up.
pub const WAIT: Duration = Duration::from_secs(60);

/// How the server is started: the environment it gets and the folder it runs in.
#[derive(Clone)]
pub struct Launch {
    pub house: Option<PathBuf>,
    pub agent: Option<OsString>,
    pub session: Option<String>,
    pub dir: PathBuf,
    pub user_home: PathBuf,
    pub tmp: PathBuf,
}

impl Launch {
    pub fn agent(mut self, name: &str) -> Self {
        self.agent = Some(OsString::from(name));
        self
    }

    pub fn no_house(mut self) -> Self {
        self.house = None;
        self
    }

    pub fn house(mut self, house: &Path) -> Self {
        self.house = Some(house.to_path_buf());
        self
    }

    pub fn dir(mut self, dir: &Path) -> Self {
        self.dir = dir.to_path_buf();
        self
    }

    pub fn session(mut self, name: &str) -> Self {
        self.session = Some(name.to_owned());
        self
    }

    /// The executable of the server, which cargo builds for these tests.
    pub fn program() -> PathBuf {
        PathBuf::from(env!("CARGO_BIN_EXE_kioku-mcp"))
    }

    fn command(&self) -> Command {
        let mut command = Command::new(Self::program());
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
            .env(home_var, &self.user_home)
            .env("TMPDIR", &self.tmp)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .current_dir(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(house) = &self.house {
            command.env("KIOKU_HOME", house);
        }
        if let Some(agent) = &self.agent {
            command.env("KIOKU_AGENT", agent);
        }
        if let Some(session) = &self.session {
            command.env("KIOKU_SESSION", session);
        }
        command
    }

    pub fn start(&self) -> Result<Server, Box<dyn Error>> {
        Server::spawn(self.command())
    }
}

/// What the server did when its pipe was closed.
#[derive(Debug)]
pub struct Finish {
    pub code: Option<i32>,
    pub stderr: Vec<u8>,
    pub seconds: f64,
    pub left: Vec<Value>,
}

/// The parts of the answer to a call of the tool.
#[derive(Debug)]
pub struct Reply {
    pub blocks: Vec<String>,
    pub is_error: Option<bool>,
    pub structured: Option<Value>,
    pub raw: Value,
}

impl Reply {
    pub fn parse(response: &Value) -> Result<Self, Box<dyn Error>> {
        let result = response
            .get("result")
            .ok_or_else(|| format!("the answer holds no result: {response}"))?;
        let blocks = result
            .get("content")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("the result holds no content: {response}"))?
            .iter()
            .map(|block| {
                block
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("<not text>")
                    .to_owned()
            })
            .collect();
        Ok(Self {
            blocks,
            is_error: result.get("isError").and_then(Value::as_bool),
            structured: result.get("structuredContent").cloned(),
            raw: response.clone(),
        })
    }

    /// The first block of text, or an empty text when there is none.
    pub fn text(&self) -> &str {
        self.blocks.first().map_or("", String::as_str)
    }

    /// The exit status of the command, read from the blocks as the model reads it: 0 for a result that is not an error
    /// and has one block, `n` for an error whose second block is `exit status n`, and none for anything else (a
    /// refusal of the server has no status).
    pub fn status(&self) -> Option<i64> {
        match (self.is_error, self.blocks.as_slice()) {
            (Some(false), [_]) => Some(0),
            (Some(true), [_, second]) => second.strip_prefix("exit status ")?.parse().ok(),
            _ => None,
        }
    }
}

/// A running server, with its pipe open.
pub struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<Vec<u8>>,
    errors: Option<JoinHandle<Vec<u8>>>,
    stash: VecDeque<Value>,
}

impl Server {
    fn spawn(mut command: Command) -> Result<Self, Box<dyn Error>> {
        let mut child = command.spawn()?;
        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take().ok_or("no standard output")?;
        let mut stderr = child.stderr.take().ok_or("no standard error")?;
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            let mut pending: Vec<u8> = Vec::new();
            let mut chunk = vec![0_u8; 65536];
            while let Ok(read) = stdout.read(&mut chunk) {
                if read == 0 {
                    break;
                }
                pending.extend(chunk.iter().take(read));
                while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                    let line: Vec<u8> = pending.drain(..=end).collect();
                    if sender.send(line).is_err() {
                        return;
                    }
                }
            }
            if !pending.is_empty() {
                sender.send(pending).ok();
            }
        });
        let errors = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).ok();
            bytes
        });
        Ok(Self {
            child,
            stdin,
            lines,
            errors: Some(errors),
            stash: VecDeque::new(),
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Writes one line, as it is, and a line break.
    pub fn send_raw(&mut self, text: &str) -> TestResult {
        let stdin = self.stdin.as_mut().ok_or("the pipe is closed")?;
        stdin.write_all(text.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()?;
        Ok(())
    }

    pub fn send(&mut self, message: &Value) -> TestResult {
        self.send_raw(&message.to_string())
    }

    /// The next line of the standard output, parsed as JSON, or `None` when the server closed it.
    pub fn receive(&mut self) -> Result<Option<Value>, Box<dyn Error>> {
        if let Some(value) = self.stash.pop_front() {
            return Ok(Some(value));
        }
        match self.lines.recv_timeout(WAIT) {
            Ok(line) => {
                let text = String::from_utf8_lossy(&line);
                let value: Value =
                    serde_json::from_str(text.trim_end_matches('\n')).map_err(|error| {
                        format!("a line of the output is not JSON ({error}): {text}")
                    })?;
                Ok(Some(value))
            }
            Err(RecvTimeoutError::Timeout) => Err("the server did not answer in time".into()),
            Err(RecvTimeoutError::Disconnected) => Ok(None),
        }
    }

    /// Waits for the answer to the request with this number; messages of other numbers wait for their turn.
    pub fn answer(&mut self, id: i64) -> Result<Value, Box<dyn Error>> {
        let mut others = Vec::new();
        let found = loop {
            let Some(message) = self.receive()? else {
                return Err(format!("the output closed before the answer {id}").into());
            };
            if message.get("id").and_then(Value::as_i64) == Some(id)
                && message.get("method").is_none()
            {
                break message;
            }
            others.push(message);
        };
        for other in others.into_iter().rev() {
            self.stash.push_front(other);
        }
        Ok(found)
    }

    pub fn request(
        &mut self,
        id: i64,
        method: &str,
        params: &Value,
    ) -> Result<Value, Box<dyn Error>> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        self.answer(id)
    }

    /// The opening of a conversation: `initialize` with number 1, then the notice that it is done. Returns the result.
    pub fn handshake(&mut self) -> Result<Value, Box<dyn Error>> {
        self.handshake_as("by-hand")
    }

    /// The opening of a conversation by a client of this name.
    pub fn handshake_as(&mut self, client: &str) -> Result<Value, Box<dyn Error>> {
        let params = json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": client, "version": "0"}});
        let answer = self.request(1, "initialize", &params)?;
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        answer
            .get("result")
            .cloned()
            .ok_or_else(|| format!("initialize gave no result: {answer}").into())
    }

    /// The tools the server lists, as the list says.
    pub fn tools(&mut self, id: i64) -> Result<Vec<Value>, Box<dyn Error>> {
        let answer = self.request(id, "tools/list", &json!({}))?;
        Ok(answer
            .get("result")
            .and_then(|result| result.get("tools"))
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| format!("tools/list gave no list: {answer}"))?)
    }

    /// The message of a call of the generic tool, with these arguments as they are.
    pub fn call_message(id: i64, arguments: &Value) -> Value {
        Self::tool_message(id, GENERIC, arguments)
    }

    /// The message of a call of the tool `tool`, with these arguments as they are.
    pub fn tool_message(id: i64, tool: &str, arguments: &Value) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": arguments}})
    }

    /// Calls the generic tool with the arguments as they are and returns the whole answer.
    pub fn call_raw(&mut self, id: i64, arguments: &Value) -> Result<Value, Box<dyn Error>> {
        self.send(&Self::call_message(id, arguments))?;
        self.answer(id)
    }

    /// Calls the tool `tool` with the arguments as they are and returns the whole answer.
    pub fn tool_raw(
        &mut self,
        id: i64,
        tool: &str,
        arguments: &Value,
    ) -> Result<Value, Box<dyn Error>> {
        self.send(&Self::tool_message(id, tool, arguments))?;
        self.answer(id)
    }

    /// Calls the tool `tool` and reads its result.
    pub fn call(
        &mut self,
        id: i64,
        tool: &str,
        arguments: &Value,
    ) -> Result<Reply, Box<dyn Error>> {
        let answer = self.tool_raw(id, tool, arguments)?;
        Reply::parse(&answer)
    }

    /// Runs one command by the generic tool: the words of `words` and, when given, the text of `input`.
    pub fn run(
        &mut self,
        id: i64,
        args: &[&str],
        input: Option<&str>,
    ) -> Result<Reply, Box<dyn Error>> {
        let mut arguments = json!({ "words": args });
        if let (Some(text), Some(map)) = (input, arguments.as_object_mut()) {
            map.insert("input".to_owned(), Value::String(text.to_owned()));
        }
        let answer = self.call_raw(id, &arguments)?;
        Reply::parse(&answer)
    }

    /// Closes the pipe and waits for the server to leave.
    pub fn finish(mut self) -> Result<Finish, Box<dyn Error>> {
        let started = Instant::now();
        drop(self.stdin.take());
        let code = loop {
            if let Some(status) = self.child.try_wait()? {
                break status.code();
            }
            if started.elapsed() > WAIT {
                self.child.kill().ok();
                self.child.wait().ok();
                return Err("the server did not leave after its pipe was closed".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let seconds = started.elapsed().as_secs_f64();
        let stderr = match self.errors.take() {
            Some(handle) => handle.join().map_err(|_| "the error reader stopped")?,
            None => Vec::new(),
        };
        let mut left: Vec<Value> = self.stash.drain(..).collect();
        while let Ok(line) = self.lines.recv_timeout(Duration::from_millis(500)) {
            left.push(serde_json::from_slice(&line)?);
        }
        Ok(Finish {
            code,
            stderr,
            seconds,
            left,
        })
    }

    /// Closes the pipe of the server without waiting for it.
    pub fn close_pipe(&mut self) {
        drop(self.stdin.take());
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            self.child.kill().ok();
            self.child.wait().ok();
        }
    }
}

/// Checks the shape of a refusal that the server itself writes: a result marked as error, one block of two lines
/// in plain ASCII (`kioku-mcp: ...` and `hint: ...`) and no structured content. Returns the two lines.
pub fn own_refusal(answer: &Value, what: &str) -> Result<(String, String), Box<dyn Error>> {
    let reply = Reply::parse(answer).map_err(|error| format!("{what}: {error}"))?;
    assert_eq!(reply.is_error, Some(true), "{what}: {reply:?}");
    assert_eq!(
        reply.structured, None,
        "{what}: structured content came with a refusal: {reply:?}"
    );
    assert_eq!(reply.blocks.len(), 1, "{what}: {reply:?}");
    let text = reply.text().to_owned();
    assert!(
        text.chars()
            .all(|ch| ch == '\n' || (' '..='~').contains(&ch)),
        "{what}: {text:?}"
    );
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    assert_eq!(lines.len(), 2, "{what}: {text:?}");
    let cause = lines.first().copied().unwrap_or_default();
    let hint = lines.get(1).copied().unwrap_or_default();
    assert!(cause.starts_with("kioku-mcp: "), "{what}: {text:?}");
    assert!(hint.starts_with("hint: "), "{what}: {text:?}");
    Ok((cause.to_owned(), hint.to_owned()))
}

/// What a process has open, as the links of `/proc/<pid>/fd` say, or, on a system without `/proc` (macOS), as
/// `lsof` says. A network socket is written as Linux writes a socket, with `socket:` in front, so the checks read the
/// same. A socket of the Unix domain is written with `unix:` in front: macOS opens some for its own system services in
/// every process, and they are not a socket the server opened.
pub fn open_files(pid: u32) -> Result<Vec<String>, Box<dyn Error>> {
    if !Path::new("/proc/self").exists() {
        return open_files_by_lsof(pid);
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(format!("/proc/{pid}/fd"))? {
        if let Ok(target) = std::fs::read_link(entry?.path()) {
            found.push(target.display().to_string());
        }
    }
    Ok(found)
}

/// What a process has open as `lsof -F tn` says: a line `t<type>` and then a line `n<name>` for each one.
fn open_files_by_lsof(pid: u32) -> Result<Vec<String>, Box<dyn Error>> {
    let out = Command::new("lsof")
        .args(["-n", "-P", "-F", "tn", "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut found = Vec::new();
    let mut kind = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix('t') {
            rest.clone_into(&mut kind);
        } else if let Some(name) = line.strip_prefix('n') {
            found.push(match kind.as_str() {
                "IPv4" | "IPv6" => format!("socket:{name}"),
                "unix" => format!("unix:{name}"),
                _ => name.to_owned(),
            });
        }
    }
    Ok(found)
}

/// Looks at what the server has open, over and over, while the test works: it keeps every socket and every file of the
/// database it sees.
pub struct Watch {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Vec<String>>,
}

impl Watch {
    pub fn start(pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            let mut seen: Vec<String> = Vec::new();
            while !flag.load(Ordering::Relaxed) {
                for target in open_files(pid).unwrap_or_default() {
                    if (target.starts_with("socket:") || target.contains("kioku.db"))
                        && !seen.contains(&target)
                    {
                        seen.push(target);
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            seen
        });
        Self { stop, handle }
    }

    /// Stops looking and returns what was seen.
    pub fn stop(self) -> Result<Vec<String>, Box<dyn Error>> {
        self.stop.store(true, Ordering::Relaxed);
        self.handle.join().map_err(|_| "the watcher stopped".into())
    }
}
