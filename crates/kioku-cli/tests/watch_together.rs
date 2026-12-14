//! The watch and the warning of a full window in the same answer, and who is watched: the two are independent (one that
//! fails does not silence the other, the watch does not spend the mark), the owner and the agents are watched and the
//! workers, the subagents and the callers that are not registered are not, a failure of any kind is silence, nothing but
//! the mark of the watch is written, and the deadline is the one of the moment.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/watch.rs"]
mod watch;
#[path = "support/window.rs"]
mod window;

use serde_json::{Value, json};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::time::{Duration, Instant};
use watch::{START, owner, pairs, phrases, say};
use window::{BATCH, PROMPT, Res, Window, said};

const OWNER_WARNING: &str = "Little room is left before the context compacts.";

/// A conversation whose last answer used 370000 tokens (the warning is due) and in which the owner said something that
/// sounds like a correction and nothing was saved.
fn full_and_unsaved() -> Vec<Value> {
    vec![
        owner("hi"),
        say(),
        owner("do not rush ahead"),
        said(370_000),
    ]
}

fn house() -> Res<Window> {
    let win = Window::new()?;
    phrases(&win, "do not rush ahead\n")?;
    Ok(win)
}

fn context(win: &Window, moment: &str, lines: &[Value]) -> Res<Option<String>> {
    watch::context_of(win, moment, lines)
}

// the warning and the line in the same answer: `additionalContext` carries the warning of the window, a line break and the
// line of the watch, in that order, in the moment of the person; the moment of the batch carries the warning alone.
#[test]
fn the_warning_and_the_line_go_in_one_context() -> Res<()> {
    let win = house()?;
    let text = context(&win, PROMPT, &full_and_unsaved())?.ok_or("no context")?;
    let (first, second) = text.split_once('\n').ok_or("no line break")?;
    assert!(first.starts_with(OWNER_WARNING), "{text}");
    assert!(first.contains("the owner of the house"), "{text}");
    assert!(second.starts_with(START), "{text}");
    assert!(second.contains("\"do not rush ahead\""), "{text}");
    assert_eq!(text.matches('\n').count(), 1, "{text}");
    let win = house()?;
    let text = context(&win, BATCH, &full_and_unsaved())?.ok_or("no context")?;
    assert!(
        text.starts_with(OWNER_WARNING) && !text.contains('\n') && !text.contains(START),
        "{text}"
    );
    Ok(())
}

// the warning alone is as it was: the exact text, with no line break, when the watch has nothing; and the line alone is
// without the warning when the window is not full.
#[test]
fn each_one_alone_is_as_it_was() -> Res<()> {
    let win = house()?;
    let calm = [owner("hi"), say(), owner("fine"), said(370_000)];
    let text = context(&win, PROMPT, &calm)?.ok_or("no context")?;
    assert!(
        text.starts_with(OWNER_WARNING) && !text.contains('\n'),
        "{text}"
    );
    assert!(!text.contains(START));
    let lines = [owner("hi"), say(), owner("do not rush ahead"), said(1_000)];
    let text = context(&win, PROMPT, &lines)?.ok_or("no context")?;
    assert!(
        text.starts_with(START) && !text.contains(OWNER_WARNING),
        "{text}"
    );
    Ok(())
}

// the watch does not spend or look at the mark of the window: it speaks again and again, it leaves only its own mark in
// the folder of the sessions, and the warning of the window is still there for when the context is full.
#[test]
fn the_watch_does_not_spend_the_mark_of_the_window() -> Res<()> {
    let win = house()?;
    let lines = [owner("hi"), say(), owner("do not rush ahead"), said(1_000)];
    let path = win.record(&watch::record_of(&lines))?;
    let call = win.call(PROMPT, &path);
    let session = call.session.clone().ok_or("session")?;
    for _ in 0..3 {
        assert!(
            win.answer(&call)?
                .context
                .is_some_and(|text| text.starts_with(START))
        );
    }
    assert!(!win.mark(&session).exists());
    let folder = win.sandbox.house().join(".kioku").join("session");
    assert_eq!(
        walk(&folder)?,
        [folder
            .join(format!("{session}.watch"))
            .display()
            .to_string()]
    );
    let full = win.record(&watch::record_of(&full_and_unsaved()))?;
    let mut again = win.call(PROMPT, &full);
    again.session = Some(session.clone());
    let first = win.answer(&again)?.context.ok_or("no context")?;
    assert!(first.starts_with(OWNER_WARNING), "{first}");
    assert!(win.mark(&session).exists());
    let second = win.answer(&again)?.context.ok_or("no context")?;
    assert!(
        second.starts_with(START),
        "the window has been given once: {second}"
    );
    Ok(())
}

