//! The block `mcp` of each platform starts the program for assistants by its whole path with the agent and the house in its
//! environment and nothing else, and a server started with only what the block says answers `initialize` and runs a
//! command with the agent of the settings. The program for assistants is not built by `cargo test -p kioku-cli`: these
//! tests fail with `build the workspace first` when it is not next to the executable.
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
use hookup::Rig;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

/// Starts the server with what the block says (and nothing else but a `PATH` and a `HOME`), asks it for `list` and gives
/// the answer to `initialize` and the one to the call.
fn ask(
    rig: &Rig,
    command: &[String],
    env: &Value,
) -> Result<(Value, Value), Box<dyn std::error::Error>> {
    let mut server = Command::new(&command[0]);
    server
        .args(&command[1..])
        .env_clear()
        .env("PATH", "")
        .env("HOME", rig.sandbox.user_home())
        .current_dir(rig.sandbox.outside())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for (name, value) in env.as_object().ok_or("an environment")? {
        server.env(name, value.as_str().ok_or("a text")?);
    }
    let mut child = server.spawn()?;
    let mut stdin = child.stdin.take().ok_or("a pipe")?;
    let stdout = child.stdout.take().ok_or("a pipe")?;
    let (send, receive) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let read = |id: u64| -> Result<Value, Box<dyn std::error::Error>> {
        loop {
            let line = receive.recv_timeout(Duration::from_secs(30))?;
            if let Ok(value) = serde_json::from_str::<Value>(&line)
                && value["id"] == id
            {
                return Ok(value);
            }
        }
    };
    let say = |stdin: &mut std::process::ChildStdin, value: &Value| -> std::io::Result<()> {
        writeln!(stdin, "{value}")?;
        stdin.flush()
    };
    say(
        &mut stdin,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "by-hand", "version": "0"}}}),
    )?;
    let init = read(1)?;
    say(
        &mut stdin,
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )?;
    say(
        &mut stdin,
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "memory_command", "arguments": {"words": ["list", "--all"]}}}),
    )?;
    let call = read(2)?;
    drop(stdin);
    child.kill().ok();
    child.wait().ok();
    Ok((init, call))
}

// the block of each platform has the whole path of the program for assistants and its environment has the two variables
// and no other; the server started with only that answers and runs `kioku list` with the agent of the settings.
#[test]
fn the_block_starts_a_server_that_runs_a_command() -> TestResult {
    let rig = Rig::new(true)?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    let mcp = rig.installed.mcp().display().to_string();
    let terminal = rig
        .call(&["list", "--all"])
        .agent("bo")
        .dir(&rig.sandbox.outside())
        .run()?;
    for (platform, agent) in [
        ("claude-code", "bo"),
        ("antigravity", "ana"),
        ("opencode", "tia"),
    ] {
        let shown = rig.show(platform, agent)?;
        let block = shown.block("mcp")?.json()?;
        let env = json!({ "KIOKU_AGENT": agent, "KIOKU_HOME": house });
        let (command, found) = if platform == "opencode" {
            let server = &block["mcp"]["servers"]["kioku"];
            assert_eq!(
                block["mcp"]["servers"]
                    .as_object()
                    .map(serde_json::Map::len),
                Some(1)
            );
            assert_eq!(server["type"], "local");
            assert_eq!(server.as_object().map(serde_json::Map::len), Some(3));
            (
                vec![server["command"][0].as_str().unwrap_or_default().to_owned()],
                server["environment"].clone(),
            )
        } else {
            let server = &block["mcpServers"]["kioku"];
            assert_eq!(block.as_object().map(serde_json::Map::len), Some(1));
            assert_eq!(server["args"], json!([]));
            assert_eq!(server.as_object().map(serde_json::Map::len), Some(3));
            (
                vec![server["command"].as_str().unwrap_or_default().to_owned()],
                server["env"].clone(),
            )
        };
        assert_eq!(command, std::slice::from_ref(&mcp), "{platform}");
        assert_eq!(found, env, "{platform}");
        let (init, call) = ask(&rig, &command, &found)?;
        assert!(init["result"].is_object(), "{platform}: {init}");
        assert!(
            !call["result"]["isError"].as_bool().unwrap_or(false),
            "{platform}: {call}"
        );
        if platform == "claude-code" {
            let said = call["result"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            assert_eq!(
                said, terminal.stdout,
                "the server and the terminal say different things"
            );
        }
    }
    Ok(())
}

// a server started without the agent runs nothing: the settings could not do without it, and they never do.
#[test]
fn the_agent_is_in_the_environment_of_every_block() -> TestResult {
    let rig = Rig::new(true)?;
    for platform in ["claude-code", "antigravity", "opencode"] {
        let block = rig.show(platform, "bo")?.block("mcp")?.json()?.to_string();
        assert!(
            block.contains("\"KIOKU_AGENT\":\"bo\""),
            "{platform}: {block}"
        );
        assert!(block.contains("\"KIOKU_HOME\":"), "{platform}: {block}");
        assert!(!block.contains("KIOKU_SESSION"), "{platform}: {block}");
    }
    Ok(())
}
