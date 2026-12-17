//! The settings of Claude Code that `kioku admin hookup claude-code` shows: the events, the groups and their matchers, the
//! timeout of each moment, each hook as the program and its words with the agent and the house, no fallback, and none of
//! the fields that would make a failed hook stop an action.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{Rig, commands};
use serde_json::{Value, json};

/// The settings of `bo` as the hookup shows them, with the program that runs and the house of the rig.
fn settings(rig: &Rig) -> Result<(Value, String, String), Box<dyn std::error::Error>> {
    let shown = rig.show("claude-code", "bo")?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    Ok((shown.block("settings")?.json()?, shown.exe, house))
}

// only the key `hooks`, with the five events that deliver something and none other (`PostCompact` delivers nothing).
#[test]
fn only_the_events_that_deliver_something_are_tied() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, _, _) = settings(&rig)?;
    let keys: Vec<&String> = value.as_object().ok_or("an object")?.keys().collect();
    assert_eq!(keys, ["hooks"]);
    let events: Vec<&String> = value["hooks"]
        .as_object()
        .ok_or("an object")?
        .keys()
        .collect();
    assert_eq!(
        events,
        [
            "PostToolBatch",
            "SessionEnd",
            "SessionStart",
            "Stop",
            "UserPromptSubmit"
        ]
    );
    let text = value.to_string();
    assert!(!text.contains("PostCompact"));
    for banned in [
        "onFailure",
        "async",
        "asyncRewake",
        "shell",
        "enabled",
        "block",
    ] {
        assert!(!text.contains(banned), "{banned}");
    }
    Ok(())
}

// each moment is one group with one hook {type, command, args, timeout}: `SessionStart` has three groups in their order,
// the first with its matcher and the other two with no `matcher` key at all, and the others have no matcher.
#[test]
fn each_moment_is_a_group_with_its_program_its_words_and_its_timeout() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, house) = settings(&rig)?;
    let hook = |moment: &str, seconds: u64| {
        json!({
            "type": "command",
            "command": exe,
            "args": ["hook", "claude-code", moment, "--agent", "bo", "--home", house],
            "timeout": seconds,
        })
    };
    assert_eq!(
        value["hooks"]["Stop"],
        json!([{ "hooks": [hook("stop", 10)] }])
    );
    assert_eq!(
        value["hooks"]["UserPromptSubmit"],
        json!([{ "hooks": [hook("user-prompt-submit", 10)] }])
    );
    assert_eq!(
        value["hooks"]["PostToolBatch"],
        json!([{ "hooks": [hook("post-tool-batch", 10)] }])
    );
    assert_eq!(
        value["hooks"]["SessionEnd"],
        json!([{ "hooks": [hook("session-end", 5)] }])
    );
    let start = value["hooks"]["SessionStart"].as_array().ok_or("a list")?;
    assert_eq!(start.len(), 3);
    let keys: Vec<Vec<&String>> = start
        .iter()
        .map(|group| {
            group
                .as_object()
                .map_or_else(Vec::new, |o| o.keys().collect())
        })
        .collect();
    assert_eq!(
        keys,
        [vec!["hooks", "matcher"], vec!["hooks"], vec!["hooks"]]
    );
    assert_eq!(start[0]["matcher"], "startup|clear");
    assert_eq!(start[0]["hooks"], json!([hook("session-start", 30)]));
    assert!(start[1].get("matcher").is_none());
    assert_eq!(
        start[1]["hooks"],
        json!([hook("session-start-compact", 30)])
    );
    assert!(start[2].get("matcher").is_none());
    assert_eq!(start[2]["hooks"], json!([hook("session-env", 5)]));
    for group in start {
        assert_eq!(group["hooks"].as_array().map(Vec::len), Some(1));
        let names: Vec<&String> = group["hooks"][0]
            .as_object()
            .ok_or("an object")?
            .keys()
            .collect();
        assert_eq!(names, ["type", "command", "args", "timeout"]);
    }
    Ok(())
}

// no hook has a fallback: the program is the whole `command`, and nothing after it runs when it is missing.
#[test]
fn no_hook_has_a_fallback() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, _) = settings(&rig)?;
    let text = value.to_string();
    for banned in ["printf", "||", "systemMessage", "hookSpecificOutput"] {
        assert!(!text.contains(banned), "{banned}: {text}");
    }
    let programs: Vec<&str> = value["hooks"]
        .as_object()
        .ok_or("an object")?
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|group| group["hooks"].as_array())
        .flatten()
        .filter_map(|hook| hook["command"].as_str())
        .collect();
    assert_eq!(programs.len(), 7);
    assert!(
        programs.iter().all(|program| *program == exe),
        "{programs:?}"
    );
    Ok(())
}

// the notes: the block is added and the file is not replaced, the first version leaves before, and `SessionEnd` has its
// timeout in the settings.
#[test]
fn the_notes_say_to_add_and_what_to_take_out() -> TestResult {
    let rig = Rig::new(true)?;
    let shown = rig.show("claude-code", "bo")?;
    let merge = shown.note_with("do not replace")?;
    assert!(
        merge.split_whitespace().any(|word| word == "add"),
        "{merge}"
    );
    shown.note_with("first version")?;
    shown.note_with("SessionEnd")?;
    let mcp = shown.block("mcp")?;
    assert!(
        mcp.place.contains(".mcp.json") && mcp.place.contains("approve"),
        "{}",
        mcp.place
    );
    Ok(())
}

// with another agent every hook says that agent.
#[test]
fn another_agent_is_in_every_hook() -> TestResult {
    let rig = Rig::new(false)?;
    let shown = rig.show("claude-code", "ana")?;
    let found = commands(&shown.block("settings")?.json()?);
    let hooks: Vec<&String> = found
        .iter()
        .map(|(command, _)| command)
        .filter(|c| c.contains(" hook claude-code "))
        .collect();
    assert_eq!(hooks.len(), 7);
    assert!(hooks.iter().all(|c| c.contains(" --agent ana --home ")));
    Ok(())
}
