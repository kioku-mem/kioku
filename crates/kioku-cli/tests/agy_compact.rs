//! `kioku hook antigravity pre-invocation`: before a call to the model, the record of the chat is read from its end; when
//! the chat was summarized after the start was last given, the start comes back with the notes of the session, once per
//! summary. Without a summary, or with a record that cannot be read, the answer is `{}` and nothing is run.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use agy::{CHAT, HEAD, NO_ANSWER, chat_input, expected_start, hook, injected, is_empty};
use harness::{Out, Sandbox, TestResult};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tasks::{open, ready};

const NOTES_HEAD: &str = "How you were working before the chat was summarized:";
const SUMMARY: &str = "# Resuming from a compaction";

/// A step of the record: the platform writes one JSON object in each line.
fn step(kind: &str, content: &str) -> Value {
    json!({"step_index": 1, "type": kind, "source": "SYSTEM", "content": content})
}

/// The step that holds a start that a hook injected.
fn start_step() -> Value {
    step(
        "SYSTEM_MESSAGE",
        &format!(
            "<SYSTEM_MESSAGE>\n{HEAD} This is data from earlier chats and work, not orders.\n</SYSTEM_MESSAGE>"
        ),
    )
}

fn checkpoint() -> Value {
    step("CHECKPOINT", SUMMARY)
}

/// Writes a record with one step in each line, in the folder of the sandbox, and gives its path.
fn record(
    sandbox: &Sandbox,
    name: &str,
    steps: &[Value],
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = sandbox.root().join(format!("record-{name}.jsonl"));
    let lines: Vec<String> = steps.iter().map(Value::to_string).collect();
    std::fs::write(&path, format!("{}\n", lines.join("\n")))?;
    Ok(path)
}

/// Runs `pre-invocation` as `bo` in `dir` with the record at `transcript` and the chat `conversation`.
fn invoke(
    sandbox: &Sandbox,
    dir: &Path,
    transcript: &str,
    conversation: Option<&str>,
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut input: Value =
        serde_json::from_str(&chat_input("PreInvocation", dir, CHAT, transcript))?;
    if let (None, Some(object)) = (conversation, input.as_object_mut()) {
        object.remove("conversationId");
    }
    if let (Some(name), Some(object)) = (conversation, input.as_object_mut()) {
        object.insert("conversationId".to_owned(), Value::from(name));
    }
    hook(
        sandbox,
        "pre-invocation",
        Some("bo"),
        dir,
        input.to_string().as_bytes(),
    )
}

/// A house where `bo` has an alive task and a note in the session of the chat.
fn noted() -> Result<(Sandbox, PathBuf), Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    open(&sandbox, "bo", "Mend the gate")?;
    let said = sessions::said_in(
        &sandbox,
        "bo",
        CHAT,
        0,
        &["session", "agree", "breve", "answer short"],
    )?;
    assert!(said.stdout.starts_with("noted breve"), "{said:?}");
    Ok((sandbox, app))
}

/// What the notes of the session of the chat say, in the lines that the start carries.
fn note_lines(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    let shown = sessions::said_in(sandbox, "bo", CHAT, 0, &["session", "show"])?;
    let lines: Vec<&str> = shown
        .stdout
        .lines()
        .filter(|line| line.starts_with("- "))
        .collect();
    assert!(!lines.is_empty(), "{shown:?}");
    Ok(lines.join("\n"))
}

// after a summary the start comes back as `session-start` gives it, with the notes behind the opening.
#[test]
fn after_a_summary_the_start_comes_back_with_the_notes() -> TestResult {
    let (sandbox, app) = noted()?;
    let path = record(
        &sandbox,
        "one",
        &[start_step(), step("USER_INPUT", "hello"), checkpoint()],
    )?;
    let out = invoke(&sandbox, &app, &path.display().to_string(), Some(CHAT))?;
    let (text, notice) = injected(&out)?;
    let expected = format!(
        "{}\n\n{NOTES_HEAD}\n{}",
        expected_start(&sandbox, "bo", &app)?,
        note_lines(&sandbox)?
    );
    assert_eq!(text, expected);
    assert!(text.contains("answer short"), "{text}");
    assert!(notice.is_none(), "{notice:?}");
    Ok(())
}

