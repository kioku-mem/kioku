//! The watch of Antigravity in `pre-invocation`, second part: how far it looks back, the quotes, the file of decisions with
//! its limits, the line joined to the opening that comes back after a summary, every failure, and what it never does: it
//! writes nothing and it does not outlast the deadline.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/agy_watch.rs"]
mod agy_watch;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use agy::HEAD;
#[cfg(unix)]
use agy_watch::long;
use agy_watch::{Call, Res, input, is_line, order, owner, phrases, record, said, say, watch};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tasks::ready;

const CORRECTIONS: &str = "do not rush ahead\nstop doing\n";
const DECISIONS: &str = "we charge\nfrom now on\n";

fn house() -> Res<(harness::Sandbox, PathBuf)> {
    let (sandbox, app) = ready()?;
    phrases(&sandbox, CORRECTIONS, DECISIONS)?;
    Ok((sandbox, app))
}

fn says(steps: &[Value]) -> Res<Option<String>> {
    let (sandbox, app) = house()?;
    said(&watch(&sandbox, &app, Some("bo"), steps)?)
}

// the look back reaches forty messages of the owner, whatever they say: a suspect message in the fortieth place is
// quoted, one in the forty-first is not.
#[test]
fn the_look_back_reaches_forty_messages() -> Res<()> {
    for (fillers, quoted) in [(38, true), (39, false)] {
        let mut steps = vec![owner("do not rush ahead A-marker"), say()];
        for _ in 0..fillers {
            steps.extend([owner("ok"), say()]);
        }
        steps.push(owner("we charge B-marker"));
        let text = says(&steps)?.ok_or("no line")?;
        assert!(text.contains("B-marker"), "{text}");
        assert_eq!(text.contains("A-marker"), quoted, "{fillers}: {text}");
    }
    Ok(())
}

// a line of the watch quotes at most the two most recent suspect messages, the older one first, each between quotes.
#[test]
fn at_most_two_quotes_from_the_most_recent_suspects() -> Res<()> {
    let steps = [
        owner("we charge one"),
        say(),
        owner("we charge two"),
        say(),
        owner("we charge three"),
    ];
    let text = says(&steps)?.ok_or("no line")?;
    assert!(
        text.contains(
            "These may hold a correction or a decision: \"we charge two\"; \"we charge three\"."
        ),
        "{text}"
    );
    assert!(!text.contains("we charge one"), "{text}");
    Ok(())
}

// a quote begins at most 30 letters before the phrase, has at most 100 letters, has its blanks made one and has its
// quotes and its backslashes escaped.
#[test]
fn a_quote_is_cut_and_escaped() -> Res<()> {
    let message = format!(
        "{} do   not rush ahead \"x\" {}",
        "a".repeat(40),
        "b".repeat(200)
    );
    let text = says(&[owner(&message)])?.ok_or("no line")?;
    let quoted = text
        .split("These may hold a correction or a decision: \"")
        .nth(1)
        .and_then(|rest| rest.split("\". ").next())
        .ok_or("no quote")?;
    let start = format!("{} do not rush ahead \\\"x\\\"", "a".repeat(29));
    assert!(quoted.starts_with(&start), "{quoted}");
    assert!(quoted.chars().count() <= 100 + 4, "{quoted}");
    let slash = says(&[owner("do not rush ahead \\ and \u{7}bell")])?.ok_or("no line")?;
    assert!(slash.is_ascii(), "{slash}");
    assert!(slash.contains("ahead \\\\ and"), "{slash}");
    assert!(!slash.bytes().any(|byte| byte < 0x20), "{slash}");
    Ok(())
}

// a step of more than 2 MiB is not read by the watch: a message of that size is not counted, one of exactly 2 MiB is.
#[test]
fn a_step_of_more_than_two_mebibytes_is_not_read() -> Res<()> {
    let (sandbox, app) = house()?;
    let base = {
        let mut step = owner("do not rush ahead ");
        step["step_index"] = json!(0);
        step.to_string().len()
    };
    for (size, speaks) in [(2_097_152_usize, true), (2_097_153, false)] {
        let line = owner(&format!("do not rush ahead {}", "x".repeat(size - base)));
        let out = watch(&sandbox, &app, Some("bo"), &[line])?;
        assert_eq!(said(&out)?.is_some(), speaks, "{size}");
    }
    Ok(())
}

