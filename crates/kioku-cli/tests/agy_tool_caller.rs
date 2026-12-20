//! `kioku hook antigravity pre-tool-use` and the terminal of the agent: a line of the terminal that holds an order of Kioku
//! is approved with who calls and where the house is put in front of it, taken from the environment of the hook, and what
//! the line or the shell already says is respected. The lines are run by `sh`, as the platform runs them.
#![cfg(unix)]

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{CHAT, line, tool_input};
use harness::{Sandbox, TestResult};
use serde_json::{Value, json};
use std::error::Error;
use std::path::Path;
use tasks::ready;

/// The two lines that say who calls and where the house is, for a caller and a house.
fn who(agent: &str, house: &str) -> String {
    format!(
        "[ -n \"${{KIOKU_AGENT:-}}\" ] || export KIOKU_AGENT='{agent}'\n[ -n \"${{KIOKU_HOME:-}}\" ] || export KIOKU_HOME='{house}'\n"
    )
}

/// The answer of `pre-tool-use` to `command` for the hook of `agent` with `house` in its environment.
fn asked(
    sandbox: &Sandbox,
    (agent, house): (&str, &str),
    chat: Option<&str>,
    command: &str,
) -> Result<Value, Box<dyn Error>> {
    let input = tool_input(chat, command);
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-tool-use"])
        .agent(agent)
        .home_var(house)
        .dir(&sandbox.outside())
        .stdin(input.as_bytes())
        .run()?;
    line(&out)
}

/// The line that an answer says to run in the place of the one of the agent.
fn rewritten(answer: &Value) -> Result<String, Box<dyn Error>> {
    assert_eq!(answer.get("decision"), Some(&json!("allow")), "{answer}");
    let text = answer
        .pointer("/overwrite/CommandLine")
        .and_then(Value::as_str);
    Ok(text.ok_or("the line was not rewritten")?.to_owned())
}

/// Runs a line with `sh` and only the variables given, as the terminal of the platform does. The word `kioku` is a function
/// that says what it sees, so that what the line brings and what the hook put are told apart.
fn seen_by_kioku(order: &str, dir: &Path, env: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
    let function = "kioku() { echo \"$KIOKU_AGENT|$KIOKU_HOME|${KIOKU_SESSION-}\"; }";
    let out = hookup::sh(&format!("{function}\n{order}"), dir, env, b"")?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out.stdout.trim_end().to_owned())
}

// a line with an order of Kioku comes back with the agent and the house of the hook in front, and the session of the chat
// after them when the chat has a good one; a line without an order of Kioku is approved as it is; and run
// by `sh` with no variable the real program that was refused for lack of an agent answers `kioku ok`.
#[test]
fn a_line_with_an_order_of_kioku_carries_who_calls_and_where() -> TestResult {
    let (sandbox, _) = ready()?;
    let house = sandbox.house().display().to_string();
    let hook = ("bo", house.as_str());
    let plain = rewritten(&asked(&sandbox, hook, None, "kioku brief")?)?;
    assert_eq!(plain, format!("{}kioku brief", who("bo", &house)));
    let with_session = rewritten(&asked(
        &sandbox,
        hook,
        Some(CHAT),
        "cd /tmp && kioku session show",
    )?)?;
    let wanted = format!(
        "{}export KIOKU_SESSION={CHAT}\ncd /tmp && kioku session show",
        who("bo", &house)
    );
    assert_eq!(with_session, wanted);
    let other_order = rewritten(&asked(&sandbox, hook, Some(CHAT), "kioku brief")?)?;
    let wanted = format!(
        "{}[ -n \"${{KIOKU_SESSION:-}}\" ] || export KIOKU_SESSION='{CHAT}'\nkioku brief",
        who("bo", &house)
    );
    assert_eq!(other_order, wanted);
    assert_eq!(
        seen_by_kioku(&other_order, &sandbox.outside(), &[])?,
        format!("bo|{house}|{CHAT}")
    );
    for command in ["ls -la", "echo kioku brief", "grep -rn kioku /tmp"] {
        let answer = asked(&sandbox, hook, Some(CHAT), command)?;
        assert_eq!(answer, json!({"decision": "allow"}), "{command}");
    }

    let bin = sandbox.root().join("bin");
    std::fs::create_dir_all(&bin)?;
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_kioku"), bin.join("kioku"))?;
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let run = |order: &str, env: &[(&str, &str)]| {
        let mut all = vec![("PATH", path.as_str())];
        all.extend_from_slice(env);
        hookup::sh(order, &sandbox.outside(), &all, b"")
    };
    let before = run("kioku health", &[("KIOKU_HOME", &house)])?;
    assert_eq!(before.code, 2, "{before:?}");
    assert!(
        before.stderr.contains("KIOKU_AGENT is not set"),
        "{before:?}"
    );
    let after = run(
        &rewritten(&asked(&sandbox, hook, None, "kioku health")?)?,
        &[],
    )?;
    assert_eq!(after.code, 0, "{after:?}");
    assert!(after.stdout.starts_with("kioku ok"), "{after:?}");
    Ok(())
}

// what the line or the shell already says is respected: an assignment in the line, an `export` in the line and a variable
// that the shell already has win over the hook; a house with a quote in its name arrives whole; a hook that has no good
// agent leaves the line as it was; and a house that is not an absolute path is not given.
#[test]
fn what_the_command_or_the_shell_already_brings_is_respected() -> TestResult {
    let (sandbox, _) = ready()?;
    let outside = sandbox.outside();
    let odd = "/srv/it's a house";
    let hook = ("bo", odd);
    let carried = |command: &str, env: &[(&str, &str)]| -> Result<String, Box<dyn Error>> {
        let order = rewritten(&asked(&sandbox, hook, None, command)?)?;
        seen_by_kioku(&order, &outside, env)
    };
    assert_eq!(carried("kioku x", &[])?, format!("bo|{odd}|"));
    let own_agent = carried("KIOKU_AGENT=mine kioku x", &[])?;
    assert_eq!(own_agent, format!("mine|{odd}|"));
    let own_house = carried("export KIOKU_HOME=/mine; kioku x", &[])?;
    assert_eq!(own_house, "bo|/mine|");
    let preset = [("KIOKU_AGENT", "pre"), ("KIOKU_HOME", "/pre")];
    assert_eq!(carried("kioku x", &preset)?, "pre|/pre|");

    let input = tool_input(None, "kioku brief");
    let nobody = sandbox
        .kioku(&["hook", "antigravity", "pre-tool-use"])
        .stdin(input.as_bytes())
        .run()?;
    assert_eq!(line(&nobody)?, json!({"decision": "allow"}));
    for agent in ["", "Bo", "a'b"] {
        let answer = asked(&sandbox, (agent, odd), None, "kioku brief")?;
        assert_eq!(answer, json!({"decision": "allow"}), "agent {agent:?}");
    }
    let relative = rewritten(&asked(&sandbox, ("bo", "house"), None, "kioku x")?)?;
    let only_agent = "[ -n \"${KIOKU_AGENT:-}\" ] || export KIOKU_AGENT='bo'\nkioku x";
    assert_eq!(relative, only_agent);
    Ok(())
}