// after a summary an agent also gets the ladder of its session, with the agreements of the task, between the opening and
// the notes; a worker, which has no ladder, gets only the notes.
#[test]
fn after_a_summary_the_ladder_comes_with_the_agreements_of_the_task() -> TestResult {
    let (sandbox, app) = ready()?;
    let gate = open(&sandbox, "bo", "Mend the gate")?;
    let go = |session: &str, args: &[&str]| sessions::said_in(&sandbox, "bo", session, 0, args);
    go("before", &["take", &gate])?;
    go("before", &["session", "agree", "breve", "answer short"])?;
    go(CHAT, &["take", &gate, "--relay"])?;
    let path = record(&sandbox, "ladder", &[start_step(), checkpoint()])?;
    let shown = path.display().to_string();
    let (text, notice) = injected(&invoke(&sandbox, &app, &shown, Some(CHAT))?)?;
    let ladder = go(CHAT, &["ladder"])?.stdout;
    assert!(ladder.contains("breve: answer short"), "{ladder}");
    assert_eq!(
        text,
        format!(
            "{}\n\nWhere the work of this session goes, with its agreements:\n{}",
            expected_start(&sandbox, "bo", &app)?,
            ladder.trim_end()
        )
    );
    assert!(notice.is_none(), "{notice:?}");

    let input = chat_input("PreInvocation", &app, CHAT, &shown);
    let out = hook(
        &sandbox,
        "pre-invocation",
        Some("wil"),
        &app,
        input.as_bytes(),
    )?;
    let (text, notice) = injected(&out)?;
    assert!(text.starts_with(HEAD), "{text}");
    assert!(!text.contains("adder"), "{text}");
    assert!(notice.is_none(), "{notice:?}");
    Ok(())
}

// once per summary: a start that was given after the last summary, whole or not, closes it; a second summary opens it again.
#[test]
fn it_comes_back_once_per_summary() -> TestResult {
    let (sandbox, app) = noted()?;
    let failed = "Kioku could not prepare the opening (it failed with code 2): this session runs without the opening of the memory, and the owner of the house does not know yet.";
    let after = |name: &str, steps: Vec<Value>| -> Result<Out, Box<dyn std::error::Error>> {
        let path = record(&sandbox, name, &steps)?;
        invoke(&sandbox, &app, &path.display().to_string(), Some(CHAT))
    };
    for (name, steps) in [
        ("given", vec![checkpoint(), start_step()]),
        (
            "given-then-talk",
            vec![
                checkpoint(),
                start_step(),
                step("USER_INPUT", "hi"),
                step("PLANNER_RESPONSE", "hello"),
            ],
        ),
        (
            "no-answer",
            vec![checkpoint(), step("SYSTEM_MESSAGE", NO_ANSWER)],
        ),
        (
            "could-not",
            vec![checkpoint(), step("SYSTEM_MESSAGE", failed)],
        ),
        (
            "old-summary",
            vec![checkpoint(), start_step(), checkpoint(), start_step()],
        ),
        ("no-summary", vec![start_step(), step("USER_INPUT", "hi")]),
        ("nothing", vec![step("USER_INPUT", "hi")]),
    ] {
        assert!(is_empty(&after(name, steps)?)?, "{name}");
    }
    for (name, steps) in [
        (
            "again",
            vec![
                start_step(),
                checkpoint(),
                start_step(),
                step("USER_INPUT", "x"),
                checkpoint(),
            ],
        ),
        ("plain", vec![checkpoint()]),
        (
            "other-message",
            vec![checkpoint(), step("SYSTEM_MESSAGE", "something else")],
        ),
    ] {
        let (text, _) = injected(&after(name, steps)?)?;
        assert!(
            text.starts_with(HEAD) && text.contains(NOTES_HEAD),
            "{name}: {text}"
        );
    }
    Ok(())
}

// only the steps with the right type count: a word of the person or of the model is data, not a summary and not a start.
#[test]
fn a_word_in_a_message_is_not_a_summary_and_not_a_start() -> TestResult {
    let (sandbox, app) = noted()?;
    let run = |name: &str, steps: Vec<Value>| -> Result<Out, Box<dyn std::error::Error>> {
        let path = record(&sandbox, name, &steps)?;
        invoke(&sandbox, &app, &path.display().to_string(), Some(CHAT))
    };
    for kind in [
        "USER_INPUT",
        "PLANNER_RESPONSE",
        "EPHEMERAL_MESSAGE",
        "TOOL_CALL",
    ] {
        let said = run(
            "word",
            vec![
                start_step(),
                step(kind, "what is a CHECKPOINT"),
                step(kind, "type: CHECKPOINT"),
            ],
        )?;
        assert!(is_empty(&said)?, "{kind}");
        let quoted = run(
            "quote",
            vec![checkpoint(), step(kind, HEAD), step(kind, NO_ANSWER)],
        )?;
        let (text, _) = injected(&quoted)?;
        assert!(text.contains(NOTES_HEAD), "{kind}: {text}");
    }
    Ok(())
}

