//! What the warning of a full window says and to whom, and the form of the answer: facts and not orders, in English and
//! ASCII, with the owner of the house for an agent and whoever gave the job for a worker, one object with only the
//! context, an empty object when there is nothing to say, and the names of the moments, which are exact.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use window::{BATCH, COMPACT, PROMPT, Record, Res, Window, said};

const OPENING: &str = "Little room is left before the context compacts.";

fn warning(win: &Window, moment: &str) -> Res<String> {
    let path = win.record(&Record::default().with(&said(370_000)))?;
    let call = win.call(moment, &path);
    let answer = win.answer(&call)?;
    assert!(answer.message.is_none(), "{:?}", answer.value);
    assert_eq!(answer.value.as_object().map(serde_json::Map::len), Some(1));
    answer.context.ok_or_else(|| "no warning".into())
}

fn common(text: &str) {
    assert!(text.starts_with(OPENING), "{text}");
    for word in [
        "kioku session show",
        "kioku session agree",
        "kioku session pending",
    ] {
        assert!(text.contains(word), "{word}: {text}");
    }
    let lower = text.to_lowercase();
    for word in ["mandatory", "required", "obligatory", "must"] {
        assert!(!lower.contains(word), "{word}: {text}");
    }
    for start in [
        "Tell",
        "Do not",
        "Never",
        "Please",
        "You must",
        "Make sure",
        "Remember",
        "Always",
        "Ask",
    ] {
        let begins = text
            .split(". ")
            .any(|sentence| sentence.trim_start().starts_with(start));
        assert!(!begins, "{start}: {text}");
    }
    // no name of a person or a project: apart from the first word of a sentence, no word begins with a capital
    for sentence in text.split(". ") {
        for word in sentence.split_whitespace().skip(1) {
            assert!(
                !word.starts_with(|c: char| c.is_uppercase()),
                "{word}: {text}"
            );
        }
    }
    assert!(text.bytes().all(|b| (0x20..=0x7e).contains(&b)), "{text}");
    for bad in ['|', '/'] {
        assert!(!text.contains(bad), "{text}");
    }
    assert!(!text.contains("KIOKU_HOME"));
    assert!(text.chars().count() <= 1500);
}

fn owner(text: &str) {
    common(text);
    assert!(text.contains("the owner of the house"), "{text}");
    assert!(!text.contains("gave you the job"), "{text}");
}

fn worker(text: &str) {
    common(text);
    assert!(text.contains("whoever gave you the job"), "{text}");
    assert!(!text.to_lowercase().contains("owner"), "{text}");
}

// an agent, nobody, an agent that does not exist, one that is not UTF-8 and one that is empty hear the text of the owner
// of the house; a worker hears the one of whoever gave it the job, in both moments.
#[test]
fn each_one_hears_what_is_theirs() -> Res<()> {
    let mut win = Window::new()?;
    for moment in [PROMPT, BATCH] {
        owner(&warning(&win, moment)?);
    }
    win.agent = None;
    owner(&warning(&win, PROMPT)?);
    win.agent = Some("zq9".to_owned());
    owner(&warning(&win, PROMPT)?);
    win.agent = Some(String::new());
    owner(&warning(&win, PROMPT)?);
    win.agent_raw = Some(harness::not_unicode());
    owner(&warning(&win, PROMPT)?);
    win.agent_raw = None;
    win.agent = Some("wil".to_owned());
    for moment in [PROMPT, BATCH] {
        worker(&warning(&win, moment)?);
    }
    Ok(())
}

// who calls is the environment and not the input: a field of the input that names a worker changes nothing.
#[test]
fn the_input_cannot_change_who_calls() -> Res<()> {
    let win = Window::new()?;
    let path = win.record(&Record::default().with(&said(370_000)))?;
    let mut call = win.call(PROMPT, &path);
    call.extra = serde_json::json!({"agent": "wil", "KIOKU_AGENT": "wil", "agent_name": "wil"});
    owner(&win.answer(&call)?.context.ok_or("no warning")?);
    Ok(())
}

