//! The platform `opencode` of `kioku hook`. `session-start` answers with the opening of the folder of the input in an
//! object that has `additionalContext` and, only when the person has something to read, `systemMessage`, and its three
//! failures say what `claude-code session-start` says. `session-compact` gives what `claude-code session-start-compact`
//! gives after a compact, in the same two fields; `session-end` files the notes of the session away and says `{}`;
//! `reminder` says one text when work was written without Kioku. The other moments of `claude-code` do not exist here,
//! and a name that does not exist is refused with the names that do.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hook.rs"]
mod hooks;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::trace;
use compacts::{agree, compact_input, expected, outside_the_database, work_on};
use harness::{Out, Sandbox, TestResult};
use hooks::{NO_ANSWER, brief_of, reply, start_input};
use serde_json::{Value, json};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tasks::{open, ready};

const START: [&str; 3] = ["hook", "opencode", "session-start"];
const COMPACT: [&str; 3] = ["hook", "opencode", "session-compact"];
const END: [&str; 3] = ["hook", "opencode", "session-end"];
const REMINDER: [&str; 3] = ["hook", "opencode", "reminder"];

/// What `OpenCode` sends: the folder and the session of the chat.
fn input(dir: &Path, session: &str) -> String {
    serde_json::json!({ "cwd": dir.display().to_string(), "sessionID": session }).to_string()
}

/// Runs the moment as `bo` in `dir` with `input` on the standard input.
fn run(sandbox: &Sandbox, dir: &Path, input: &[u8]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox
        .kioku(&START)
        .agent("bo")
        .dir(dir)
        .stdin(input)
        .run()
}

/// Checks status 0, nothing on the errors and one line that is one JSON object, and gives the object.
fn answer(out: &Out) -> Result<serde_json::Map<String, Value>, Box<dyn std::error::Error>> {
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert_eq!(out.stdout.matches('\n').count(), 1, "{out:?}");
    match serde_json::from_str::<Value>(&out.stdout)? {
        Value::Object(object) => Ok(object),
        other => Err(format!("the answer is not an object: {other}").into()),
    }
}

/// The text of a field of the answer.
fn text<'a>(
    object: &'a serde_json::Map<String, Value>,
    name: &str,
) -> Result<&'a str, Box<dyn std::error::Error>> {
    Ok(object
        .get(name)
        .and_then(Value::as_str)
        .ok_or("a field is not a text")?)
}

// the folder of the input decides the opening, the answer has only its field, and a session that is good or not does not
// change it.
#[test]
fn the_opening_is_the_one_of_the_folder_of_the_input() -> TestResult {
    let (sandbox, here) = ready()?;
    let there = sandbox.add_drawer("other", "projects/other")?;
    open(&sandbox, "bo", "Mend the gate")?;
    let opened = sandbox
        .kioku(&[
            "open",
            "--why",
            "Because it is needed",
            "--",
            "Paint the fence",
        ])
        .agent("bo")
        .dir(&there)
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let (_, here_brief) = brief_of(&sandbox, "bo", &here)?;
    let (_, there_brief) = brief_of(&sandbox, "bo", &there)?;
    assert_ne!(here_brief, there_brief);
    let before = trace(&sandbox)?;
    for session in ["s1", "run-1_a", "no good", ""] {
        let object = answer(&run(&sandbox, &here, input(&there, session).as_bytes())?)?;
        assert_eq!(
            text(&object, "additionalContext")?,
            there_brief,
            "{session}"
        );
        let names: Vec<&String> = object.keys().collect();
        assert_eq!(names, ["additionalContext"], "{session}");
    }
    let by_here = answer(&run(&sandbox, &there, input(&here, "s1").as_bytes())?)?;
    assert_eq!(text(&by_here, "additionalContext")?, here_brief);
    let session_only = serde_json::json!({ "sessionID": "s1" }).to_string();
    let none = answer(&run(&sandbox, &there, session_only.as_bytes())?)?;
    assert_eq!(text(&none, "additionalContext")?, there_brief);
    assert_eq!(trace(&sandbox)?, before, "the moment wrote something");
    Ok(())
}