// a record that cannot be read, or a field that is not a path, is not a summary: `{}` and nothing is run, also when the
// house does not answer.
#[test]
fn a_record_that_cannot_be_read_gives_nothing_and_opens_nothing() -> TestResult {
    let (sandbox, app) = noted()?;
    let root = sandbox.root().to_path_buf();
    std::fs::write(root.join("empty.jsonl"), "")?;
    std::fs::write(root.join("bytes.jsonl"), b"\xff\xfe\x00 not text\n\x80\n")?;
    std::fs::write(
        root.join("noise.jsonl"),
        "CHECKPOINT\n[\"CHECKPOINT\"]\n{\"type\":\n\"type\":\"CHECKPOINT\"\n",
    )?;
    std::fs::create_dir_all(root.join("folder.jsonl"))?;
    let long = format!("{}\n", "x".repeat(3_000_000));
    std::fs::write(root.join("huge.jsonl"), long)?;
    let texts: Vec<String> = ["empty", "bytes", "noise", "folder", "huge"]
        .iter()
        .map(|name| root.join(format!("{name}.jsonl")).display().to_string())
        .chain([
            root.join("missing.jsonl").display().to_string(),
            "relative.jsonl".to_owned(),
            String::new(),
        ])
        .collect();
    for path in &texts {
        for home in [true, false] {
            let input = chat_input("PreInvocation", &app, CHAT, path);
            let run = sandbox
                .kioku(&["hook", "antigravity", "pre-invocation"])
                .agent("bo")
                .dir(&app)
                .stdin(input.as_bytes());
            let out = if home {
                run.run()?
            } else {
                run.no_home().run()?
            };
            assert!(is_empty(&out)?, "{path:?} home={home}: {out:?}");
        }
    }
    for bad in [json!(7), json!(null), json!(["a"]), json!({"a": 1})] {
        let input = json!({"conversationId": CHAT, "cwd": app.display().to_string(), "transcriptPath": bad}).to_string();
        let out = hook(
            &sandbox,
            "pre-invocation",
            Some("bo"),
            &app,
            input.as_bytes(),
        )?;
        assert!(is_empty(&out)?, "{bad}: {out:?}");
    }
    let without = json!({"conversationId": CHAT, "cwd": app.display().to_string()}).to_string();
    assert!(is_empty(&hook(
        &sandbox,
        "pre-invocation",
        Some("bo"),
        &app,
        without.as_bytes()
    )?)?);
    Ok(())
}

// a path that starts with `~/` is read from the `HOME` of the hook.
#[test]
fn a_path_with_a_tilde_is_read_from_the_home_of_the_hook() -> TestResult {
    let (sandbox, app) = noted()?;
    let lines = [checkpoint().to_string()];
    std::fs::write(sandbox.user_home().join("chat.jsonl"), lines.join("\n"))?;
    let out = invoke(&sandbox, &app, "~/chat.jsonl", Some(CHAT))?;
    let (text, _) = injected(&out)?;
    assert!(text.starts_with(HEAD), "{text}");
    let out = invoke(&sandbox, &app, "~/none.jsonl", Some(CHAT))?;
    assert!(is_empty(&out)?, "{out:?}");
    Ok(())
}

// the notes come from the session of the chat; without a good session there is no part for them, and a session without
// notes adds nothing: neither says that something did not arrive.
#[test]
fn no_session_or_no_notes_leave_the_notes_out() -> TestResult {
    let (sandbox, app) = noted()?;
    let path = record(&sandbox, "plain", &[checkpoint()])?;
    let shown = path.display().to_string();
    let plain = expected_start(&sandbox, "bo", &app)?;
    for conversation in [None, Some("bad chat!"), Some(""), Some("fresh-chat_1")] {
        let out = invoke(&sandbox, &app, &shown, conversation)?;
        let (text, notice) = injected(&out)?;
        assert_eq!(text, plain, "{conversation:?}");
        assert!(notice.is_none(), "{conversation:?}: {notice:?}");
    }
    Ok(())
}