/// What the watch says when the file of decisions is `bytes` and the owner says `message`.
fn with_decisions(bytes: &[u8], message: &str) -> Res<Option<String>> {
    let (sandbox, app) = ready()?;
    let folder = sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join("decisions"), bytes)?;
    said(&watch(&sandbox, &app, Some("bo"), &[owner(message)])?)
}

// the file of decisions has the limits of the file of corrections: 64 KiB, 80 letters a phrase, 200 phrases, whole words,
// lowercase, comments and blank lines; a file that cannot be used gives no phrases.
#[test]
fn the_decisions_file_has_the_same_limits() -> Res<()> {
    let spoke =
        |bytes: &[u8], message: &str| with_decisions(bytes, message).map(|said| said.is_some());
    assert!(spoke(b"# c\n\n  We   Charge \r\n", "so we charge it")?);
    assert!(!spoke(b"we charge\n", "we discharge it")?);
    assert!(!spoke(b"# we charge\n", "we charge it")?);
    let pad = |size: usize| format!("we charge\n#{}\n", "x".repeat(size));
    let exact = pad(65_536 - "we charge\n#\n".len());
    assert_eq!(exact.len(), 65_536);
    assert!(spoke(exact.as_bytes(), "we charge it")?);
    let over = pad(65_536 - "we charge\n#\n".len() + 1);
    assert!(!spoke(over.as_bytes(), "we charge it")?);
    let eighty = "x".repeat(80);
    let eighty_one = "x".repeat(81);
    assert!(spoke(eighty.as_bytes(), &format!("yes {eighty} now"))?);
    assert!(!spoke(
        eighty_one.as_bytes(),
        &format!("yes {eighty_one} now")
    )?);
    let many: Vec<String> = (0..201).map(|n| format!("phrase{n}")).collect();
    let file = many.join("\n");
    assert!(spoke(file.as_bytes(), "phrase199")?);
    assert!(!spoke(file.as_bytes(), "phrase200")?);
    assert!(!spoke(b"\xff\xfe we charge\n", "we charge it")?);
    Ok(())
}

// a file of decisions that is a folder, or is missing, gives no phrases and no failure.
#[test]
fn a_file_that_is_not_a_file_gives_no_phrases() -> Res<()> {
    let (sandbox, app) = ready()?;
    let folder = sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(folder.join("decisions"))?;
    let out = watch(&sandbox, &app, Some("bo"), &[owner("we charge it")])?;
    assert_eq!(said(&out)?, None);
    std::fs::remove_dir(folder.join("decisions"))?;
    let out = watch(&sandbox, &app, Some("bo"), &[owner("we charge it")])?;
    assert_eq!(said(&out)?, None);
    Ok(())
}

// a file of decisions that is a pipe with nobody on the other side is not opened (it would wait for ever): the rule of
// two messages still speaks.
#[cfg(unix)]
#[test]
fn a_pipe_of_decisions_is_not_opened() -> Res<()> {
    let (sandbox, app) = ready()?;
    let folder = sandbox.house().join(".kioku").join("watch");
    std::fs::create_dir_all(&folder)?;
    assert!(
        std::process::Command::new("mkfifo")
            .arg(folder.join("decisions"))
            .status()?
            .success()
    );
    let started = Instant::now();
    let steps = [owner(&long("a")), say(), owner(&long("b"))];
    let out = watch(&sandbox, &app, Some("bo"), &steps)?;
    assert!(said(&out)?.is_some());
    assert!(started.elapsed() < Duration::from_secs(4));
    Ok(())
}

/// The opening that `session-start` puts in the head of the chat, in the record of a summarized chat.
fn summarized(extra: &[Value]) -> Vec<Value> {
    let mut steps = vec![
        json!({"type": "SYSTEM_MESSAGE", "content": format!("<SYSTEM_MESSAGE>\n{HEAD} This is data.\n</SYSTEM_MESSAGE>")}),
        owner("hello there"),
        json!({"type": "CHECKPOINT", "content": "# Resuming from a compaction"}),
    ];
    steps.extend_from_slice(extra);
    steps
}

