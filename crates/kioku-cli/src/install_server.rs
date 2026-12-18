//! The server for assistants of Claude Code. It lives in `.claude.json`, which is Claude Code's own state, so the installer never
//! writes that file: it runs Claude Code's own command, with no input, after a copy of the file in the folder of the copies.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_journal::Journal;
use crate::install_sha::of_value;
use crate::install_state::State;
use crate::install_write::failed;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The command that adds the server, as the lines and the manifest say it.
pub(crate) const ADD: &str = "claude mcp add-json kioku --scope user";
/// The command that takes it out.
pub(crate) const REMOVE: &str = "claude mcp remove kioku --scope user";
/// What the manifest says of a command that a run made.
pub(crate) const RAN: &str = "ran";

/// The server that a run of `install` would add, and what it needs to add it.
pub(crate) struct Server {
    /// The JSON that the command gets.
    pub(crate) value: Value,
    /// The program of Claude Code, when it was found.
    pub(crate) program: Option<PathBuf>,
    /// The folder of the settings of Claude Code, when it is not the usual one.
    pub(crate) config: Option<PathBuf>,
    /// Whether an earlier run added this same server.
    pub(crate) added: bool,
    /// Whether `.claude.json` already has a different server named `kioku` that this installer did not add.
    pub(crate) taken: bool,
}

/// What a run did when it had Claude Code add the server: the copy of `.claude.json`, none when the file was not there.
pub(crate) struct Ran {
    pub(crate) copy: Option<PathBuf>,
}

/// What the manifest says of the server that a run added.
pub(crate) struct Added {
    /// The SHA-256 of the JSON that the command got.
    pub(crate) sha: String,
    pub(crate) program: PathBuf,
    pub(crate) config: Option<PathBuf>,
}

/// The server of a block of `hookup`, with the transport first, as `claude mcp add-json` takes it.
pub(crate) fn of_block(block: Value) -> Value {
    let mut server = Map::new();
    server.insert("type".to_owned(), json!("stdio"));
    if let Value::Object(rest) = block {
        server.extend(rest);
    }
    Value::Object(server)
}

/// Looks at `mcpServers.kioku` in `.claude.json`, when the file is there and is valid JSON: returns `(same, taken)` where
/// `same` is true when it equals `wanted`, and `taken` is true when it holds a different server.
pub(crate) fn state_of(wanted: &Value, config: Option<&Path>, user: &Path) -> (bool, bool) {
    let path = config.unwrap_or(user).join(".claude.json");
    let Some(held) = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|top| top.get("mcpServers")?.get("kioku").cloned())
    else {
        return (false, false);
    };
    if &held == wanted {
        (true, false)
    } else {
        (false, true)
    }
}

/// Runs Claude Code with `words`, with nothing on its input. Says what it answered when it fails.
fn run(program: &Path, config: Option<&Path>, words: &[&str]) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = config {
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    let done = command
        .output()
        .map_err(|error| format!("could not be started: {}", plain(&error.to_string())))?;
    if done.status.success() {
        return Ok(());
    }
    let said = [done.stderr, done.stdout]
        .iter()
        .flat_map(|bytes| {
            String::from_utf8_lossy(bytes)
                .lines()
                .map(|line| line.trim().to_owned())
                .collect::<Vec<_>>()
        })
        .find(|line| !line.is_empty());
    Err(said.map_or_else(|| done.status.to_string(), |line| plain(&line)))
}

/// Copies `.claude.json`, when it is there, to the folder of the copies of the run.
fn back_up(
    config: Option<&Path>,
    user: &Path,
    (state, journal): (&mut State, &mut Journal),
) -> Result<Option<PathBuf>, Failure> {
    let path = config.unwrap_or(user).join(".claude.json");
    match std::fs::read(&path) {
        Ok(bytes) => state
            .back_up(("claude-code", ".claude.json"), &bytes, journal)
            .map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(failed(&path, "cannot be read", &error)),
    }
}

fn add_words(server: &Value, program: &Path, config: Option<&Path>) -> Result<(), String> {
    let text = server.to_string();
    run(
        program,
        config,
        &["mcp", "add-json", "kioku", &text, "--scope", "user"],
    )
}