// a mark of the window that is there already does not silence the watch; with no session, or with no folder of the sessions
// to keep its own mark, the watch has no count and is silent, as the window is.
#[test]
fn a_window_that_stays_quiet_does_not_silence_the_watch() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&full_and_unsaved()))?;
    let call = win.call(PROMPT, &path);
    assert!(
        win.answer(&call)?
            .context
            .is_some_and(|text| text.contains(OWNER_WARNING))
    );
    let second = win.answer(&call)?.context.ok_or("no context")?;
    assert!(second.starts_with(START), "{second}");
    let mut blocked = win.call(PROMPT, &path);
    std::fs::create_dir_all(win.sandbox.house().join(".kioku"))?;
    let folder = win.sandbox.house().join(".kioku").join("session");
    std::fs::remove_dir_all(&folder)?;
    std::fs::write(&folder, "a file where the folder of the sessions goes")?;
    blocked.session = Some("blocked-1".to_owned());
    assert_eq!(win.answer(&blocked)?.context, None);
    let mut none = win.call(PROMPT, &path);
    none.session = None;
    assert_eq!(win.answer(&none)?.context, None);
    Ok(())
}

// a watch that has nothing to say, or that cannot work, does not silence the warning: with the database broken the
// watch cannot know who calls and the warning still comes with its own text.
#[test]
fn a_watch_that_stays_quiet_does_not_silence_the_window() -> Res<()> {
    let win = house()?;
    std::fs::write(
        win.sandbox.database(),
        "this is not a database, just text that is long enough",
    )?;
    let text = context(&win, PROMPT, &full_and_unsaved())?.ok_or("no context")?;
    assert!(
        text.starts_with(OWNER_WARNING) && !text.contains(START),
        "{text}"
    );
    let win = house()?;
    let lines = [owner("hi"), say(), owner("fine"), said(370_000)];
    let text = context(&win, BATCH, &lines)?.ok_or("no context")?;
    assert!(
        text.starts_with(OWNER_WARNING) && !text.contains('\n'),
        "{text}"
    );
    Ok(())
}

// who is watched: the owner and any agent that is registered and is not a worker; a worker, nobody, an agent that does not
// exist, an empty one and one that is not UTF-8 are not.
#[test]
fn only_a_registered_caller_that_is_not_a_worker_is_watched() -> Res<()> {
    let mut win = house()?;
    let lines = [owner("hi"), say(), owner("do not rush ahead"), say()];
    for (agent, watched) in [
        (Some("bo"), true),
        (Some("pat"), true),
        (Some("wil"), false),
        (None, false),
        (Some("zq9"), false),
        (Some(""), false),
    ] {
        win.agent = agent.map(str::to_owned);
        assert_eq!(
            context(&win, PROMPT, &lines)?.is_some(),
            watched,
            "{agent:?}"
        );
        assert_eq!(context(&win, BATCH, &lines)?, None, "{agent:?}");
    }
    win.agent = None;
    win.agent_raw = Some(OsString::from_vec(vec![0xff]));
    assert!(context(&win, PROMPT, &lines)?.is_none());
    Ok(())
}

// the input cannot change who calls, and a subagent (an `agent_id` with something in it) is not watched, while an empty
// or a wrong one does not make a subagent.
#[test]
fn a_subagent_is_not_watched_and_the_input_cannot_change_who_calls() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&[
        owner("hi"),
        say(),
        owner("do not rush ahead"),
        say(),
    ]))?;
    for (extra, watched) in [
        (json!({"agent_id": "a1"}), false),
        (json!({"agent_id": ""}), true),
        (json!({"agent_id": 5}), true),
        (json!({"agent_id": null}), true),
        (
            json!({"agent": "wil", "KIOKU_AGENT": "wil", "agent_name": "wil"}),
            true,
        ),
    ] {
        for (moment, speaks) in [(PROMPT, watched), (BATCH, false)] {
            let mut call = win.call(moment, &path);
            call.extra = extra.clone();
            assert_eq!(win.answer(&call)?.warned(), speaks, "{extra} {moment}");
        }
    }
    Ok(())
}

// a worker hears the warning of the window with its own text and no line of the watch; the owner of the house hears both.
#[test]
fn a_worker_hears_only_the_window() -> Res<()> {
    let mut win = house()?;
    win.agent = Some("wil".to_owned());
    let text = context(&win, PROMPT, &full_and_unsaved())?.ok_or("no context")?;
    assert!(
        text.contains("whoever gave you the job") && !text.contains(START),
        "{text}"
    );
    Ok(())
}

