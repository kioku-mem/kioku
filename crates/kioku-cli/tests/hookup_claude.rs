//! The settings of Claude Code that `kioku admin hookup claude-code` shows: the events, the groups and their matchers, the
//! timeout of each moment, the command of each moment with its two variables, the fallback of `session-start` and only
//! it, and none of the fields that would make a failed hook stop an action.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::TestResult;
use hookup::{FALLBACK_MESSAGE, NO_ANSWER, Rig, commands, sh};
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

// each moment is one group with one hook {type, command, timeout}: `SessionStart` has three groups in their order, the
// first two with their matcher and the third with no `matcher` key at all, and the others have no matcher.
#[test]
fn each_moment_is_a_group_with_its_command_and_its_timeout() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, house) = settings(&rig)?;
    let pre = format!("KIOKU_AGENT=bo KIOKU_HOME={house} {exe} hook claude-code");
    let hook = |moment: &str, seconds: u64| json!({ "type": "command", "command": format!("{pre} {moment}"), "timeout": seconds });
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
        [
            vec!["hooks", "matcher"],
            vec!["hooks", "matcher"],
            vec!["hooks"]
        ]
    );
    assert_eq!(start[0]["matcher"], "startup|clear");
    assert_eq!(start[1]["matcher"], "compact");
    assert_eq!(
        start[1]["hooks"],
        json!([hook("session-start-compact", 30)])
    );
    assert!(start[2].get("matcher").is_none());
    let timeouts: Vec<u64> = start
        .iter()
        .map(|g| g["hooks"][0]["timeout"].as_u64().unwrap_or(0))
        .collect();
    assert_eq!(timeouts, [30, 30, 5]);
    for group in start {
        assert_eq!(group["hooks"].as_array().map(Vec::len), Some(1));
        let names: Vec<&String> = group["hooks"][0]
            .as_object()
            .ok_or("an object")?
            .keys()
            .collect();
        assert_eq!(names, ["command", "timeout", "type"]);
        assert_eq!(group["hooks"][0]["type"], "command");
    }
    Ok(())
}

// only the command of `session-start` has a fallback, and it prints one line of JSON with the constant of the program and
// the fixed notice, byte for byte.
#[test]
fn only_the_opening_has_a_fallback_with_the_constant_of_the_program() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, house) = settings(&rig)?;
    let all = commands(&value);
    let with: Vec<&String> = all
        .iter()
        .map(|(command, _)| command)
        .filter(|c| c.contains("|| printf"))
        .collect();
    assert_eq!(with.len(), 1);
    let pre = format!(
        "KIOKU_AGENT=bo KIOKU_HOME={house} {exe} hook claude-code session-start || printf '%s\\n' '"
    );
    let command = with[0];
    let json = command
        .strip_prefix(&pre)
        .and_then(|rest| rest.strip_suffix('\''))
        .ok_or(command.as_str())?;
    let fallback: Value = serde_json::from_str(json)?;
    let mut keys: Vec<&String> = fallback.as_object().ok_or("an object")?.keys().collect();
    keys.sort();
    assert_eq!(keys, ["hookSpecificOutput", "systemMessage"]);
    assert_eq!(fallback["systemMessage"], FALLBACK_MESSAGE);
    assert_eq!(
        fallback["hookSpecificOutput"]["hookEventName"],
        "SessionStart"
    );
    assert_eq!(
        fallback["hookSpecificOutput"]["additionalContext"],
        NO_ANSWER
    );
    assert_eq!(
        fallback["hookSpecificOutput"]
            .as_object()
            .map(serde_json::Map::len),
        Some(2)
    );
    // the constant is the one that the program says when the house does not answer
    let said = rig
        .call(&["hook", "claude-code", "session-start"])
        .agent("bo")
        .no_home()
        .dir(&rig.sandbox.outside())
        .stdin(b"{}")
        .run()?;
    let said: Value = serde_json::from_str(&said.stdout)?;
    assert_eq!(
        said["hookSpecificOutput"]["additionalContext"],
        fallback["hookSpecificOutput"]["additionalContext"]
    );
    Ok(())
}

// the fallback speaks when the program is missing (127), cannot start (126) or the moment is written wrong (1): the
// command exits with 0 and says the same line. The other commands fail where it is seen.
#[test]
fn the_fallback_speaks_for_a_program_that_is_missing_or_cannot_start() -> TestResult {
    let rig = Rig::new(false)?;
    let (value, exe, _) = settings(&rig)?;
    let all = commands(&value);
    let opening = &all
        .iter()
        .find(|(c, _)| c.contains("|| printf"))
        .ok_or("a command")?
        .0;
    let dir = rig.sandbox.house();
    let good = sh(opening, &dir, &[], b"{}")?;
    assert_eq!(good.code, 0, "{good:?}");
    let plain = opening.replace(
        &format!("{exe} hook"),
        &format!("{} hook", rig.installed.dir.join("missing").display()),
    );
    let blocked = rig.installed.dir.join("blocked");
    std::fs::copy(&exe, &blocked)?;
    std::fs::set_permissions(
        &blocked,
        std::os::unix::fs::PermissionsExt::from_mode(0o644),
    )?;
    let cannot = opening.replace(
        &format!("{exe} hook"),
        &format!("{} hook", blocked.display()),
    );
    let wrong = opening.replace(
        "hook claude-code session-start ||",
        "hook claude-code sesion-start ||",
    );
    let mut lines = Vec::new();
    for (name, order) in [
        ("missing", plain),
        ("not executable", cannot),
        ("wrong moment", wrong),
    ] {
        let out = sh(&order, &dir, &[], b"{}")?;
        assert_eq!(out.code, 0, "{name}: {out:?}");
        assert_eq!(out.stdout.matches('\n').count(), 1, "{name}: {out:?}");
        let said: Value = serde_json::from_str(&out.stdout)?;
        assert_eq!(
            said["hookSpecificOutput"]["additionalContext"], NO_ANSWER,
            "{name}"
        );
        assert_eq!(said["systemMessage"], FALLBACK_MESSAGE, "{name}");
        lines.push(out.stdout);
    }
    assert!(lines.windows(2).all(|pair| pair[0] == pair[1]));
    let stop = &all
        .iter()
        .find(|(c, _)| c.ends_with(" stop"))
        .ok_or("a command")?
        .0;
    let failing = sh(
        &stop.replace(&format!("{exe} hook"), "/nowhere/kioku hook"),
        &dir,
        &[],
        b"{}",
    )?;
    assert_ne!(failing.code, 0, "{failing:?}");
    assert!(failing.stdout.is_empty(), "{failing:?}");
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

// with another agent the settings say that agent.
#[test]
fn another_agent_is_in_every_command() -> TestResult {
    let rig = Rig::new(false)?;
    let shown = rig.show("claude-code", "ana")?;
    let found = commands(&shown.block("settings")?.json()?);
    let hooks: Vec<&String> = found
        .iter()
        .map(|(command, _)| command)
        .filter(|c| c.starts_with("KIOKU_AGENT="))
        .collect();
    assert_eq!(hooks.len(), 6);
    assert!(
        hooks
            .iter()
            .all(|c| c.starts_with("KIOKU_AGENT=ana KIOKU_HOME="))
    );
    Ok(())
}