/// Has Claude Code add the server, after a copy of `.claude.json`. Gives the place of the copy.
///
/// # Errors
/// Returns the refusal of the copy, or the answer of Claude Code when the command fails.
pub(crate) fn add(
    server: &Value,
    (program, config): (&Path, Option<&Path>),
    user: &Path,
    held: (&mut State, &mut Journal),
) -> Result<Option<PathBuf>, Failure> {
    let copy = back_up(config, user, held)?;
    add_words(server, program, config).map_err(|cause| {
        Failure::refused(format!(
            "{ADD} failed: {cause}\nhint: if Claude Code already has a server named kioku that is not from this installer, take it out with `{REMOVE}` and run this again"
        ))
    })?;
    Ok(copy)
}

/// Takes out a server that this run just added when a later step fails; if Claude Code refuses, records `.claude.json` as
/// stuck and appends the manual command to `failure`.
pub(crate) fn undo_add(
    (program, config): (&Path, Option<&Path>),
    user: &Path,
    (failure, journal): (&mut Failure, &mut Journal),
) {
    let added = Added {
        sha: String::new(),
        program: program.to_path_buf(),
        config: config.map(Path::to_path_buf),
    };
    if let Err(cause) = remove(&added) {
        journal.stuck(config.unwrap_or(user).join(".claude.json"));
        failure.message = format!(
            "{}\nhint: the server kioku could not be taken out of Claude Code ({cause}); take it out with `{REMOVE}`",
            failure.message
        );
    }
}

/// Whether Claude Code has a server named kioku: `claude mcp get kioku` exits 0 when it has one and 1 when it has none. None
/// when it cannot be started.
fn has_server(program: &Path, config: Option<&Path>) -> Option<bool> {
    let mut command = Command::new(program);
    command
        .args(["mcp", "get", "kioku"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = config {
        command.env("CLAUDE_CONFIG_DIR", dir);
    }
    command.status().ok().map(|status| status.success())
}

/// Has Claude Code take out the server that a run added. Gives what Claude Code answered when the server was not there any
/// more: the command then exits 1 as when it fails, and `claude mcp get kioku` tells the two apart.
///
/// # Errors
/// Returns what Claude Code answered when the command fails and the server is still there, or when that cannot be known.
pub(crate) fn remove(added: &Added) -> Result<Option<String>, String> {
    let config = added.config.as_deref();
    let words = ["mcp", "remove", "kioku", "--scope", "user"];
    let Err(cause) = run(&added.program, config, &words) else {
        return Ok(None);
    };
    match has_server(&added.program, config) {
        Some(false) => Ok(Some(cause)),
        _ => Err(cause),
    }
}

/// Has Claude Code take out the server that a run added, when it is still there, and add `server` in its place, after a copy
/// of `.claude.json`. Gives the place of the copy.
///
/// # Errors
/// Returns the refusal of the copy, or the answer of Claude Code when a command fails.
pub(crate) fn replace(
    server: &Value,
    added: &Added,
    user: &Path,
    held: (&mut State, &mut Journal),
) -> Result<Option<PathBuf>, Failure> {
    let config = added.config.as_deref();
    let copy = back_up(config, user, held)?;
    remove(added).map_err(|cause| Failure::refused(format!("{REMOVE} failed: {cause}")))?;
    add_words(server, &added.program, config).map_err(|cause| {
        Failure::refused(format!(
            "{ADD} failed: {cause}\nhint: the server kioku was taken out of Claude Code; add it by hand with: claude mcp add-json kioku '{server}' --scope user"
        ))
    })?;
    Ok(copy)
}

/// The line of the manifest for a server that a run added.
pub(crate) fn record(server: &Value, program: &Path, config: Option<&Path>) -> Value {
    json!({
        "command": ADD,
        "status": RAN,
        "sha256": of_value(server),
        "program": program.to_string_lossy(),
        "config": config.map(|dir| dir.to_string_lossy().into_owned()),
    })
}