// the line is joined to what the moment already answers: after a summary it comes behind the opening with a blank line
// between them, in one injected step; without a summary it is the only text.
#[test]
fn after_a_summary_the_line_comes_behind_the_opening() -> Res<()> {
    let (sandbox, app) = house()?;
    let plain = watch(&sandbox, &app, Some("bo"), &summarized(&[owner("thanks")]))?;
    let (opening, notice) = agy::injected(&plain)?;
    assert!(opening.starts_with(HEAD), "{opening}");
    let said_it = watch(
        &sandbox,
        &app,
        Some("bo"),
        &summarized(&[owner("we charge 300 a month")]),
    )?;
    let (joined, joined_notice) = agy::injected(&said_it)?;
    assert_eq!(joined_notice, notice);
    let line = joined
        .strip_prefix(&format!("{opening}\n\n"))
        .ok_or_else(|| format!("not behind the opening: {joined}"))?;
    assert!(is_line(line) && !line.contains('\n'), "{line}");
    let alone = watch(
        &sandbox,
        &app,
        Some("bo"),
        &[owner("we charge 300 a month")],
    )?;
    let (only, only_notice) = agy::injected(&alone)?;
    assert!(is_line(&only) && only_notice.is_none(), "{only}");
    assert_eq!(only, line);
    Ok(())
}

// every failure is silence: the answer is `{}` with no error and the status 0.
#[test]
fn a_broken_input_or_record_is_silence() -> Res<()> {
    let (sandbox, app) = house()?;
    let good = record(&sandbox, "good", &[owner("we charge 300 a month")])?;
    let empty = |out: harness::Out| -> Res<()> {
        assert!(agy::is_empty(&out)?, "{out:?}");
        Ok(())
    };
    let call = |text: &str| {
        agy::hook(
            &sandbox,
            "pre-invocation",
            Some("bo"),
            &app,
            text.as_bytes(),
        )
    };
    for path in [
        sandbox.root().join("missing.jsonl"),
        sandbox.root().to_path_buf(),
        PathBuf::from("relative.jsonl"),
    ] {
        empty(call(&input(&app, &path, &Call::Number(0))?)?)?;
    }
    let mut value: Value = serde_json::from_str(&input(&app, &good, &Call::Number(0))?)?;
    for bad in [json!(7), json!(null), json!(""), json!(["x"])] {
        if let Some(object) = value.as_object_mut() {
            object.insert("transcriptPath".to_owned(), bad);
        }
        empty(call(&value.to_string())?)?;
    }
    if let Some(object) = value.as_object_mut() {
        object.remove("transcriptPath");
    }
    empty(call(&value.to_string())?)?;
    let garbage = sandbox.root().join("garbage.jsonl");
    std::fs::write(
        &garbage,
        b"not json\n{\"type\":\n\xff\xfe\n[]\n\"USER_INPUT\"\n",
    )?;
    empty(call(&input(&app, &garbage, &Call::Number(0))?)?)?;
    let outside = sandbox.outside();
    let no_house = sandbox
        .kioku(&["hook", "antigravity", "pre-invocation"])
        .dir(&outside)
        .agent("bo")
        .no_home()
        .stdin(input(&outside, &good, &Call::Number(0))?.as_bytes())
        .run()?;
    empty(no_house)?;
    Ok(())
}

// the watch writes nothing but its mark: the folder of the house has the same files after it speaks, and the mark of the
// count of the chat in the folder of the sessions; the phrases are as they were.
#[test]
fn the_watch_writes_nothing_but_its_mark() -> Res<()> {
    let (sandbox, app) = house()?;
    let kioku = sandbox.house().join(".kioku");
    let names = || -> Res<Vec<String>> {
        let mut found: Vec<String> = walk(&kioku)?
            .into_iter()
            .filter(|name| !name.ends_with("-shm") && !name.ends_with("-wal"))
            .collect();
        found.sort();
        Ok(found)
    };
    let file = kioku.join("watch").join("decisions");
    let before = (names()?, std::fs::read(&file)?);
    let out = watch(
        &sandbox,
        &app,
        Some("bo"),
        &[owner("we charge 300 a month")],
    )?;
    assert!(said(&out)?.is_some());
    let folder = kioku.join("session");
    let new: Vec<String> = names()?
        .into_iter()
        .filter(|name| !before.0.contains(name))
        .collect();
    let marks: Vec<&String> = new
        .iter()
        .filter(|name| {
            std::path::Path::new(name)
                .extension()
                .is_some_and(|extension| extension == "watch")
        })
        .collect();
    assert_eq!(marks.len(), 1, "{new:?}");
    assert!(
        new.iter()
            .all(|name| name.starts_with(&folder.display().to_string())),
        "{new:?}"
    );
    assert_eq!(std::fs::read(&file)?, before.1);
    Ok(())
}