// a broken input is an input with no fields: the opening is the one of the folder where the program runs.
#[test]
fn a_broken_input_is_an_input_with_no_fields() -> TestResult {
    let (sandbox, here) = ready()?;
    let (_, here_brief) = brief_of(&sandbox, "bo", &here)?;
    for broken in [&b""[..], b"this is not json", b"[]", b"{\"cwd\":5}"] {
        let object = answer(&run(&sandbox, &here, broken)?)?;
        assert_eq!(text(&object, "additionalContext")?, here_brief);
    }
    Ok(())
}

// the house does not answer in four ways: the texts for the model and for the person are those of claude-code.
#[test]
fn the_house_that_does_not_answer_says_what_claude_code_says() -> TestResult {
    let (sandbox, _) = ready()?;
    let empty = sandbox.root().join("empty");
    std::fs::create_dir_all(&empty)?;
    let broken = sandbox.root().join("broken");
    std::fs::create_dir_all(broken.join(".kioku"))?;
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, just text that is long enough to be taken for a file",
    )?;
    let missing = sandbox.root().join("missing");
    let outside = sandbox.outside();
    let cases: Vec<(&str, Option<&Path>, &Path)> = vec![
        ("no house", None, &outside),
        ("a house that does not exist", Some(&missing), &outside),
        ("a folder without a base", Some(&empty), &empty),
        ("a base that is damaged", Some(&broken), &broken),
    ];
    for (name, house, dir) in cases {
        let build = |args: &[&str]| {
            let run = sandbox.kioku(args).agent("bo").dir(dir);
            match house {
                None => run.no_home(),
                Some(path) => run.home_var(&path.display().to_string()),
            }
        };
        let mine = answer(&build(&START).stdin(input(dir, "s1").as_bytes()).run()?)?;
        let theirs = build(&hooks::START)
            .stdin(start_input(dir).as_bytes())
            .run()?;
        let theirs = hooks::reply(&theirs)?;
        assert_eq!(text(&mine, "additionalContext")?, theirs.context, "{name}");
        assert_eq!(
            mine.get("systemMessage").and_then(Value::as_str),
            theirs.message.as_deref(),
            "{name}"
        );
        assert!(mine.contains_key("systemMessage"), "{name}");
        assert_eq!(mine.len(), 2, "{name}");
    }
    Ok(())
}

// another writer holds the base: the opening is cut at the deadline and says so, with the text of claude-code.
#[test]
fn an_opening_that_does_not_arrive_is_cut_at_the_deadline() -> TestResult {
    let (sandbox, here) = ready()?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let out = sandbox
        .kioku(&START)
        .agent("bo")
        .dir(&here)
        .env("KIOKU_HOOK_DEADLINE", "2")
        .stdin(input(&here, "s1").as_bytes())
        .run()?;
    writer.execute_batch("ROLLBACK")?;
    let object = answer(&out)?;
    assert_eq!(text(&object, "additionalContext")?, NO_ANSWER);
    assert_eq!(
        text(&object, "systemMessage")?,
        "Kioku does not answer: the opening did not arrive in 2 s, so this session goes without memory"
    );
    Ok(())
}

// the moments of claude-code that opencode does not have do not exist here, and opencode is among the names that do exist.
#[test]
fn the_moments_of_claude_code_do_not_exist_here() -> TestResult {
    let (sandbox, here) = ready()?;
    let before = trace(&sandbox)?;
    for name in [
        "session-start-compact",
        "session-env",
        "stop",
        "user-prompt-submit",
        "post-tool-batch",
        "pre-invocation",
        "Session-Start",
        "watch",
    ] {
        let out = sandbox
            .kioku(&["hook", "opencode", name])
            .agent("bo")
            .dir(&here)
            .stdin(input(&here, "s1").as_bytes())
            .run()?;
        assert_eq!(out.code, 1, "{name}: {out:?}");
        assert!(out.stdout.is_empty(), "{name}: {out:?}");
        let first = out.stderr.lines().next().unwrap_or_default();
        assert_eq!(
            first,
            format!("kioku: unknown event '{name}' for platform 'opencode'")
        );
        let rest: Vec<&str> = out.stderr.lines().skip(1).collect();
        assert!(!rest.is_empty() && rest.iter().all(|l| l.starts_with("hint: ")));
        assert_eq!(
            rest,
            [
                "hint: the events of opencode are session-start, session-compact, session-end, reminder"
            ],
            "{name}: {out:?}"
        );
    }
    let platform = sandbox
        .kioku(&["hook", "zzplatform", "session-start"])
        .agent("bo")
        .run()?;
    assert_eq!(platform.code, 1, "{platform:?}");
    assert!(platform.stderr.contains("opencode"), "{platform:?}");
    assert!(platform.stderr.contains("claude-code"), "{platform:?}");
    assert!(platform.stderr.contains("antigravity"), "{platform:?}");
    assert!(
        platform
            .stderr
            .contains("hint: the platforms are claude-code, antigravity, opencode, codex\n"),
        "{platform:?}"
    );
    assert_eq!(trace(&sandbox)?, before);
    Ok(())
}