fn silent(out: &harness::Out) {
    assert_eq!(out.stdout, "{}\n", "{out:?}");
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
}

// with no house, with a house that does not exist, with the variable empty and with a folder that is not a house the
// watch says nothing, writes nothing and exits with 0.
#[test]
fn without_a_house_the_watch_is_silent() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&pairs(16, "chat")))?;
    let outside = win.sandbox.outside();
    for moment in [PROMPT, BATCH] {
        let mut call = win.call(moment, &path);
        call.extra = json!({"cwd": outside.display().to_string()});
        let bytes = win.input(&call).to_string();
        silent(&win.run_tweaked(&call, bytes.as_bytes(), |run| run.no_home().dir(&outside))?);
        let missing = outside.join("missing");
        silent(&win.run_tweaked(&call, bytes.as_bytes(), |run| {
            run.home_var(&missing.display().to_string()).dir(&outside)
        })?);
        assert!(!missing.exists());
        silent(&win.run_tweaked(&call, bytes.as_bytes(), |run| {
            run.home_var("").dir(&outside)
        })?);
        let plain = outside.join("plain");
        std::fs::create_dir_all(&plain)?;
        silent(&win.run_tweaked(&call, bytes.as_bytes(), |run| {
            run.home_var(&plain.display().to_string()).dir(&plain)
        })?);
        assert!(!plain.join(".kioku").exists());
    }
    Ok(())
}

// an input that is broken in each way, and a record that cannot be used, are silence.
#[test]
fn a_broken_input_or_record_is_silence() -> Res<()> {
    let win = house()?;
    let lines = watch::record_of(&pairs(16, "chat"));
    let path = win.record(&lines)?;
    let call = win.call(PROMPT, &path);
    let good = win.input(&call);
    for bytes in [
        "",
        "[1]",
        "null",
        "\"x\"",
        "5",
        "{}",
        "{\"cwd\":",
        "{\"a\":1} {\"b\":2}",
        "{\"a\":1} x",
        "\u{feff}{}",
    ] {
        silent(&win.run_bytes(&call, bytes.as_bytes())?);
    }
    silent(&win.run_bytes(&call, &[0xff, 0xfe, b'{', b'}'])?);
    assert!(win.answer(&call)?.warned());
    for record in [
        json!(null),
        json!(5),
        json!(["x"]),
        json!(""),
        json!("relative.jsonl"),
        json!("~"),
        json!("~x/a.jsonl"),
        json!(true),
    ] {
        let mut bad = good.clone();
        if let Some(object) = bad.as_object_mut() {
            object.insert("transcript_path".to_owned(), record.clone());
        }
        silent(&win.run_bytes(&call, bad.to_string().as_bytes())?);
    }
    let mut missing = good.clone();
    if let Some(object) = missing.as_object_mut() {
        object.remove("transcript_path");
        silent(&win.run_bytes(&call, Value::Object(object.clone()).to_string().as_bytes())?);
        object.insert(
            "transcript_path".to_owned(),
            json!(win.sandbox.outside().display().to_string()),
        );
        silent(&win.run_bytes(&call, Value::Object(object.clone()).to_string().as_bytes())?);
    }
    Ok(())
}

// a record with `~/` is read with the `HOME` of the process.
#[test]
fn a_record_with_a_tilde_is_read_from_the_home_of_the_process() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&pairs(16, "chat")))?;
    let name = path
        .file_name()
        .ok_or("name")?
        .to_string_lossy()
        .into_owned();
    std::fs::rename(&path, win.sandbox.user_home().join(&name))?;
    let call = win.call(PROMPT, &path);
    let mut input = win.input(&call);
    if let Some(object) = input.as_object_mut() {
        object.insert("transcript_path".to_owned(), json!(format!("~/{name}")));
    }
    let out = win.run_bytes(&call, input.to_string().as_bytes())?;
    assert!(window::parse(&out, "UserPromptSubmit")?.warned(), "{out:?}");
    Ok(())
}