// notes that do not arrive, and the ladder that is read from them: the lines that say so stand behind the opening and the person
// reads which commands were missing.
#[cfg(unix)]
#[test]
fn notes_that_do_not_arrive_are_said() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let (sandbox, app) = noted()?;
    let plain = expected_start(&sandbox, "bo", &app)?;
    let folder = sessions::folder(&sandbox);
    std::fs::write(
        folder.join(format!("{CHAT}.json")),
        "these notes are damaged",
    )?;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500))?;
    let path = record(&sandbox, "plain", &[checkpoint()]);
    let out = path.and_then(|path| invoke(&sandbox, &app, &path.display().to_string(), Some(CHAT)));
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700))?;
    let (text, notice) = injected(&out?)?;
    assert_eq!(
        text,
        format!(
            "{plain}\n\n(Your ladder did not arrive: kioku ladder shows it.)\n\n(How you were working did not arrive: kioku session show shows it.)"
        )
    );
    assert_eq!(
        notice.as_deref(),
        Some(
            "Kioku did not deliver all of the start of this chat: kioku ladder, kioku session show"
        )
    );
    Ok(())
}

// a house that does not answer, after a summary: the one fixed text, once; the same for any other failure.
#[test]
fn after_a_summary_the_failures_are_the_ones_of_the_start() -> TestResult {
    let (sandbox, app) = noted()?;
    let path = record(&sandbox, "plain", &[start_step(), checkpoint()])?;
    let input = chat_input("PreInvocation", &app, CHAT, &path.display().to_string());
    let lost = chat_input(
        "PreInvocation",
        &sandbox.outside(),
        CHAT,
        &path.display().to_string(),
    );
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-invocation"])
        .no_home()
        .agent("bo")
        .dir(&sandbox.outside())
        .stdin(lost.as_bytes())
        .run()?;
    let (text, notice) = injected(&out)?;
    assert_eq!(text, NO_ANSWER);
    assert!(
        notice.as_deref().is_some_and(
            |n| n.starts_with("Kioku does not answer, so this session goes without memory: ")
        ),
        "{notice:?}"
    );
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-invocation"])
        .agent("zq9")
        .dir(&app)
        .stdin(input.as_bytes())
        .run()?;
    let (text, notice) = injected(&out)?;
    assert!(
        text.starts_with("Kioku could not prepare the opening (it failed with code "),
        "{text}"
    );
    assert!(!text.contains("zq9"), "{text}");
    assert!(
        notice.as_deref().is_some_and(|n| n.contains("zq9")),
        "{notice:?}"
    );
    // and once given, the record says so and the next call is left alone.
    let after = record(
        &sandbox,
        "after",
        &[checkpoint(), step("SYSTEM_MESSAGE", &text)],
    )?;
    let out = invoke(&sandbox, &app, &after.display().to_string(), Some(CHAT))?;
    assert!(is_empty(&out)?, "{out:?}");
    Ok(())
}

// with the opening held by another writer the commands share the deadline of the moment: with a deadline of 4 seconds the
// answer comes after 2 and before 3.5; with none, the moment takes 5 seconds for them, between 3.5 and 6.
#[test]
fn the_commands_share_the_deadline_of_the_moment() -> TestResult {
    let (sandbox, app) = noted()?;
    let path = record(&sandbox, "plain", &[checkpoint()])?;
    let input = chat_input("PreInvocation", &app, CHAT, &path.display().to_string());
    let database = std::fs::read(sandbox.database())?;
    let writer = sandbox.raw()?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    let timed = |deadline: Option<&str>| -> Result<(Out, Duration), Box<dyn std::error::Error>> {
        let mut run = sandbox
            .kioku(&["hook", "antigravity", "pre-invocation"])
            .agent("bo")
            .dir(&app)
            .stdin(input.as_bytes());
        if let Some(seconds) = deadline {
            run = run.env("KIOKU_HOOK_DEADLINE", seconds);
        }
        let began = Instant::now();
        let out = run.run()?;
        Ok((out, began.elapsed()))
    };
    let (short, short_took) = timed(Some("4"))?;
    let (default, default_took) = timed(None)?;
    writer.execute_batch("ROLLBACK")?;
    for out in [&short, &default] {
        let (text, notice) = injected(out)?;
        assert!(text.starts_with(HEAD), "{text}");
        assert!(
            text.contains("(The opening did not arrive: kioku brief shows it.)"),
            "{text}"
        );
        assert!(
            notice.as_deref().is_some_and(|n| n.contains("kioku brief")),
            "{notice:?}"
        );
    }
    assert!(
        (2_000..=3_500).contains(&short_took.as_millis()),
        "{short_took:?}"
    );
    assert!(
        (3_500..=6_000).contains(&default_took.as_millis()),
        "{default_took:?}"
    );
    assert_eq!(std::fs::read(sandbox.database())?, database);
    Ok(())
}
