//! The moments of the plugin of `OpenCode` after the opening, run with `node` and a fake `ctx`: what comes back after a
//! compact, the reminder of work written without Kioku, the end of a deleted session, a version of `OpenCode` without the
//! hooks of the tools and of the events, and the plugin of `OpenCode` 1.x. The runs need `node`: without it they say so
//! and are skipped.
#![cfg(unix)]
#![allow(
    clippy::indexing_slicing,
    reason = "a missing key of a JSON value is a failure of the test, and it says where"
)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/plugin.rs"]
mod plugins;

use harness::TestResult;
use hookup::Rig;
use plugins::{Run, node_is_here, script, texts_of, v1_text};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A program that writes the moment it was started for, and its input, in `dir`, and then runs the real program.
fn spy(rig: &Rig, dir: &Path) -> Result<String, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let c = dir.display().to_string();
    let real = rig.installed.exe().display().to_string();
    script(
        dir,
        "kioku",
        &format!("echo \"$3\" >>{c}/moments\ncat >{c}/in.$3.$$\nexec {real} \"$@\" <{c}/in.$3.$$"),
    )
}

/// How many times the program was started for `moment`.
fn started(dir: &Path, moment: &str) -> usize {
    std::fs::read_to_string(dir.join("moments"))
        .unwrap_or_default()
        .lines()
        .filter(|line| *line == moment)
        .count()
}

/// The inputs that the program got for `moment`.
fn inputs(dir: &Path, moment: &str) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        if name.starts_with(&format!("in.{moment}.")) {
            found.push(serde_json::from_str(&std::fs::read_to_string(path)?)?);
        }
    }
    Ok(found)
}