// the watch writes nothing but its mark: after it speaks, the house has the same entries and the mark of the count of the
// session, and the phrases are as they were.
#[test]
fn the_watch_writes_nothing_but_its_mark() -> Res<()> {
    let win = house()?;
    let kioku = win.sandbox.house().join(".kioku");
    let names = || -> Res<Vec<String>> {
        let mut found: Vec<String> = Vec::new();
        for entry in walk(&kioku)? {
            if !entry.ends_with("-shm") && !entry.ends_with("-wal") {
                found.push(entry);
            }
        }
        found.sort();
        Ok(found)
    };
    let file = kioku.join("watch").join("corrections");
    let phrases_before = std::fs::read(&file)?;
    let before = names()?;
    let path = win.record(&watch::record_of(&[
        owner("hi"),
        say(),
        owner("do not rush ahead"),
        say(),
    ]))?;
    let call = win.call(PROMPT, &path);
    let session = call.session.clone().ok_or("session")?;
    assert!(win.answer(&call)?.warned());
    assert!(!win.answer(&win.call(BATCH, &path))?.warned());
    let folder = kioku.join("session");
    let mut expected = before;
    if !expected.contains(&folder.display().to_string()) {
        expected.push(folder.display().to_string());
    }
    expected.push(
        folder
            .join(format!("{session}.watch"))
            .display()
            .to_string(),
    );
    expected.sort();
    assert_eq!(names()?, expected);
    assert_eq!(std::fs::read(&file)?, phrases_before);
    Ok(())
}

fn walk(dir: &std::path::Path) -> Res<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        found.push(path.display().to_string());
        if path.is_dir() {
            found.extend(walk(&path)?);
        }
    }
    Ok(found)
}

// the watch never costs the warning its time: with 15 MiB of old lines behind a fresh usage the warning is found at once,
// and the watch, which has to read all of them to know that nothing is there, gives up in time and the warning comes.
#[test]
fn a_slow_watch_does_not_cost_the_warning() -> Res<()> {
    let win = house()?;
    // each line has the word that makes the watch parse it, and a long list of numbers that is slow to parse
    let pad = format!(
        "{{\"type\":\"user\",\"subtype\":\"info\",\"x\":[{}0]}}",
        "[0],".repeat(500_000)
    );
    let mut record = window::Record::default();
    for _ in 0..8 {
        record = record.raw(&pad);
    }
    let record = record.with(&said(380_000));
    for moment in [PROMPT, BATCH] {
        let path = win.record(&record)?;
        let mut call = win.call(moment, &path);
        call.env = vec![("KIOKU_HOOK_DEADLINE".to_owned(), "1".to_owned())];
        let started = Instant::now();
        let answer = win.answer(&call)?;
        let took = started.elapsed();
        assert!(answer.warned(), "{moment}: {took:?}");
        assert!(took < Duration::from_millis(1_500), "{moment}: {took:?}");
    }
    Ok(())
}

// the deadline of the moment covers the watch: a database that another writer holds makes the answer empty once the
// watch had to stop, at sixty percent of the deadline, and the next call speaks once the writer lets go.
#[test]
fn a_database_that_is_held_is_silence_at_the_deadline() -> Res<()> {
    let win = house()?;
    let path = win.record(&watch::record_of(&[
        owner("hi"),
        say(),
        owner("do not rush ahead"),
        say(),
    ]))?;
    let mut call = win.call(PROMPT, &path);
    call.env = vec![("KIOKU_HOOK_DEADLINE".to_owned(), "2".to_owned())];
    let writer = win.sandbox.raw()?;
    writer.execute_batch(
        "PRAGMA locking_mode=exclusive; BEGIN EXCLUSIVE; SELECT count(*) FROM agent;",
    )?;
    let started = Instant::now();
    let held = win.answer(&call)?;
    let time = started.elapsed();
    writer.execute_batch("ROLLBACK")?;
    drop(writer);
    assert!(!held.warned());
    assert!(
        time >= Duration::from_millis(1_000) && time < Duration::from_millis(4_500),
        "{time:?}"
    );
    assert!(win.answer(&call)?.warned());
    Ok(())
}

// the deadline of the moment is 5 seconds when none is given, and a record that does not open (a pipe with nobody on the
// other side) is cut at it with silence.
#[test]
fn a_record_that_does_not_open_is_cut_at_the_deadline() -> Res<()> {
    let win = house()?;
    let path = win.sandbox.root().join("pipe.jsonl");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&path)
            .status()?
            .success()
    );
    for moment in [PROMPT, BATCH] {
        let call = win.call(moment, &path);
        let started = Instant::now();
        assert!(!win.answer(&call)?.warned());
        let time = started.elapsed();
        assert!(
            time >= Duration::from_secs(4) && time < Duration::from_millis(9_500),
            "{moment}: {time:?}"
        );
    }
    let mut short = win.call(PROMPT, &path);
    short.env = vec![("KIOKU_HOOK_DEADLINE".to_owned(), "2".to_owned())];
    let started = Instant::now();
    assert!(!win.answer(&short)?.warned());
    assert!(started.elapsed() < Duration::from_millis(4_500));
    Ok(())
}
