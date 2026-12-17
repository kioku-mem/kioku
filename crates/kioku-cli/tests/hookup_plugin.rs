//! The plugin of `OpenCode` that `kioku admin hookup opencode` shows: what its text fixes, and what it does when it is run
//! with `node` and a fake `ctx` that keeps the hook `context`. The runs need `node`: without it they say so and are skipped.
#![cfg(unix)]
#![allow(
    clippy::indexing_slicing,
    reason = "a missing key of a JSON value is a failure of the test, and it says where"
)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{NO_ANSWER, Rig};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The plugin as shown for `bo`, and the executable that it names.
fn plugin_of(rig: &Rig) -> Result<(String, String), Box<dyn std::error::Error>> {
    let shown = rig.show("opencode", "bo")?;
    Ok((shown.block("plugin")?.body.clone(), shown.exe))
}

/// The whole path of `node` in the search path of the test. The harness runs with a search path of `/usr/bin:/bin`,
/// where macOS has no `node`, so it is started by this path.
fn node_path() -> PathBuf {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|folder| folder.join("node"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from("node"))
}

/// Whether `node` can be run here; when it cannot, says so on the errors, because a test that passes without running
/// the plugin must not do it in silence.
fn node_is_here(test: &str) -> bool {
    let found = Command::new(node_path())
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !found {
        eprintln!("SKIPPED {test}: node is not installed here, so the plugin was not run");
    }
    found
}

/// A folder for one run, with the plugin written with `exe` and `wait` in place of the program and the wait.
struct Run {
    dir: PathBuf,
    plugin: PathBuf,
    place: PathBuf,
}

impl Run {
    fn new(rig: &Rig, exe: &str, wait: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let (text, shown) = plugin_of(rig)?;
        let dir = rig.sandbox.root().join("plugin-run");
        std::fs::create_dir_all(&dir)?;
        let place = rig.sandbox.house().join("projects").join("app");
        std::fs::create_dir_all(&place)?;
        let plugin = dir.join("kioku.mjs");
        let edited = text
            .replace(&format!("\"{shown}\""), &format!("\"{exe}\""))
            .replace("const WAIT_MS = 30000", &format!("const WAIT_MS = {wait}"));
        std::fs::write(&plugin, edited)?;
        Ok(Self { dir, plugin, place })
    }

    /// Runs the harness with the sessions that call, one after the other or all at once.
    fn calls(&self, sessions: &[&str], at_once: bool) -> Result<Value, Box<dyn std::error::Error>> {
        self.calls_with(sessions, at_once, false)
    }

    /// The same, with an event that has no list to push the text in when `broken` is true.
    fn calls_with(
        &self,
        sessions: &[&str],
        at_once: bool,
        broken: bool,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let mut node = self.node(sessions);
        if at_once {
            node.env("HARNESS_PARALLEL", "1");
        }
        if broken {
            node.env("HARNESS_NO_SYSTEM", "1");
        }
        let done = node.output()?;
        assert!(done.status.success(), "{done:?}");
        Ok(serde_json::from_slice(&done.stdout)?)
    }

    /// The command that runs the harness with the sessions that call.
    fn node(&self, sessions: &[&str]) -> Command {
        let harness =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/plugin_harness.mjs");
        let mut node = Command::new(node_path());
        node.arg(&harness)
            .arg(&self.plugin)
            .arg(&self.place)
            .args(sessions)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.dir)
            .env("KIOKU_TEST_MARK", "present")
            .current_dir(&self.dir)
            .stdin(Stdio::null());
        node
    }

    /// Calls the hook of the shell with an event that has `env` (a JSON object) as its environment, and gives what the
    /// harness says, with the environment that is left in `shell_env`.
    fn shell_env(&self, env: &str) -> Result<Value, Box<dyn std::error::Error>> {
        let done = self.node(&[]).env("HARNESS_SHELL_ENV", env).output()?;
        assert!(done.status.success(), "{done:?}");
        Ok(serde_json::from_slice(&done.stdout)?)
    }
}

