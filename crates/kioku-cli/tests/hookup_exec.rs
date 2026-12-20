//! The hooks of Claude Code in the executable form: `command` is the program and `args` its words, which Claude Code starts
//! without a shell on every system. There is no variable in front, no fallback of `printf` and no script: the agent and
//! the house go as `--agent` and `--home`, and the house only when it is not the folder of the user, where the program
//! finds it by itself. A path with a space fits, in the hooks and in the block of the program for assistants. The hooks of
//! Codex are lines that a shell runs instead, with the program and the house between double quotes.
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
use hookup::{Rig, copy_settled};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Every hook of a block of settings: the objects of the lists under `hooks`, in order.
fn hooks_of(settings: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    for groups in settings["hooks"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
    {
        for group in groups.as_array().into_iter().flatten() {
            found.extend(group["hooks"].as_array().into_iter().flatten().cloned());
        }
    }
    found
}

/// The words of a hook, as text.
fn words(hook: &Value) -> Vec<String> {
    hook["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

// every hook is {type, command, args, timeout}: the command is the program, the words are `hook`, the platform, the moment,
// `--agent` and `--home` with the house, and nothing in them is a variable, a fallback or a script.
#[test]
fn every_hook_is_the_program_and_its_words() -> TestResult {
    let rig = Rig::new(true)?;
    let shown = rig.show("claude-code", "bo")?;
    let settings = shown.block("settings")?.json()?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    let hooks = hooks_of(&settings);
    assert_eq!(hooks.len(), 7);
    let mut moments = Vec::new();
    for hook in &hooks {
        let mut keys: Vec<&String> = hook.as_object().ok_or("an object")?.keys().collect();
        keys.sort();
        assert_eq!(keys, ["args", "command", "timeout", "type"], "{hook}");
        assert_eq!(hook["command"], shown.exe.as_str(), "{hook}");
        let said = words(hook);
        let [first, platform, moment, agent, name, home, path] = said.as_slice() else {
            return Err(format!("not seven words: {hook}").into());
        };
        assert_eq!(
            (
                first.as_str(),
                platform.as_str(),
                agent.as_str(),
                name.as_str()
            ),
            ("hook", "claude-code", "--agent", "bo")
        );
        assert_eq!((home.as_str(), path.as_str()), ("--home", house.as_str()));
        moments.push(moment.clone());
    }
    let text = settings.to_string();
    for banned in ["printf", "KIOKU_", "CLAUDE_ENV_FILE", "||", "sed "] {
        assert!(!text.contains(banned), "{banned}: {text}");
    }
    moments.sort();
    let mut table = [
        "post-tool-batch",
        "session-end",
        "session-env",
        "session-start",
        "session-start-compact",
        "stop",
        "user-prompt-submit",
    ];
    table.sort_unstable();
    assert_eq!(moments, table);
    Ok(())
}

// a hook started as the settings say, with no shell and no variable, gives the opening of the agent of the settings.
#[test]
fn a_hook_started_as_written_gives_the_opening() -> TestResult {
    let rig = Rig::new(false)?;
    let settings = rig.show("claude-code", "bo")?.block("settings")?.json()?;
    let opening = hooks_of(&settings)
        .into_iter()
        .find(|hook| words(hook).get(2).map(String::as_str) == Some("session-start"))
        .ok_or("no opening")?;
    let mut child = Command::new(opening["command"].as_str().ok_or("a command")?)
        .args(words(&opening))
        .env_clear()
        .current_dir(rig.sandbox.outside())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = serde_json::json!({ "session_id": "s-1", "cwd": rig.sandbox.house().display().to_string() });
    if let Some(mut stdin) = child.stdin.take() {
        std::io::Write::write_all(&mut stdin, input.to_string().as_bytes())?;
    }
    let done = child.wait_with_output()?;
    assert!(done.status.success(), "{done:?}");
    let said: Value = serde_json::from_slice(&done.stdout)?;
    let context = said["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("a context")?;
    assert!(context.starts_with("kioku ok | "), "{context}");
    Ok(())
}

// when the house is the folder of the user the settings do not write it: no `--home` in the hooks and no `KIOKU_HOME` in
// the block of the program for assistants.
#[test]
fn the_house_in_the_folder_of_the_user_is_not_written() -> TestResult {
    let rig = Rig::new(true)?;
    let house = rig.sandbox.house().display().to_string();
    let out = rig
        .call(&["admin", "hookup", "claude-code", "--agent", "bo"])
        .user_home(Some(&house))
        .run()?;
    let shown = hookup::parse(&out)?;
    let settings = shown.block("settings")?.json()?;
    for hook in hooks_of(&settings) {
        let said = words(&hook);
        assert_eq!(said.len(), 5, "{hook}");
        assert!(!said.iter().any(|word| word == "--home"), "{hook}");
    }
    let server = &shown.block("mcp")?.json()?["mcpServers"]["kioku"];
    assert_eq!(server["env"], serde_json::json!({ "KIOKU_AGENT": "bo" }));
    Ok(())
}

// a program and a house in folders with a space are written whole, in the hooks and in the block of the program for
// assistants.
#[test]
fn a_path_with_a_space_fits_in_this_form() -> TestResult {
    let rig = Rig::new(true)?;
    let spaced = rig.installed.dir.join("a folder with spaces");
    std::fs::create_dir_all(&spaced)?;
    std::fs::set_permissions(&spaced, std::fs::Permissions::from_mode(0o755))?;
    for file in ["kioku", "kioku-mcp"] {
        copy_settled(&rig.installed.dir.join(file), &spaced.join(file))?;
    }
    let house = rig.sandbox.root().join("a house with spaces");
    std::fs::create_dir_all(&house)?;
    let text = house.display().to_string();
    for words in [
        ["admin", "init", "--owner", "pat"].as_slice(),
        &["admin", "agent", "add", "bo"],
    ] {
        let made = rig.call(words).home_var(&text).run()?;
        assert_eq!(made.code, 0, "{made:?}");
    }
    let exe = spaced.join("kioku");
    let out = hookup::Call::new(
        &rig.sandbox,
        &exe,
        &["admin", "hookup", "claude-code", "--agent", "bo"],
    )
    .home_var(&text)
    .run()?;
    let shown = hookup::parse(&out)?;
    let exe_text = exe.display().to_string();
    assert_eq!(shown.exe, exe_text);
    for hook in hooks_of(&shown.block("settings")?.json()?) {
        assert_eq!(hook["command"], exe_text.as_str());
        assert_eq!(words(&hook).last().map(String::as_str), Some(text.as_str()));
    }
    let server = &shown.block("mcp")?.json()?["mcpServers"]["kioku"];
    assert_eq!(
        server["command"],
        Path::new(&spaced).join("kioku-mcp").display().to_string()
    );
    assert_eq!(server["env"]["KIOKU_HOME"], text.as_str());
    Ok(())
}

/// The moment that a line of shell of Codex starts: the word after `hook codex`.
fn codex_moment(command: &str) -> Option<String> {
    let (_, after) = command.split_once(" hook codex ")?;
    after.split_whitespace().next().map(str::to_owned)
}

// every hook of Codex is {type, command, timeout}: the command is one line of shell with the program and the house between
// double quotes, the opening has the matcher of a new or a cleared session, and each moment of the table is there once.
#[test]
fn every_hook_of_codex_is_one_line_of_shell() -> TestResult {
    let rig = Rig::new(false)?;
    let shown = rig.show("codex", "bo")?;
    let hooks_block = shown.block("hooks")?.json()?;
    let house = std::fs::canonicalize(rig.sandbox.house())?
        .display()
        .to_string();
    let mut events: Vec<&String> = hooks_block["hooks"]
        .as_object()
        .ok_or("an object")?
        .keys()
        .collect();
    events.sort();
    assert_eq!(events, ["SessionStart", "Stop", "UserPromptSubmit"]);
    assert_eq!(
        hooks_block["hooks"]["SessionStart"][0]["matcher"],
        "startup|clear"
    );
    assert!(
        hooks_block["hooks"]["SessionStart"][1]
            .get("matcher")
            .is_none()
    );
    let mut moments = Vec::new();
    for hook in hooks_of(&hooks_block) {
        let mut keys: Vec<&String> = hook.as_object().ok_or("an object")?.keys().collect();
        keys.sort();
        assert_eq!(keys, ["command", "timeout", "type"], "{hook}");
        assert_eq!(hook["type"], "command");
        let command = hook["command"].as_str().ok_or("a command")?;
        assert!(
            command.starts_with(&format!("\"{}\" hook codex ", shown.exe)),
            "{command}"
        );
        assert!(
            command.ends_with(&format!(" --agent bo --home \"{house}\"")),
            "{command}"
        );
        moments.push(codex_moment(command).ok_or("a moment")?);
    }
    moments.sort();
    assert_eq!(
        moments,
        [
            "session-start",
            "session-start-compact",
            "stop",
            "user-prompt-submit"
        ]
    );
    Ok(())
}

// the opening of Codex, run by `sh` as the line is written, gives the opening of the agent, with the program and the house
// in folders with a space.
#[test]
fn a_hook_of_codex_run_by_the_shell_gives_the_opening() -> TestResult {
    let rig = Rig::new(false)?;
    let spaced = rig.installed.dir.join("a folder with spaces");
    std::fs::create_dir_all(&spaced)?;
    std::fs::set_permissions(&spaced, std::fs::Permissions::from_mode(0o755))?;
    copy_settled(&rig.installed.dir.join("kioku"), &spaced.join("kioku"))?;
    let house = rig.sandbox.root().join("a house with spaces");
    std::fs::create_dir_all(&house)?;
    let text = house.display().to_string();
    for words in [
        ["admin", "init", "--owner", "pat"].as_slice(),
        &["admin", "agent", "add", "bo"],
    ] {
        let made = rig.call(words).home_var(&text).run()?;
        assert_eq!(made.code, 0, "{made:?}");
    }
    let out = hookup::Call::new(
        &rig.sandbox,
        &spaced.join("kioku"),
        &["admin", "hookup", "codex", "--agent", "bo"],
    )
    .home_var(&text)
    .run()?;
    let shown = hookup::parse(&out)?;
    let opening = hooks_of(&shown.block("hooks")?.json()?)
        .into_iter()
        .find(|hook| {
            hook["command"].as_str().and_then(codex_moment).as_deref() == Some("session-start")
        })
        .ok_or("no opening")?;
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(opening["command"].as_str().ok_or("a command")?)
        .env_clear()
        .current_dir(rig.sandbox.outside())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = serde_json::json!({
        "session_id": "s-1",
        "transcript_path": null,
        "cwd": text,
        "hook_event_name": "SessionStart",
        "model": "m",
        "permission_mode": "default",
        "source": "startup",
    });
    if let Some(mut stdin) = child.stdin.take() {
        std::io::Write::write_all(&mut stdin, input.to_string().as_bytes())?;
    }
    let done = child.wait_with_output()?;
    assert!(done.status.success(), "{done:?}");
    let said: Value = serde_json::from_slice(&done.stdout)?;
    assert_eq!(said["hookSpecificOutput"]["hookEventName"], "SessionStart");
    let context = said["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("a context")?;
    assert!(context.contains("\nkioku ok | "), "{context}");
    assert!(context.contains("you enter as bo"), "{context}");
    Ok(())
}
