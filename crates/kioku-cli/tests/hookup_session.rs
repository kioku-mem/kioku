//! The session in the terminal of the agent of Claude Code: the third group of `SessionStart` runs a command that adds
//! one line `export KIOKU_SESSION=<id>` to the file of `CLAUDE_ENV_FILE`, only when the id is a session name, and the
//! session of the terminal is the one of the hooks. Nothing that comes in the input is ever run.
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
use hookup::{Rig, sh};

/// The command of the third group of `SessionStart`.
fn command(rig: &Rig) -> Result<String, Box<dyn std::error::Error>> {
    let shown = rig.show("claude-code", "bo")?;
    let value = shown.block("settings")?.json()?;
    let order = value["hooks"]["SessionStart"][2]["hooks"][0]["command"]
        .as_str()
        .ok_or("no third group")?
        .to_owned();
    assert!(
        order.contains("CLAUDE_ENV_FILE") && order.contains(">>"),
        "{order}"
    );
    assert!(!order.contains(" > "), "{order}");
    Ok(order)
}

/// Runs the command with `input` on its standard input and the file of the environment at `file` (or none), and gives
/// what was left in the file.
fn leaves(
    order: &str,
    dir: &std::path::Path,
    file: Option<&str>,
    input: &[u8],
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let canary = dir.join("ran");
    let mut env = Vec::new();
    if let Some(path) = file {
        env.push(("CLAUDE_ENV_FILE", path));
        std::fs::remove_file(path).ok();
    }
    let out = sh(order, dir, &env, input)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    assert!(!canary.exists(), "the input ran code");
    Ok(file.and_then(|path| std::fs::read_to_string(path).ok()))
}

// an id that is a session name is written, in one line that ends with a line break; every other id writes nothing, says
// nothing and exits with 0, and nothing in the id is run.
#[test]
fn only_an_id_that_is_a_session_name_is_written() -> TestResult {
    let rig = Rig::new(false)?;
    let order = command(&rig)?;
    let dir = rig.sandbox.outside();
    let file = dir.join("envfile").display().to_string();
    let full = "a".repeat(128);
    let over = "a".repeat(129);
    let good = [
        ("a plain id", "abc123".to_owned()),
        ("signs", "a-b_c-9".to_owned()),
        ("the longest", full),
    ];
    for (name, id) in good {
        let input = format!("{{\"session_id\":\"{id}\",\"cwd\":\"/x\",\"source\":\"startup\"}}");
        let left = leaves(&order, &dir, Some(&file), input.as_bytes())?;
        assert_eq!(left, Some(format!("export KIOKU_SESSION={id}\n")), "{name}");
    }
    let canary = dir.join("ran").display().to_string();
    let bad = [
        ("too long", format!("{{\"session_id\":\"{over}\"}}")),
        ("a dot", "{\"session_id\":\"a.b\"}".to_owned()),
        ("a space", "{\"session_id\":\"a b\"}".to_owned()),
        ("a quote", "{\"session_id\":\"a'b\"}".to_owned()),
        (
            "a substitution",
            format!("{{\"session_id\":\"$(touch {canary})\"}}"),
        ),
        (
            "backticks",
            format!("{{\"session_id\":\"`touch {canary}`\"}}"),
        ),
        ("a line break", "{\"session_id\":\"a\\nb\"}".to_owned()),
        ("an empty id", "{\"session_id\":\"\"}".to_owned()),
        ("no id", "{\"cwd\":\"/x\"}".to_owned()),
        ("not JSON", "this is not JSON".to_owned()),
        ("empty", String::new()),
    ];
    for (name, input) in bad {
        let left = leaves(&order, &dir, Some(&file), input.as_bytes())?;
        assert!(left.is_none_or(|text| text.is_empty()), "{name}");
    }
    assert_eq!(
        leaves(&order, &dir, None, b"{\"session_id\":\"abc123\"}")?,
        None
    );
    let empty = leaves(&order, &dir, Some(""), b"{\"session_id\":\"abc123\"}")?;
    assert!(empty.is_none(), "{empty:?}");
    Ok(())
}

// the line is added to the end of the file and does not replace it, and a second start adds a second line.
#[test]
fn the_line_is_added_and_not_replaced() -> TestResult {
    let rig = Rig::new(false)?;
    let order = command(&rig)?;
    let dir = rig.sandbox.outside();
    let file = dir.join("envfile");
    std::fs::write(&file, "export OTHER=1\n")?;
    let env = [("CLAUDE_ENV_FILE", file.to_str().ok_or("a path")?)];
    for _ in 0..2 {
        sh(&order, &dir, &env, b"{\"session_id\":\"abc123\"}")?;
    }
    assert_eq!(
        std::fs::read_to_string(&file)?,
        "export OTHER=1\nexport KIOKU_SESSION=abc123\nexport KIOKU_SESSION=abc123\n"
    );
    Ok(())
}

// the terminal and the hooks talk about the same session: what the terminal notes with the session of the file is what the
// hook of after a compact gives back for the same `session_id`, and not for another.
#[test]
fn the_terminal_and_the_hooks_share_the_session() -> TestResult {
    let rig = Rig::new(false)?;
    let order = command(&rig)?;
    let dir = rig.sandbox.outside();
    let file = dir.join("envfile");
    sh(
        &order,
        &dir,
        &[("CLAUDE_ENV_FILE", file.to_str().ok_or("a path")?)],
        b"{\"session_id\":\"sess-77\",\"cwd\":\"/x\"}",
    )?;
    let text = std::fs::read_to_string(&file)?;
    let session = text
        .trim()
        .strip_prefix("export KIOKU_SESSION=")
        .ok_or("a line")?
        .to_owned();
    assert_eq!(session, "sess-77");
    // the session reaches the command by the variable that the platform sets from the file
    let mut noted_run = std::process::Command::new(rig.installed.exe());
    noted_run
        .args(["session", "agree", "point", "text of the agreement"])
        .env_clear()
        .env("HOME", rig.sandbox.user_home())
        .env("KIOKU_HOME", rig.sandbox.house())
        .env("KIOKU_AGENT", "bo")
        .env("KIOKU_SESSION", &session)
        .current_dir(rig.sandbox.house());
    let done = noted_run.output()?;
    assert!(done.status.success(), "{done:?}");
    for (id, comes_back) in [("sess-77", true), ("sess-78", false)] {
        let input = serde_json::json!({
            "session_id": id, "cwd": rig.sandbox.house().display().to_string(),
            "hook_event_name": "SessionStart", "source": "compact",
        })
        .to_string();
        let out = rig
            .call(&["hook", "claude-code", "session-start-compact"])
            .agent("bo")
            .stdin(input.as_bytes())
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
        assert_eq!(
            out.stdout.contains("text of the agreement"),
            comes_back,
            "{id}: {out:?}"
        );
    }
    Ok(())
}