// the answer of the moment is checked against the one of claude-code in a house that answers: the same opening.
#[test]
fn the_opening_is_the_one_of_claude_code() -> TestResult {
    let (sandbox, here) = ready()?;
    open(&sandbox, "bo", "Mend the gate")?;
    let theirs = hooks::hook(&sandbox, Some("bo"), &here, start_input(&here).as_bytes())?;
    let theirs = reply(&theirs)?;
    let mine = answer(&run(
        &sandbox,
        &sandbox.outside(),
        input(&here, "s1").as_bytes(),
    )?)?;
    assert_eq!(text(&mine, "additionalContext")?, theirs.context);
    assert!(!mine.contains_key("systemMessage"));
    Ok(())
}

/// Runs the moment `words` as `agent` (nobody when `None`) in the folder of the house with `input`.
fn moment(
    sandbox: &Sandbox,
    words: &[&str],
    agent: Option<&str>,
    input: &Value,
) -> Result<serde_json::Map<String, Value>, Box<dyn std::error::Error>> {
    let mut run = sandbox
        .kioku(words)
        .dir(&sandbox.house())
        .stdin(input.to_string().as_bytes());
    if let Some(name) = agent {
        run = run.agent(name);
    }
    answer(&run.run()?)
}

// after a compact the model gets what claude-code gives after a compact, in the field of opencode: the ladder and the
// notes for an agent, the notes alone for a worker, nothing without a session or without notes for a worker; nothing is
// written. The case without a session runs first: the hook of claude-code leaves a pointer from the process of the test
// to its session, which a later run would take as its session.
#[test]
fn after_a_compact_the_text_is_the_one_of_claude_code() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "s1", &app, "Mend the gate")?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    agree(&sandbox, "wil", "w1", "brief", "only the notes")?;
    let none = json!({"cwd": app.display().to_string()});
    assert!(moment(&sandbox, &COMPACT, Some("bo"), &none)?.is_empty());
    let mut wants = Vec::new();
    for (agent, session, worker) in [("bo", "s1", false), ("wil", "w1", true)] {
        let want = expected(&sandbox, agent, session, &app, worker)?.ok_or("a text")?;
        let theirs = compacts::hook(
            &sandbox,
            &compacts::COMPACT,
            Some(agent),
            None,
            &sandbox.house(),
            compact_input(&app, session, "compact").as_bytes(),
        )?;
        assert_eq!(
            compacts::reply(&theirs)?.context.as_deref(),
            Some(want.as_str())
        );
        wants.push((agent, session, want));
    }
    let before = (trace(&sandbox)?, outside_the_database(&sandbox)?);
    for (agent, session, want) in wants {
        let input = json!({"cwd": app.display().to_string(), "sessionID": session});
        let mine = moment(&sandbox, &COMPACT, Some(agent), &input)?;
        assert_eq!(text(&mine, "additionalContext")?, want, "{agent}");
        assert_eq!(mine.len(), 1, "{agent}: {mine:?}");
    }
    let alone = json!({"cwd": app.display().to_string(), "sessionID": "w2"});
    assert!(moment(&sandbox, &COMPACT, Some("wil"), &alone)?.is_empty());
    assert_eq!(
        (trace(&sandbox)?, outside_the_database(&sandbox)?),
        before,
        "the moment wrote something"
    );
    Ok(())
}