/// A script of `sh` with mode 755 inside `dir`. It is started once, with a variable that makes it end at once, until the
/// system stops answering "text file busy": a process that another test starts while the file is open for writing keeps
/// it open until it starts its own program, and a start in that time is refused.
fn script(dir: &Path, name: &str, body: &str) -> Result<String, Box<dyn std::error::Error>> {
    const BUSY: i32 = 26;
    let path = dir.join(name);
    std::fs::write(
        &path,
        format!("#!/bin/sh\n[ \"${{KIOKU_SETTLE:-}}\" = 1 ] && exit 0\n{body}\n"),
    )?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    for _ in 0..200 {
        let started = Command::new(&path)
            .env_clear()
            .env("KIOKU_SETTLE", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        match started {
            Err(error) if error.raw_os_error() == Some(BUSY) => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => break,
        }
    }
    Ok(path.display().to_string())
}

/// The text that Kioku put in a call: the last of the list, after what was there before.
fn text_of(result: &Value, call: usize) -> String {
    result["calls"][call]["system"]
        .as_array()
        .and_then(|list| list.last())
        .and_then(|part| part["text"].as_str())
        .unwrap_or("<no text>")
        .to_owned()
}

/// Checks that the hook registered is only `context` and that no call threw or pushed anything but one text.
fn assert_calm(result: &Value, calls: usize) {
    assert_eq!(result["id"], "kioku", "{result}");
    assert!(result["setup_error"].is_null(), "{result}");
    assert_eq!(
        result["registered"],
        serde_json::json!(["context"]),
        "{result}"
    );
    let list = result["calls"].as_array().map_or(0, Vec::len);
    assert_eq!(list, calls, "{result}");
    for call in result["calls"].as_array().into_iter().flatten() {
        assert!(call.get("threw").is_none(), "{call}");
        assert_eq!(call["system"].as_array().map(Vec::len), Some(2), "{call}");
        assert_eq!(call["system"][0]["text"], "already here", "{call}");
        assert_eq!(call["system"][1]["type"], "text", "{call}");
    }
}

// what the text of the plugin fixes: a module with a default export that has the id, one import, the program, the agent,
// the house and the constant as literals at the top, one wait written once, a command started without a shell, one hook
// of the session, one of the shell and nothing about the session of the terminal.
#[test]
fn the_text_of_the_plugin_has_what_the_contract_fixes() -> TestResult {
    let rig = Rig::new(true)?;
    let (text, exe) = plugin_of(&rig)?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    assert!(text.lines().any(|l| l.starts_with("export default")));
    assert!(text.contains("id: \"kioku\""));
    assert_eq!(text.matches("ctx.session.hook(\"context\"").count(), 1);
    let imports: Vec<&str> = text.lines().filter(|l| l.starts_with("import ")).collect();
    assert_eq!(imports, ["import { spawn } from \"node:child_process\""]);
    for forbidden in ["require(", "exec(", "KIOKU_SESSION", "@opencode"] {
        assert!(!text.contains(forbidden), "{forbidden}");
    }
    for literal in [
        format!("const EXE = \"{exe}\"\n"),
        "const AGENT = \"bo\"\n".to_owned(),
        format!("const HOME_DIR = \"{house}\"\n"),
        "const WAIT_MS = 30000\n".to_owned(),
        format!("const MISSING = \"{NO_ANSWER}\"\n"),
    ] {
        assert!(text.contains(&literal), "{literal}");
    }
    assert_eq!(text.matches("30000").count(), 1);
    for word in [
        "spawn(EXE",
        "\"SIGKILL\"",
        "setEncoding(\"utf8\")",
        "\"--agent\", AGENT",
        "[\"--home\", HOME_DIR]",
        "cwd",
    ] {
        assert!(text.contains(word), "{word}");
    }
    for gone in ["KIOKU_AGENT: AGENT", "KIOKU_HOME: HOME_DIR", "env: {"] {
        assert!(!text.contains(gone), "{gone}");
    }
    assert!(!text.contains("\"SIGTERM\""));
    assert!(
        !text.contains('@'),
        "a mark of the template stayed in the text"
    );
    Ok(())
}

// every call of the hook pushes the opening, the program is run once for each session with who calls and the house in its
// words, the folder
// of the plugin and the folder and the session on its input, and the text is what `kioku hook opencode session-start` says.
#[test]
fn every_call_pushes_the_opening_and_each_session_runs_the_program_once() -> TestResult {
    if !node_is_here("every_call_pushes_the_opening") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let count = rig.sandbox.root().join("count");
    std::fs::create_dir_all(&count)?;
    let c = count.display().to_string();
    let real = rig.installed.exe().display().to_string();
    let spy = script(
        &count,
        "kioku",
        &format!(
            "echo x >>{c}/n\necho \"$*\" >>{c}/env\npwd >>{c}/pwd\ncat >{c}/in.$$\nexec {real} \"$@\" <{c}/in.$$"
        ),
    )?;
    let run = Run::new(&rig, &spy, "30000")?;
    let result = run.calls(&["s1", "s1", "s2", "s1"], false)?;
    assert_calm(&result, 4);
    let opening = rig
        .call(&["hook", "opencode", "session-start"])
        .agent("bo")
        .dir(&run.place)
        .stdin(
            serde_json::json!({ "cwd": run.place.display().to_string(), "sessionID": "s1" })
                .to_string()
                .as_bytes(),
        )
        .run()?;
    let expected = serde_json::from_str::<Value>(&opening.stdout)?["additionalContext"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(!expected.is_empty());
    for call in 0..4 {
        assert_eq!(text_of(&result, call), expected, "call {call}");
    }
    assert_eq!(std::fs::read_to_string(count.join("n"))?.lines().count(), 2);
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    let env = std::fs::read_to_string(count.join("env"))?;
    assert!(
        env.lines()
            .all(|line| line == format!("hook opencode session-start --agent bo --home {house}"))
            && env.lines().count() == 2,
        "{env}"
    );
    let place = std::fs::canonicalize(&run.place)?.display().to_string();
    let pwd = std::fs::read_to_string(count.join("pwd"))?;
    assert!(
        pwd.lines().all(|line| line == place) && pwd.lines().count() == 2,
        "{pwd}"
    );
    let mut inputs: Vec<Value> = Vec::new();
    for entry in std::fs::read_dir(&count)? {
        let path = entry?.path();
        if path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("in."))
        {
            inputs.push(serde_json::from_str(&std::fs::read_to_string(path)?)?);
        }
    }
    inputs.sort_by_key(ToString::to_string);
    let place_text = run.place.display().to_string();
    assert_eq!(
        inputs,
        [
            serde_json::json!({ "cwd": place_text, "sessionID": "s1" }),
            serde_json::json!({ "cwd": place_text, "sessionID": "s2" }),
        ]
    );
    Ok(())
}

// three calls at once from one session run the program once: the promise is kept before it is waited for.
#[test]
fn three_calls_at_once_from_one_session_run_the_program_once() -> TestResult {
    if !node_is_here("three_calls_at_once") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let count = rig.sandbox.root().join("count");
    std::fs::create_dir_all(&count)?;
    let real = rig.installed.exe().display().to_string();
    let spy = script(
        &count,
        "kioku",
        &format!(
            "echo x >>{}/n\nsleep 0.3\nexec {real} \"$@\"",
            count.display()
        ),
    )?;
    let run = Run::new(&rig, &spy, "30000")?;
    let result = run.calls(&["s1", "s1", "s1"], true)?;
    assert_calm(&result, 3);
    assert_eq!(std::fs::read_to_string(count.join("n"))?.lines().count(), 1);
    assert_eq!(text_of(&result, 0), text_of(&result, 1));
    assert_eq!(text_of(&result, 1), text_of(&result, 2));
    assert_ne!(text_of(&result, 0), NO_ANSWER);
    Ok(())
}

// a program that is missing, that cannot start, that exits with another status, that says no JSON or another JSON gives
// the constant, never an exception, and a failure is kept like any other text: it is not tried again.
#[test]
fn every_failure_is_the_constant_and_is_not_tried_again() -> TestResult {
    if !node_is_here("every_failure_is_the_constant") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let bin = rig.sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    let counted = format!("echo x >>{}/n", bin.display());
    let programs = [
        ("missing", bin.join("nowhere").display().to_string()),
        ("a folder", bin.display().to_string()),
        (
            "no JSON",
            script(
                &bin,
                "nojson",
                &format!("{counted}\necho 'this is not json'"),
            )?,
        ),
        (
            "another JSON",
            script(&bin, "other", &format!("{counted}\necho '{{\"x\": 1}}'"))?,
        ),
        (
            "an empty text",
            script(
                &bin,
                "empty",
                &format!("{counted}\necho '{{\"additionalContext\": \"\"}}'"),
            )?,
        ),
        (
            "a number",
            script(
                &bin,
                "number",
                &format!("{counted}\necho '{{\"additionalContext\": 5}}'"),
            )?,
        ),
        (
            "a list",
            script(
                &bin,
                "list",
                &format!("{counted}\necho '{{\"additionalContext\": [\"a\", \"b\"]}}'"),
            )?,
        ),
        (
            "an object with a length",
            script(
                &bin,
                "object",
                &format!("{counted}\necho '{{\"additionalContext\": {{\"length\": 3}}}}'"),
            )?,
        ),
        (
            "status 3",
            script(&bin, "three", &format!("{counted}\nexit 3"))?,
        ),
    ];
    for (name, program) in programs {
        std::fs::write(bin.join("n"), "")?;
        let run = Run::new(&rig, &program, "30000")?;
        let result = run.calls(&["s1", "s1"], false)?;
        assert_calm(&result, 2);
        assert_eq!(text_of(&result, 0), NO_ANSWER, "{name}");
        assert_eq!(text_of(&result, 1), NO_ANSWER, "{name}");
        let launched = std::fs::read_to_string(bin.join("n"))?.lines().count();
        assert!(launched <= 1, "{name}: launched {launched} times");
    }
    Ok(())
}

// a letter of several bytes cut between two pieces of the output arrives whole.
#[test]
fn a_letter_cut_between_two_pieces_arrives_whole() -> TestResult {
    if !node_is_here("a_letter_cut_between_two_pieces") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let bin = rig.sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    let program = script(
        &bin,
        "pieces",
        "printf '{\"additionalContext\":\"caf\\303'\nsleep 0.3\nprintf '\\251 open\"}\\n'",
    )?;
    let run = Run::new(&rig, &program, "30000")?;
    let result = run.calls(&["s1"], false)?;
    assert_calm(&result, 1);
    assert_eq!(text_of(&result, 0), "caf\u{e9} open");
    Ok(())
}

/// Whether a process is gone, looked at for up to three seconds: the folder of `/proc` for its number does not exist,
/// or, on a system without `/proc` (macOS), `kill -0` cannot reach it.
fn is_gone(pid: &str) -> bool {
    let started = Instant::now();
    let has_proc = Path::new("/proc/self").exists();
    while started.elapsed() < Duration::from_secs(3) {
        let gone = if has_proc {
            !Path::new("/proc").join(pid).exists()
        } else {
            Command::new("kill")
                .args(["-0", pid])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| !status.success())
        };
        if gone {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

// a program that does not end is killed at the wait (put here at 1000 ms, and the call comes back before 1500: not at twice the wait) and the constant is given; one that ignores
// the signal TERM does not stay alive either, because the plugin kills with KILL.
#[test]
fn a_program_that_does_not_end_is_killed_at_the_wait() -> TestResult {
    if !node_is_here("a_program_that_does_not_end") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let bin = rig.sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    for (name, trap) in [("hangs", ""), ("deaf", "trap '' TERM\n")] {
        let pid = bin.join(format!("{name}.pid"));
        let program = script(
            &bin,
            name,
            &format!("echo $$ >{}\n{trap}exec sleep 40", pid.display()),
        )?;
        let run = Run::new(&rig, &program, "1000")?;
        let result = run.calls(&["s1"], false)?;
        assert_calm(&result, 1);
        assert_eq!(text_of(&result, 0), NO_ANSWER, "{name}");
        let took = result["calls"][0]["ms"].as_u64().unwrap_or(0);
        assert!((950..1500).contains(&took), "{name}: {took} ms");
        let number = std::fs::read_to_string(&pid)?;
        assert!(
            is_gone(number.trim()),
            "{name}: the process {number} stayed alive"
        );
    }
    Ok(())
}

// something that breaks inside the plugin (here, an event with no list to push the text in) never throws out of the hook:
// the call to the model goes on.
#[test]
fn a_failure_inside_the_plugin_never_throws() -> TestResult {
    if !node_is_here("a_failure_inside_the_plugin") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let run = Run::new(&rig, &rig.installed.exe().display().to_string(), "30000")?;
    let result = run.calls_with(&["s1", "s2"], false, true)?;
    assert_eq!(result["id"], "kioku", "{result}");
    assert!(result["setup_error"].is_null(), "{result}");
    assert_eq!(
        result["calls"].as_array().map(Vec::len),
        Some(2),
        "{result}"
    );
    for call in result["calls"].as_array().into_iter().flatten() {
        assert!(call.get("threw").is_none(), "{call}");
    }
    Ok(())
}

// the program gets the environment of the process as it is: the plugin does not start it with an environment of its own
// and puts no variable of Kioku in it.
#[test]
fn the_program_gets_the_environment_of_the_process() -> TestResult {
    if !node_is_here("the_program_gets_the_environment") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let seen = rig.sandbox.root().join("seen");
    std::fs::create_dir_all(&seen)?;
    let real = rig.installed.exe().display().to_string();
    let spy = script(
        &seen,
        "kioku",
        &format!(
            "echo \"$KIOKU_TEST_MARK ${{KIOKU_AGENT:-none}} ${{KIOKU_HOME:-none}}\" >{}/env\nexec {real} \"$@\"",
            seen.display()
        ),
    )?;
    let run = Run::new(&rig, &spy, "30000")?;
    let result = run.calls(&["s1"], false)?;
    assert_calm(&result, 1);
    assert_eq!(
        std::fs::read_to_string(seen.join("env"))?,
        "present none none\n"
    );
    Ok(())
}

// a big opening arrives whole: the plugin reads until the output is closed and not until the process ends, and the
// program here ends as soon as it has written it.
#[test]
fn a_big_opening_arrives_whole() -> TestResult {
    if !node_is_here("a_big_opening_arrives_whole") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let bin = rig.sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    let program = script(
        &bin,
        "big",
        "printf '{\"additionalContext\":\"'\nhead -c 900000 /dev/zero | tr '\\000' a\nprintf '\"}\\n'",
    )?;
    let run = Run::new(&rig, &program, "30000")?;
    let result = run.calls(&["s1"], false)?;
    assert_calm(&result, 1);
    assert_eq!(text_of(&result, 0), "a".repeat(900_000));
    Ok(())
}

// the plugin reads until the output is closed and not until the program ends: here the program ends at once and a process
// that it left behind says the rest of the opening later, and the text arrives whole.
#[test]
fn the_rest_of_the_opening_that_comes_after_the_program_ends_arrives() -> TestResult {
    if !node_is_here("the_rest_of_the_opening") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let bin = rig.sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    let program = script(
        &bin,
        "late",
        "printf '{\"additionalContext\":\"first part, '\n(sleep 0.5; printf 'second part\"}\\n') &\nexit 0",
    )?;
    let run = Run::new(&rig, &program, "30000")?;
    let result = run.calls(&["s1"], false)?;
    assert_calm(&result, 1);
    assert_eq!(text_of(&result, 0), "first part, second part");
    Ok(())
}

// the plugin tells the terminal of OpenCode who calls and where the house is: the hook `create.before` of the shell puts
// `KIOKU_AGENT` and `KIOKU_HOME`, the agent and the house the plugin was written for, in the environment of the command,
// and a variable that the environment already has is not changed. Without `node` the test reads the text and says so.
#[test]
fn the_terminal_of_opencode_gets_who_calls_and_where() -> TestResult {
    let rig = Rig::new(false)?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    let run = Run::new(&rig, "/nowhere/kioku", "30000")?;
    if !node_is_here("the_terminal_of_opencode") {
        let text = std::fs::read_to_string(&run.plugin)?;
        assert_eq!(text.matches("ctx.shell.hook(\"create.before\"").count(), 1);
        return Ok(());
    }
    let empty = run.shell_env("{}")?;
    assert_eq!(empty["registered"], serde_json::json!(["context"]));
    assert_eq!(
        empty["shell_registered"],
        serde_json::json!(["create.before"])
    );
    assert_eq!(
        empty["shell_env"],
        serde_json::json!({"KIOKU_AGENT": "bo", "KIOKU_HOME": house})
    );
    let own_agent = run.shell_env("{\"KIOKU_AGENT\": \"mine\", \"PATH\": \"/x\"}")?;
    assert_eq!(
        own_agent["shell_env"],
        serde_json::json!({"KIOKU_AGENT": "mine", "PATH": "/x", "KIOKU_HOME": house})
    );
    let both = run.shell_env("{\"KIOKU_AGENT\": \"mine\", \"KIOKU_HOME\": \"/mine\"}")?;
    assert_eq!(
        both["shell_env"],
        serde_json::json!({"KIOKU_AGENT": "mine", "KIOKU_HOME": "/mine"})
    );
    Ok(())
}
