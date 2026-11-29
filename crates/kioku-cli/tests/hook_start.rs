//! `kioku hook claude-code session-start`: the opening of the memory arrives as context, from the drawer of the folder
//! that the platform names in its input, as the agent and the house that the launcher names, and nothing is written.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::trace;
use harness::{Sandbox, TestResult};
use hooks::{START, brief_of, hook, reply, start_input};
use serde_json::json;
use std::path::{Path, PathBuf};
use tasks::ready;

/// A house with two drawers, a task in each and a folder of the first that is not its root.
struct Place {
    sandbox: Sandbox,
    app: PathBuf,
    other: PathBuf,
    extra: PathBuf,
    deep: PathBuf,
}

fn open_in(sandbox: &Sandbox, dir: &Path, title: &str) -> TestResult {
    let out = sandbox
        .kioku(&["open", "--why", "Because it is needed", "--", title])
        .agent("bo")
        .dir(dir)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

fn place() -> Result<Place, Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    let other = sandbox.add_drawer("other", "projects/other")?;
    let extra = sandbox.house().join("projects").join("extra");
    std::fs::create_dir_all(&extra)?;
    let added = sandbox
        .kioku(&["admin", "drawer", "folder", "add", "app", "projects/extra"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let deep = app.join("sub").join("deeper");
    std::fs::create_dir_all(&deep)?;
    open_in(&sandbox, &app, "Mend the gate")?;
    open_in(&sandbox, &other, "Paint the fence white")?;
    Ok(Place {
        sandbox,
        app,
        other,
        extra,
        deep,
    })
}

// the opening is what `kioku brief` says in the folder of the input, wherever the program runs.
#[test]
fn the_opening_is_the_brief_of_the_folder_of_the_input() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let house = sandbox.house();
    let outside = sandbox.outside();
    let cases = [
        (&place.app, &place.other),
        (&place.other, &place.app),
        (&place.extra, &place.other),
        (&place.deep, &place.other),
        (&house, &place.app),
        (&outside, &place.app),
    ];
    for (input, runs_in) in cases {
        let (code, expected) = brief_of(sandbox, "bo", input)?;
        assert_eq!(code, 0, "{input:?}");
        let out = hook(sandbox, Some("bo"), runs_in, start_input(input).as_bytes())?;
        let answer = reply(&out)?;
        assert_eq!(answer.context, expected, "{input:?} from {runs_in:?}");
        assert!(answer.message.is_none(), "{out:?}");
    }
    let (_, app) = brief_of(sandbox, "bo", &place.app)?;
    assert!(app.contains("Mend the gate"), "{app}");
    assert!(!app.contains("Paint the fence"), "{app}");
    let (_, home) = brief_of(sandbox, "bo", &house)?;
    assert!(home.contains("drawer home"), "{home}");
    let (_, away) = brief_of(sandbox, "bo", &outside)?;
    assert!(away.contains("no drawer here"), "{away}");
    Ok(())
}

// with no `KIOKU_HOME` the house comes from the folders above the folder of the input, and not from where it runs.
#[test]
fn the_house_comes_from_the_folders_above_the_folder_of_the_input() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let (_, expected) = brief_of(sandbox, "bo", &place.app)?;
    let out = sandbox
        .kioku(&START)
        .no_home()
        .agent("bo")
        .dir(&sandbox.outside())
        .stdin(start_input(&place.app).as_bytes())
        .run()?;
    assert_eq!(reply(&out)?.context, expected, "{out:?}");
    Ok(())
}

// what the platform adds, the event it names, the way the session started, and an agent or a house it names, do not
// count: the line of commands says the moment and the launcher says who calls and where the house is.
#[test]
fn what_the_input_adds_does_not_count() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let other_house = Sandbox::new()?;
    other_house.open_house("zed", &["bo"])?;
    let (_, expected) = brief_of(sandbox, "bo", &place.app)?;
    let folder = place.app.display().to_string();
    let mut inputs = Vec::new();
    for source in ["startup", "resume", "clear", "compact", "fork", "", "zzq"] {
        inputs.push(json!({"cwd": folder, "hook_event_name": "SessionStart", "source": source}));
    }
    inputs.push(json!({"session_id": "abc123", "cwd": folder, "hook_event_name": "SessionStart"}));
    inputs.push(json!({
        "session_id": "abc123", "transcript_path": "/tmp/t.jsonl", "cwd": folder, "permission_mode": "default",
        "hook_event_name": "SessionStart", "source": "resume", "model": "some-model", "agent_type": "reviewer",
        "session_title": "x", "seconds_since_last_response": 5400, "context_tokens": 182_340,
        "prompt_cache_likely_expired": true, "estimated_cache_write_usd": 1.1396, "new_field": {"a": [1, 2, 3]},
    }));
    inputs.push(json!({"cwd": folder, "hook_event_name": "Stop"}));
    let theirs = other_house.house().display().to_string();
    inputs.push(json!({
        "cwd": folder, "agent": "ana", "KIOKU_AGENT": "ana", "session_id": "other", "KIOKU_HOME": theirs,
        "home": theirs, "house": theirs, "kioku_home": theirs,
    }));
    for input in inputs {
        let out = hook(
            sandbox,
            Some("bo"),
            &sandbox.house(),
            input.to_string().as_bytes(),
        )?;
        let answer = reply(&out)?;
        assert_eq!(answer.context, expected, "{input}");
        assert!(answer.context.contains("you enter as bo"), "{input}");
        assert!(!answer.context.contains("zed"), "{input}");
        assert!(answer.message.is_none(), "{input}");
    }
    Ok(())
}