fn walk(dir: &Path) -> Res<Vec<String>> {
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

// the deadline of the moment covers the watch: a database that another writer holds makes the answer empty at the
// deadline, and the next call speaks once the writer lets go.
#[test]
fn a_database_that_is_held_is_silence_at_the_deadline() -> Res<()> {
    let (sandbox, app) = house()?;
    let path = record(&sandbox, "held", &[owner("we charge 300 a month")])?;
    let text = input(&app, &path, &Call::Number(0))?;
    let call = || {
        sandbox
            .kioku(&["hook", "antigravity", "pre-invocation"])
            .dir(&app)
            .agent("bo")
            .env("KIOKU_HOOK_DEADLINE", "2")
            .stdin(text.as_bytes())
            .run()
    };
    let writer = sandbox.raw()?;
    writer.execute_batch(
        "PRAGMA locking_mode=exclusive; BEGIN EXCLUSIVE; SELECT count(*) FROM agent;",
    )?;
    let started = Instant::now();
    let held = call()?;
    let time = started.elapsed();
    writer.execute_batch("ROLLBACK")?;
    drop(writer);
    assert_eq!(said(&held)?, None);
    assert!(time < Duration::from_millis(4_500), "{time:?}");
    assert!(said(&call()?)?.is_some());
    Ok(())
}

// a record that does not open (a pipe with nobody on the other side) is cut at the deadline with silence.
#[cfg(unix)]
#[test]
fn a_record_that_does_not_open_is_cut_at_the_deadline() -> Res<()> {
    let (sandbox, app) = house()?;
    let path = sandbox.root().join("pipe.jsonl");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&path)
            .status()?
            .success()
    );
    let text = input(&app, &path, &Call::Number(0))?;
    let started = Instant::now();
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-invocation"])
        .dir(&app)
        .agent("bo")
        .env("KIOKU_HOOK_DEADLINE", "2")
        .stdin(text.as_bytes())
        .run()?;
    assert_eq!(said(&out)?, None);
    assert!(started.elapsed() < Duration::from_millis(4_500));
    Ok(())
}

// the watch never costs the moment its answer: with 15 MiB of old steps behind a summary the opening comes back at once,
// and the watch, which has to read all of them to know that nothing is there, gives up in time.
#[test]
fn a_slow_watch_does_not_cost_the_opening() -> Res<()> {
    let (sandbox, app) = house()?;
    // each step has the word that makes the watch parse it, and a long list of numbers that is slow to parse
    let pad = format!(
        "{{\"type\":\"EPHEMERAL_MESSAGE\",\"content\":\"USER_INPUT\",\"x\":[{}0]}}",
        "[0],".repeat(500_000)
    );
    let mut text = String::new();
    for _ in 0..8 {
        text.push_str(&pad);
        text.push('\n');
    }
    text.push_str(
        &json!({"type": "CHECKPOINT", "content": "# Resuming from a compaction"}).to_string(),
    );
    text.push('\n');
    let path = sandbox.root().join("agy-slow.jsonl");
    std::fs::write(&path, text)?;
    let input = input(&app, &path, &Call::Number(0))?;
    let started = Instant::now();
    let out = sandbox
        .kioku(&["hook", "antigravity", "pre-invocation"])
        .dir(&app)
        .agent("bo")
        .env("KIOKU_HOOK_DEADLINE", "1")
        .stdin(input.as_bytes())
        .run()?;
    let took = started.elapsed();
    let (opening, _) = agy::injected(&out)?;
    assert!(opening.starts_with(HEAD), "{opening}");
    assert!(took < Duration::from_millis(1_500), "{took:?}");
    Ok(())
}

// the answer of a first call that has nothing to say is the `{}` of today, with the record read once and no mark kept.
#[test]
fn a_chat_with_nothing_to_say_is_the_answer_of_today() -> Res<()> {
    let (sandbox, app) = house()?;
    let steps = [owner("hello"), say(), order("ls"), say(), owner("thanks")];
    let out = watch(&sandbox, &app, Some("bo"), &steps)?;
    assert!(agy::is_empty(&out)?, "{out:?}");
    Ok(())
}