// a session that ends has its notes filed away, and the answer is `{}` whatever happens: with no session, no notes, no
// house or a broken input.
#[test]
fn the_end_files_the_notes_away_and_says_nothing() -> TestResult {
    let (sandbox, app) = ready()?;
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    let folder = sessions::folder(&sandbox);
    let live = folder.join("s1.json");
    assert!(live.exists());
    for input in [
        json!({"cwd": app.display().to_string()}),
        json!({"cwd": app.display().to_string(), "sessionID": "s9"}),
        json!([]),
    ] {
        assert!(moment(&sandbox, &END, Some("bo"), &input)?.is_empty());
        assert!(live.exists(), "{input}");
    }
    let input = json!({"cwd": app.display().to_string(), "sessionID": "s1"});
    assert!(moment(&sandbox, &END, Some("bo"), &input)?.is_empty());
    assert!(!live.exists() && folder.join("archive").join("s1.json").exists());
    let out = sandbox
        .kioku(&END)
        .agent("bo")
        .no_home()
        .dir(&sandbox.outside())
        .stdin(input.to_string().as_bytes())
        .run()?;
    assert_eq!(out.stdout, "{}\n", "{out:?}");
    assert!(answer(&out)?.is_empty());
    Ok(())
}

/// The milliseconds since 1970 now.
fn now_ms() -> Result<u64, Box<dyn std::error::Error>> {
    Ok(u64::try_from(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
    )?)
}

/// The input of the reminder for the session `s1` in `dir`.
fn work(dir: &Path, writes: u64, commits: u64, since: Option<u64>) -> Value {
    let mut input = serde_json::Map::new();
    input.insert("cwd".to_owned(), json!(dir.display().to_string()));
    input.insert("sessionID".to_owned(), json!("s1"));
    input.insert("writes".to_owned(), json!(writes));
    input.insert("commits".to_owned(), json!(commits));
    if let Some(at) = since {
        input.insert("since".to_owned(), json!(at));
    }
    Value::Object(input)
}

// the reminder speaks for five files or one commit since the last command of Kioku, and says what was done; it is silent
// below that, for a worker, for nobody, and for an input that is not a count.
#[test]
fn the_reminder_speaks_for_work_written_without_kioku() -> TestResult {
    let (sandbox, app) = ready()?;
    let since = Some(now_ms()?);
    let before = trace(&sandbox)?;
    let files = moment(&sandbox, &REMINDER, Some("bo"), &work(&app, 5, 0, since))?;
    let said = text(&files, "additionalContext")?;
    assert!(
        said.contains("changed 5 files") && !said.contains("commit"),
        "{said}"
    );
    assert_eq!(files.len(), 1);
    let both = moment(&sandbox, &REMINDER, Some("bo"), &work(&app, 1, 2, since))?;
    assert!(
        text(&both, "additionalContext")?.contains("changed 1 file and made 2 commits"),
        "{both:?}"
    );
    let commit = moment(&sandbox, &REMINDER, Some("bo"), &work(&app, 0, 1, None))?;
    assert!(text(&commit, "additionalContext")?.contains("made 1 commit"));
    for (agent, input) in [
        (Some("bo"), work(&app, 4, 0, since)),
        (Some("bo"), work(&app, 0, 0, since)),
        (Some("wil"), work(&app, 9, 9, since)),
        (None, work(&app, 9, 9, since)),
        (
            Some("bo"),
            json!({"cwd": app.display().to_string(), "sessionID": "s1", "writes": "9", "commits": -1}),
        ),
        (Some("bo"), json!("broken")),
    ] {
        assert!(
            moment(&sandbox, &REMINDER, agent, &input)?.is_empty(),
            "{agent:?} {input}"
        );
    }
    assert_eq!(trace(&sandbox)?, before, "the reminder wrote something");
    Ok(())
}

// the reminder is silent when the agent wrote in Kioku since the work began, in the base or in the notes of its session;
// a write of another agent, or one older than the work, does not count.
#[test]
fn the_reminder_is_silent_when_kioku_was_written_since_the_work() -> TestResult {
    let (sandbox, app) = ready()?;
    let since = now_ms()?;
    open(&sandbox, "ana", "Paint the fence")?;
    let speaks = |at: u64| -> Result<bool, Box<dyn std::error::Error>> {
        Ok(!moment(&sandbox, &REMINDER, Some("bo"), &work(&app, 9, 1, Some(at)))?.is_empty())
    };
    assert!(speaks(since)?);
    open(&sandbox, "bo", "Mend the gate")?;
    assert!(!speaks(since)?);
    std::thread::sleep(std::time::Duration::from_millis(20));
    let later = now_ms()?;
    assert!(speaks(later)?);
    agree(&sandbox, "bo", "s1", "brief", "answer in one line")?;
    assert!(!speaks(later)?);
    Ok(())
}