// the context is the text of `kioku brief` as it is, without the one line break that ends it, and the answer has
// only the fields that Claude Code reads.
#[test]
fn the_context_is_the_brief_without_its_last_line_break() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let brief = sandbox
        .kioku(&["brief"])
        .agent("bo")
        .dir(&place.app)
        .run()?;
    assert!(brief.stdout.ends_with('\n') && !brief.stdout.ends_with("\n\n"));
    let out = hook(
        sandbox,
        Some("bo"),
        &sandbox.house(),
        start_input(&place.app).as_bytes(),
    )?;
    let answer = reply(&out)?;
    assert_eq!(format!("{}\n", answer.context), brief.stdout);
    let expected = json!({"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": answer.context}});
    assert_eq!(answer.value, expected);
    assert_eq!(out.stdout, format!("{expected}\n"));
    Ok(())
}

// a folder that does not serve (not absolute, not there, not a folder, empty, or not a text) is the same as no folder
// at all: the drawer is the one of where the program runs.
#[test]
fn a_folder_that_does_not_serve_is_taken_for_none() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let (_, expected) = brief_of(sandbox, "bo", &place.app)?;
    let missing = sandbox.root().join("not-there").display().to_string();
    let file = sandbox.database().display().to_string();
    for bad in [
        json!("../other"),
        json!("projects/other"),
        json!(missing),
        json!(file),
        json!(""),
        json!(5),
        json!(null),
        json!([place.other.display().to_string()]),
        json!({"a": 1}),
    ] {
        let input = json!({"cwd": bad, "session_id": "abc123"}).to_string();
        let out = hook(sandbox, Some("bo"), &place.app, input.as_bytes())?;
        assert_eq!(reply(&out)?.context, expected, "{input}");
    }
    Ok(())
}

// a hook that ends well writes nothing that `kioku brief` would not write, and in a house with no quiet task, nothing.
#[test]
fn a_good_run_writes_nothing() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let before = trace(sandbox)?;
    let out = hook(
        sandbox,
        Some("bo"),
        &place.other,
        start_input(&place.app).as_bytes(),
    )?;
    reply(&out)?;
    assert_eq!(trace(sandbox)?, before);
    Ok(())
}

// the opening is the one that `kioku brief` gives to that caller in that folder, whoever it is, and nothing of the
// personal drawer comes out in it.
#[test]
fn the_opening_is_the_one_of_each_caller() -> TestResult {
    let place = place()?;
    let sandbox = &place.sandbox;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let saved = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "--",
            "Zebra dentist visit",
            "private zeta body",
        ])
        .agent("kai")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let before = trace(sandbox)?;
    let house = sandbox.house();
    let calls = [
        ("bo", &place.app),
        ("bo", &place.other),
        ("kai", &place.app),
        ("kai", &house),
        ("tia", &place.app),
        ("tia", &place.other),
        ("wil", &place.app),
        ("wil", &house),
    ];
    for (agent, folder) in calls {
        let (code, expected) = brief_of(sandbox, agent, folder)?;
        let out = hook(
            sandbox,
            Some(agent),
            &place.deep,
            start_input(folder).as_bytes(),
        )?;
        let answer = reply(&out)?;
        if code == 0 {
            assert_eq!(answer.context, expected, "{agent} in {folder:?}");
        }
        assert!(
            !answer.context.contains("Zebra"),
            "{agent}: {}",
            answer.context
        );
        assert!(!answer.context.contains("zeta"), "{agent}");
    }
    assert_eq!(trace(sandbox)?, before);
    Ok(())
}
