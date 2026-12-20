//! Helpers for the tests that run the plugin of `OpenCode` with `node` and a fake `ctx` (see `plugin_harness.mjs`).
#![allow(dead_code, reason = "each test file uses its own part of the helper")]
#![allow(
    clippy::indexing_slicing,
    reason = "a missing key of a JSON value is a failure of the test, and it says where"
)]

use crate::hookup::Rig;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// The plugin as shown for `bo`, and the executable that it names.
pub fn plugin_of(rig: &Rig) -> Result<(String, String), Box<dyn std::error::Error>> {
    let shown = rig.show("opencode", "bo")?;
    Ok((shown.block("plugin")?.body.clone(), shown.exe))
}

/// The whole path of `node` in the search path of the test. The harness runs with a search path of `/usr/bin:/bin`,
/// where macOS has no `node`, so it is started by this path.
pub fn node_path() -> PathBuf {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|folder| folder.join("node"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from("node"))
}

/// Whether `node` can be run here; when it cannot, says so on the errors, because a test that passes without running
/// the plugin must not do it in silence.
pub fn node_is_here(test: &str) -> bool {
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
pub struct Run {
    pub dir: PathBuf,
    pub plugin: PathBuf,
    pub place: PathBuf,
}

impl Run {
    pub fn new(rig: &Rig, exe: &str, wait: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let (text, shown) = plugin_of(rig)?;
        let edited = text
            .replace(&format!("\"{shown}\""), &format!("\"{exe}\""))
            .replace("const WAIT_MS = 30000", &format!("const WAIT_MS = {wait}"));
        Self::with_text(rig, &edited)
    }

    /// A folder for one run of the plugin whose whole text is `text`.
    pub fn with_text(rig: &Rig, text: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = rig.sandbox.root().join("plugin-run");
        std::fs::create_dir_all(&dir)?;
        let place = rig.sandbox.house().join("projects").join("app");
        std::fs::create_dir_all(&place)?;
        let plugin = dir.join("kioku.mjs");
        std::fs::write(&plugin, text)?;
        Ok(Self { dir, plugin, place })
    }

    /// Runs the harness with `steps` (a JSON list, see `plugin_harness.mjs`) and the variables `vars`, and gives what it
    /// says.
    pub fn steps(
        &self,
        steps: &Value,
        vars: &[(&str, &str)],
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let mut node = self.node(&[]);
        node.env("HARNESS_STEPS", steps.to_string());
        for (name, value) in vars {
            node.env(name, value);
        }
        let done = node.output()?;
        assert!(done.status.success(), "{done:?}");
        Ok(serde_json::from_slice(&done.stdout)?)
    }

    /// Runs the harness with the sessions that call, one after the other or all at once.
    pub fn calls(
        &self,
        sessions: &[&str],
        at_once: bool,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        self.calls_with(sessions, at_once, false)
    }

    /// The same, with an event that has no list to push the text in when `broken` is true.
    pub fn calls_with(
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
    pub fn node(&self, sessions: &[&str]) -> Command {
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
    pub fn shell_env(&self, env: &str) -> Result<Value, Box<dyn std::error::Error>> {
        self.shell_env_in(env, None)
    }

    /// The same, with `session` as the session of the event when there is one.
    pub fn shell_env_in(
        &self,
        env: &str,
        session: Option<&str>,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let mut node = self.node(&[]);
        node.env("HARNESS_SHELL_ENV", env);
        if let Some(name) = session {
            node.env("HARNESS_SHELL_SESSION", name);
        }
        let done = node.output()?;
        assert!(done.status.success(), "{done:?}");
        Ok(serde_json::from_slice(&done.stdout)?)
    }
}

/// A script of `sh` with mode 755 inside `dir`. It is started once, with a variable that makes it end at once, until the
/// system stops answering "text file busy": a process that another test starts while the file is open for writing keeps
/// it open until it starts its own program, and a start in that time is refused.
pub fn script(dir: &Path, name: &str, body: &str) -> Result<String, Box<dyn std::error::Error>> {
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
pub fn text_of(result: &Value, call: usize) -> String {
    result["calls"][call]["system"]
        .as_array()
        .and_then(|list| list.last())
        .and_then(|part| part["text"].as_str())
        .unwrap_or("<no text>")
        .to_owned()
}

/// Checks that the hook registered is only `context` and that no call threw or pushed anything but one text.
pub fn assert_calm(result: &Value, calls: usize) {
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

/// The texts that a step of context left in the list of the system, after the one that was there before.
pub fn texts_of(step: &Value) -> Vec<String> {
    step["system"]
        .as_array()
        .into_iter()
        .flatten()
        .skip(1)
        .filter_map(|part| part["text"].as_str().map(str::to_owned))
        .collect()
}

/// The plugin of `OpenCode` 1.x for `bo` in the house of `rig`, with `exe` as the program: the template of the program
/// with each mark replaced as `kioku setup` replaces it.
pub fn v1_text(rig: &Rig, exe: &str) -> Result<String, Box<dyn std::error::Error>> {
    let template = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hookup_opencode_plugin_v1.js"),
    )?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    Ok(template
        .replace("@EXE@", &serde_json::to_string(exe)?)
        .replace("@AGENT@", "\"bo\"")
        .replace("@HOME@", &serde_json::to_string(&house)?)
        .replace("@WAIT_COMPACT@", "30000")
        .replace("@WAIT_END@", "5000")
        .replace("@WAIT_REMINDER@", "5000")
        .replace("@WAIT@", "30000")
        .replace(
            "@MISSING@",
            &serde_json::to_string(crate::hookup::NO_ANSWER)?,
        ))
}