/// What `kioku hook opencode <moment>` says as `bo` for `session` in the folder of the run.
fn said(
    rig: &Rig,
    run: &Run,
    moment: &str,
    input: &Value,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = rig
        .call(&["hook", "opencode", moment])
        .agent("bo")
        .dir(&run.place)
        .stdin(input.to_string().as_bytes())
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(
        serde_json::from_str::<Value>(&out.stdout)?["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    )
}

/// A note of the session `session` as `bo`.
fn agree(rig: &Rig, session: &str, text: &str) -> TestResult {
    let out = rig
        .call(&["session", "agree", "brief", text])
        .agent("bo")
        .var("KIOKU_SESSION", session)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

/// The file where the notes of `session` are kept once they are filed away.
fn filed(rig: &Rig, session: &str) -> PathBuf {
    rig.sandbox
        .house()
        .join(".kioku")
        .join("session")
        .join("archive")
        .join(format!("{session}.json"))
}

/// Waits up to three seconds for a file.
fn appears(path: &Path) -> bool {
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(3) {
        if path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// A call to a tool of `OpenCode` 2.x that ended well.
fn tool(session: &str, name: &str, input: &Value) -> Value {
    json!({"tool": {"tool": name, "sessionID": session, "status": "completed", "input": input}})
}

fn writes(session: &str, count: usize) -> Vec<Value> {
    (0..count)
        .map(|index| tool(session, "write", &json!({"filePath": format!("f{index}")})))
        .collect()
}

fn context(session: &str) -> Value {
    json!({"context": session})
}

// after a compact the plugin asks for the ladder and the notes once, and they go after the opening in that call and in
// every call that follows; the event of OpenCode 2.x and the one of OpenCode 1.x both mark the compact.
#[test]
fn after_a_compact_the_ladder_and_the_notes_come_back_and_stay() -> TestResult {
    if !node_is_here("after_a_compact") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    agree(&rig, "s1", "answer in one line")?;
    let seen = rig.sandbox.root().join("seen");
    let run = Run::new(&rig, &spy(&rig, &seen)?, "30000")?;
    let steps = json!([
        context("s1"),
        {"event": {"type": "session.compaction.ended", "data": {"sessionID": "s1"}}},
        context("s1"),
        context("s1"),
        context("s2"),
        {"event": {"type": "session.compacted", "properties": {"sessionID": "s2"}}},
        context("s2"),
    ]);
    let result = run.steps(&steps, &[])?;
    assert!(result["setup_error"].is_null(), "{result}");
    assert_eq!(result["tool_registered"], json!(["execute.after"]));
    for kind in [
        "session.compacted",
        "session.compaction.ended",
        "session.deleted",
    ] {
        assert!(
            result["event_types"]
                .as_array()
                .is_some_and(|list| list.contains(&json!(kind))),
            "{result}"
        );
    }
    let place = run.place.display().to_string();
    let back = |session: &str| {
        said(
            &rig,
            &run,
            "session-compact",
            &json!({"cwd": place, "sessionID": session}),
        )
    };
    let (one, two) = (back("s1")?, back("s2")?);
    assert!(one.contains("answer in one line"), "{one}");
    let calls = &result["steps"];
    let opening = texts_of(&calls[0]);
    assert_eq!(opening.len(), 1, "{result}");
    assert_eq!(texts_of(&calls[1]), [opening[0].clone(), one.clone()]);
    assert_eq!(texts_of(&calls[2]), [opening[0].clone(), one]);
    assert_eq!(texts_of(&calls[3]).len(), 1, "{result}");
    assert_eq!(texts_of(&calls[4]).get(1), Some(&two));
    assert_eq!(started(&seen, "session-start"), 2);
    assert_eq!(started(&seen, "session-compact"), 2);
    let mut asked = inputs(&seen, "session-compact")?;
    asked.sort_by_key(ToString::to_string);
    assert_eq!(
        asked,
        [
            json!({"cwd": place, "sessionID": "s1"}),
            json!({"cwd": place, "sessionID": "s2"})
        ]
    );
    Ok(())
}

// writes and commits without a call to Kioku bring one reminder after the opening, and the count starts again; a call to
// Kioku (its tool or its command) clears the count, a call that failed does not count, the count is per session, and the
// program is asked again only when the count changed.
#[test]
fn work_without_kioku_brings_one_reminder() -> TestResult {
    if !node_is_here("work_without_kioku") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let seen = rig.sandbox.root().join("seen");
    let run = Run::new(&rig, &spy(&rig, &seen)?, "30000")?;
    let shell = |command: &str| tool("s1", "shell", &json!({"command": command}));
    let mut steps = vec![context("s1")];
    steps.extend(writes("s1", 4));
    steps
        .push(json!({"tool": {"tool": "edit", "sessionID": "s1", "status": "error", "input": {}}}));
    steps.extend([context("s1"), context("s1")]);
    steps.push(tool("s1", "patch", &json!({})));
    steps.extend([context("s1"), context("s1")]);
    steps.extend(writes("s1", 5));
    steps.push(tool("s1", "kioku_memory_search", &json!({"words": "x"})));
    steps.push(context("s1"));
    steps.push(shell("git -C /x commit -m done"));
    steps.push(context("s1"));
    steps.push(shell("git commit -m again"));
    steps.push(shell("cd /x && kioku ladder"));
    steps.push(context("s1"));
    steps.extend(writes("s2", 5));
    steps.push(context("s1"));
    let result = run.steps(&Value::Array(steps), &[])?;
    let calls = result["steps"].as_array().ok_or("steps")?;
    let counts: Vec<usize> = calls.iter().map(|call| texts_of(call).len()).collect();
    assert_eq!(counts, [1, 1, 1, 2, 1, 1, 2, 1, 1], "{result}");
    let files = texts_of(&calls[3]);
    let commit = texts_of(&calls[6]);
    assert!(files[1].contains("changed 5 files"), "{}", files[1]);
    assert!(commit[1].contains("made 1 commit"), "{}", commit[1]);
    assert_eq!(started(&seen, "reminder"), 3);
    let place = run.place.display().to_string();
    for input in inputs(&seen, "reminder")? {
        assert_eq!(input["cwd"], place.as_str());
        assert_eq!(input["sessionID"], "s1");
        assert!(input["since"].as_u64().is_some_and(|ms| ms > 0), "{input}");
    }
    let first = json!({"cwd": place, "sessionID": "s1", "writes": 5, "commits": 0, "since": 1});
    assert_eq!(said(&rig, &run, "reminder", &first)?, files[1]);
    Ok(())
}

// a session that is deleted has its notes filed away by the program, which the plugin does not wait for.
#[test]
fn a_deleted_session_has_its_notes_filed_away() -> TestResult {
    if !node_is_here("a_deleted_session") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    agree(&rig, "s1", "answer in one line")?;
    let seen = rig.sandbox.root().join("seen");
    let run = Run::new(&rig, &spy(&rig, &seen)?, "30000")?;
    let steps = json!([
        context("s1"),
        {"event": {"type": "session.deleted", "data": {"sessionID": "s1"}}},
        {"wait": 300},
    ]);
    let result = run.steps(&steps, &[])?;
    assert!(result["setup_error"].is_null(), "{result}");
    assert!(appears(&filed(&rig, "s1")), "{result}");
    assert_eq!(started(&seen, "session-end"), 1);
    Ok(())
}

// a version of OpenCode without the hooks of the tools and of the events, or one where registering them throws, still
// gets the opening and the hook of the shell.
#[test]
fn without_the_hooks_of_the_tools_and_the_events_the_opening_arrives() -> TestResult {
    if !node_is_here("without_the_hooks") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    let run = Run::new(&rig, &rig.installed.exe().display().to_string(), "30000")?;
    for mode in ["HARNESS_BARE", "HARNESS_THROWING"] {
        let mut steps = vec![context("s1")];
        steps.extend(writes("s1", 6));
        steps.push(context("s1"));
        let result = run.steps(&Value::Array(steps), &[(mode, "1")])?;
        assert!(result["setup_error"].is_null(), "{mode}: {result}");
        assert_eq!(result["registered"], json!(["context"]), "{mode}");
        assert_eq!(
            result["shell_registered"],
            json!(["create.before"]),
            "{mode}"
        );
        for call in result["steps"].as_array().into_iter().flatten() {
            assert!(call.get("threw").is_none(), "{mode}: {call}");
            let texts = texts_of(call);
            assert_eq!(texts.len(), 1, "{mode}: {call}");
            assert!(texts[0].starts_with("kioku "), "{mode}: {call}");
        }
    }
    Ok(())
}

// the plugin of OpenCode 1.x has the same moments in its own hooks: the compact (by its hook before the compact or by
// its event), the reminder, the end of a deleted session and the session in the terminal.
#[test]
fn the_plugin_of_opencode_1_has_the_same_moments() -> TestResult {
    if !node_is_here("the_plugin_of_opencode_1") {
        return Ok(());
    }
    let rig = Rig::new(false)?;
    agree(&rig, "s1", "answer in one line")?;
    let seen = rig.sandbox.root().join("seen");
    let run = Run::with_text(&rig, &v1_text(&rig, &spy(&rig, &seen)?)?)?;
    let v1_tool = |name: &str, args: &Value| json!({"tool": {"tool": name, "sessionID": "s1", "callID": "c1", "args": args}});
    let mut steps = vec![context("s1"), json!({"compacting": "s1"}), context("s1")];
    for index in 0..5 {
        steps.push(v1_tool("edit", &json!({"filePath": format!("f{index}")})));
    }
    steps.push(context("s1"));
    steps.push(v1_tool("bash", &json!({"command": "git commit -m x"})));
    steps.push(v1_tool("kioku_memory_save", &json!({})));
    steps.push(context("s1"));
    steps.push(json!({"event": {"type": "session.compacted", "properties": {"sessionID": "s2"}}}));
    steps.push(context("s2"));
    steps.push(json!({"event": {"type": "session.deleted", "properties": {"info": {"id": "s1"}}}}));
    steps.push(json!({"wait": 300}));
    let result = run.steps(&Value::Array(steps), &[])?;
    assert!(result["setup_error"].is_null(), "{result}");
    let mut hooks: Vec<&str> = result["registered"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    hooks.sort_unstable();
    assert_eq!(
        hooks,
        [
            "event",
            "experimental.chat.system.transform",
            "experimental.session.compacting",
            "shell.env",
            "tool.execute.after"
        ]
    );
    let calls = result["steps"].as_array().ok_or("steps")?;
    let counts: Vec<usize> = calls.iter().map(|call| texts_of(call).len()).collect();
    assert_eq!(counts, [1, 2, 3, 2, 2], "{result}");
    assert!(texts_of(&calls[1])[1].contains("answer in one line"));
    assert!(texts_of(&calls[2])[2].contains("changed 5 files"));
    assert_eq!(started(&seen, "session-compact"), 2);
    assert!(appears(&filed(&rig, "s1")), "{result}");
    assert_eq!(started(&seen, "session-end"), 1);
    let shell = run.shell_env_in("{}", Some("s1"))?;
    assert_eq!(shell["shell_env"]["KIOKU_SESSION"], "s1");
    assert_eq!(shell["shell_env"]["KIOKU_AGENT"], "bo");
    Ok(())
}