// reading the class of the agent changes nothing in the house outside of the folder of the sessions, and the warning
// comes out when the database is broken or cannot be read, with the text of the owner.
#[test]
fn the_class_of_the_agent_is_read_and_nothing_is_written() -> Res<()> {
    let mut win = Window::new()?;
    win.agent = Some("wil".to_owned());
    let kioku = win.sandbox.house().join(".kioku");
    let names = |dir: &std::path::Path| -> Res<Vec<String>> {
        let mut found: Vec<String> = std::fs::read_dir(dir)?
            .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()?;
        found.retain(|n| n != "session" && !n.ends_with("-shm") && !n.ends_with("-wal"));
        found.sort();
        Ok(found)
    };
    // the pages of the journal go into the database first, so a write shows as other bytes in the database
    let settled = |db: &std::path::Path| -> Res<Vec<u8>> {
        let conn = rusqlite::Connection::open(db)?;
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        drop(conn);
        Ok(std::fs::read(db)?)
    };
    let bytes = settled(&win.sandbox.database())?;
    let before = names(&kioku)?;
    let wal = kioku.join("kioku.db-wal");
    let wal_before = std::fs::metadata(&wal).map(|m| m.len()).ok();
    worker(&warning(&win, PROMPT)?);
    assert_eq!(names(&kioku)?, before);
    if wal_before.is_none() {
        // two connections that close at once can leave the journal behind, empty; one with pages would be a write
        assert_eq!(std::fs::metadata(&wal).map_or(0, |m| m.len()), 0);
    }
    assert!(
        settled(&win.sandbox.database())? == bytes,
        "the database changed"
    );
    std::fs::write(
        win.sandbox.database(),
        "this is not a database, just text that is long enough",
    )?;
    std::fs::remove_file(kioku.join("kioku.db-wal")).ok();
    std::fs::remove_file(kioku.join("kioku.db-shm")).ok();
    owner(&warning(&win, BATCH)?);
    Ok(())
}

// the shape: an empty object when there is nothing to say, in each of the three moments, and one object with only the
// event and the context when there is, with the name of the event of the platform.
#[test]
fn the_answer_is_an_empty_object_or_only_the_context() -> Res<()> {
    let win = Window::new()?;
    let path = win.record(&Record::default().with(&said(100_000)))?;
    for moment in [PROMPT, BATCH, COMPACT] {
        let call = win.call(moment, &path);
        let out = win.run(&call)?;
        assert_eq!(out.stdout, "{}\n", "{moment}");
        assert_eq!(out.code, 0);
        assert!(out.stderr.is_empty());
    }
    Ok(())
}

// the names of the moments are exact: another capital, an underscore, the name of the event and the moments that do not
// exist are refused with code 1 and the names that do exist; a command that is badly written ends with 1 too, because
// on these two moments a 2 would stop the message or the batch.
#[test]
fn the_names_are_exact_and_a_bad_command_ends_with_one() -> Res<()> {
    let win = Window::new()?;
    for bad in [
        "UserPromptSubmit",
        "user_prompt_submit",
        "User-Prompt-Submit",
        "PostToolBatch",
        "post_tool_batch",
        "Post-Tool-Batch",
        "PostCompact",
        "post-compact",
        "post_compact",
        "SessionStartCompact",
        "session_start_compact",
    ] {
        let out = win
            .sandbox
            .kioku(&["hook", "claude-code", bad])
            .agent("bo")
            .run()?;
        assert_eq!(out.code, 1, "{bad}");
        assert!(out.stdout.is_empty(), "{bad}");
        assert!(
            out.stderr.starts_with(&format!(
                "kioku: unknown event '{bad}' for platform 'claude-code'\nhint: "
            )),
            "{bad}: {}",
            out.stderr
        );
        for name in [PROMPT, BATCH, COMPACT] {
            assert!(out.stderr.contains(name), "{bad}: {}", out.stderr);
        }
    }
    for (args, first) in [
        (
            vec!["hook", "claude-code", BATCH, "extra"],
            "kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]",
        ),
        (
            vec!["hook", "claude-code", PROMPT, "extra"],
            "kioku: usage: kioku hook <platform> <event> [--agent <name>] [--home <folder>]",
        ),
        (
            vec!["hook", "claude-code", PROMPT, "--bogus"],
            "kioku: unknown option --bogus",
        ),
        (
            vec!["hook", "claude-code", BATCH, "--bogus"],
            "kioku: unknown option --bogus",
        ),
    ] {
        let out = win.sandbox.kioku(&args).agent("bo").run()?;
        assert_eq!(out.code, 1, "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert_eq!(out.stderr.lines().next(), Some(first), "{args:?}");
    }
    Ok(())
}
