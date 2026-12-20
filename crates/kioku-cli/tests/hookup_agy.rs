//! The settings of Antigravity that `kioku admin hookup antigravity` shows: one group `kioku`, the four events with their
//! timeouts, the matcher of `PreToolUse`, and each command a line with the program and the house in double quotes and
//! the words of `kioku hook`, with no answer that stands in for the program.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, commands, sh};
use serde_json::{Value, json};

const ALLOW: &str = "{\"decision\":\"allow\"}";

fn setting(rig: &Rig, agent: &str) -> Result<(Value, String, String), Box<dyn std::error::Error>> {
    let shown = rig.show("antigravity", agent)?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    Ok((shown.block("hooks")?.json()?, shown.exe, house))
}

// one group named `kioku` with the four events and no other, no `enabled`, and each hook is {type, command, timeout}.
#[test]
fn one_group_with_four_events_and_their_timeouts() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, house) = setting(&rig, "bo")?;
    assert_eq!(
        value
            .as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["kioku".to_owned()])
    );
    let events: Vec<&String> = value["kioku"]
        .as_object()
        .ok_or("an object")?
        .keys()
        .collect();
    assert_eq!(
        events,
        ["PreInvocation", "PreToolUse", "SessionStart", "Stop"]
    );
    let text = value.to_string();
    for banned in [
        "enabled",
        "onFailure",
        "async",
        "PostToolUse",
        "PostInvocation",
    ] {
        assert!(!text.contains(banned), "{banned}");
    }
    let hook = |moment: &str, seconds: u64| json!({ "type": "command", "command": format!("\"{exe}\" hook antigravity {moment} --agent bo --home \"{house}\""), "timeout": seconds });
    assert_eq!(
        value["kioku"]["SessionStart"],
        json!([hook("session-start", 30)])
    );
    assert_eq!(
        value["kioku"]["PreInvocation"],
        json!([hook("pre-invocation", 10)])
    );
    assert_eq!(
        value["kioku"]["PreToolUse"],
        json!([{ "matcher": "run_command", "hooks": [hook("pre-tool-use", 10)] }])
    );
    assert_eq!(value["kioku"]["Stop"], json!([hook("stop", 10)]));
    Ok(())
}

// with the program in its place each line exits with 0 and says what the program says, and `pre-tool-use` lets a plain
// command run; with the program missing nothing stands in for it: the line fails and says nothing on the standard
// output, which Antigravity logs and ignores.
#[test]
fn each_line_says_what_the_program_says_and_nothing_stands_in_for_it() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, _) = setting(&rig, "bo")?;
    let dir = rig.sandbox.house();
    let input = json!({
        "cwd": dir.join("projects").join("app").display().to_string(), "conversationId": "conv-1",
        "hookEventName": "PreToolUse", "toolCall": { "id": "t1", "name": "run_command", "args": { "CommandLine": "ls" } },
    })
    .to_string();
    let all = commands(&value);
    assert_eq!(all.len(), 4);
    for (command, _) in &all {
        let alive = sh(command, &dir, &[], input.as_bytes())?;
        assert_eq!(alive.code, 0, "{command}: {alive:?}");
        assert!(alive.stderr.is_empty(), "{command}: {alive:?}");
        let said: Value = serde_json::from_str(&alive.stdout)?;
        assert!(said.is_object(), "{command}");
        if command.contains(" pre-tool-use ") {
            assert_eq!(alive.stdout.trim_end(), ALLOW, "{command}");
        }
        let missing = command.replace(&format!("\"{exe}\""), "\"/nowhere/kioku\"");
        let out = sh(&missing, &dir, &[], input.as_bytes())?;
        assert_ne!(out.code, 0, "{missing}: {out:?}");
        assert!(out.stdout.is_empty(), "{missing}: {out:?}");
    }
    Ok(())
}

// the command of `pre-tool-use` rewrites the order of the session with the agent and the house of its own command in front
// and the conversation of the chat: the terminal of Antigravity gets who calls and its session from the hook.
#[test]
fn the_hook_of_the_tool_gives_the_session_to_the_terminal() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, _, _) = setting(&rig, "bo")?;
    let found = commands(&value);
    let order = &found
        .iter()
        .find(|(command, _)| command.contains("antigravity pre-tool-use"))
        .ok_or("the command of pre-tool-use")?
        .0;
    let input = json!({
        "cwd": rig.sandbox.house().display().to_string(), "conversationId": "conv-9", "hookEventName": "PreToolUse",
        "toolCall": { "id": "t1", "name": "run_command", "args": { "CommandLine": "kioku session show" } },
    })
    .to_string();
    let out = sh(order, &rig.sandbox.house(), &[], input.as_bytes())?;
    assert_eq!(out.code, 0, "{out:?}");
    let said: Value = serde_json::from_str(&out.stdout)?;
    let line = said["overwrite"]["CommandLine"].as_str().ok_or("no line")?;
    let who = "[ -n \"${KIOKU_AGENT:-}\" ] || export KIOKU_AGENT='bo'\n[ -n \"${KIOKU_HOME:-}\" ] || export KIOKU_HOME='";
    assert!(line.starts_with(who), "{line}");
    assert!(
        line.ends_with("'\nexport KIOKU_SESSION=conv-9\nkioku session show"),
        "{line}"
    );
    Ok(())
}

// the notes: the block is added and the file is not replaced, the first version leaves before, and what was measured with
// the platform is said as measured: nothing is left that is said as not measured.
#[test]
fn the_notes_say_to_add_and_what_was_measured() -> TestResult {
    let rig = Rig::new(true)?;
    let shown = rig.show("antigravity", "ana")?;
    let merge = shown.note_with("do not replace")?;
    assert!(
        merge.split_whitespace().any(|word| word == "add"),
        "{merge}"
    );
    shown.note_with("first version")?;
    let measured = shown.note_with("measured with agy")?;
    assert!(measured.starts_with("measured with agy"), "{measured}");
    let empty = shown.note_with("{}")?;
    assert!(empty.starts_with("measured with agy"), "{empty}");
    let deny = shown.note_with("deny of another hook")?;
    assert!(deny.contains("allow"), "{deny}");
    assert!(
        shown.note_with("not measured").is_err(),
        "a note still says not measured: {:?}",
        shown.notes
    );
    let mcp = shown.block("mcp")?;
    assert!(mcp.place.contains("mcp_config.json"), "{}", mcp.place);
    Ok(())
}
