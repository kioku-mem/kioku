//! The hooks, few and true: a call to a tool of the server named after an order is that order, the line of the watch
//! asks the house what the caller wrote, says the fact, speaks only when the person writes and rests after it, and the
//! watch of Antigravity counts the same writes.

#[path = "support/agy.rs"]
mod agy;
#[path = "support/agy_watch.rs"]
mod agy_watch;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;
#[path = "support/tasks.rs"]
mod tasks;
#[path = "support/watch.rs"]
mod watch;
#[path = "support/window.rs"]
mod window;

use harness::TestResult;
use serde_json::{Value, json};
use stops::{Rec, World};
use watch::{START, own_line, owner, phrases, record_of, say};
use window::{BATCH, PROMPT, Res, Window};

/// A time before any write of a test, and one after all of them.
const PAST: &str = "2001-01-01T00:00:00.000Z";
const FUTURE: &str = "2999-01-01T00:00:00.000Z";

/// Each tool of the server with a name, a good input for it, and the same order through the terminal.
fn named_and_typed() -> Vec<(&'static str, Value, &'static str)> {
    vec![
        ("memory_brief", json!({}), "kioku brief"),
        (
            "memory_search",
            json!({"words": "gate"}),
            "kioku search gate",
        ),
        ("memory_show", json!({"what": "1"}), "kioku show 1"),
        (
            "memory_thing",
            json!({"name": "gate"}),
            "kioku thing gate --all",
        ),
        (
            "memory_save",
            json!({"kind": "lesson", "title": "t", "body": "b"}),
            "kioku save --kind lesson -- t b",
        ),
        (
            "memory_supersede",
            json!({"number": 1, "reason": "r", "title": "t", "body": "b"}),
            "kioku supersede 1 --reason r -- t b",
        ),
        ("memory_jot", json!({"text": "x"}), "kioku jot x"),
        (
            "memory_open_task",
            json!({"title": "t", "why": "w"}),
            "kioku open t --why w",
        ),
        (
            "memory_take_task",
            json!({"task": "forge-1"}),
            "kioku take forge-1",
        ),
        (
            "memory_note_task",
            json!({"task": "forge-1", "text": "x"}),
            "kioku note forge-1 x",
        ),
        (
            "memory_park_task",
            json!({"task": "forge-1", "note": "x"}),
            "kioku park forge-1 --note x",
        ),
        (
            "memory_close_task",
            json!({"task": "forge-1", "outcome": "done", "reason": "r"}),
            "kioku close forge-1 --done --reason r",
        ),
        (
            "memory_session",
            json!({"do": "agree", "key": "k", "text": "x"}),
            "kioku session agree k x",
        ),
        ("memory_close_session", json!({}), "kioku session close"),
    ]
}

/// A turn in which the person asks, the agent writes two files in `forge`, and then makes one call.
fn turn(world: &World, last: impl FnOnce(&mut Rec, &World)) -> Rec {
    let mut rec = world.two_in_forge();
    last(&mut rec, world);
    rec
}

// H1: a call to a tool of the table of names counts as the order it runs when the name of its server holds `kioku`: the close of
// the turn says the same after it as after the order through the terminal. A tool whose name is not one of them is not
// an order, even when the terminal has an order of that name; a tool of the same name on another server is not either.
// The generic tool `kioku` counts on any server; the generic tool of the table, `memory_command`, only on a server whose
// name holds `kioku`.
#[test]
fn a_call_to_a_named_tool_is_the_order_of_its_name() -> TestResult {
    let world = World::new()?;
    for server in [
        "kioku",
        "kioku-test",
        "plugin_x_kioku",
        "plugin_kioku_kioku",
    ] {
        for (tool, input, typed) in named_and_typed() {
            let name = format!("mcp__{server}__{tool}");
            let by_tool = turn(&world, |rec, w| {
                rec.tool(&name, &input, &w.forge, None);
            });
            let by_terminal = turn(&world, |rec, _| {
                rec.bash(typed);
            });
            assert_eq!(
                world.bounces(&by_tool)?,
                world.bounces(&by_terminal)?,
                "{name}"
            );
        }
    }
    let moved = turn(&world, |rec, _| {
        rec.bash("kioku edit forge-1 --title t --reason r");
    });
    assert!(!world.bounces(&moved)?);
    let not_named = turn(&world, |rec, w| {
        rec.tool(
            "mcp__kioku__edit",
            &json!({"task": "forge-1"}),
            &w.forge,
            None,
        );
    });
    assert!(world.bounces(&not_named)?);
    for name in [
        "mcp__drive__memory_save",
        "mcp__notes__memory_close_task",
        "mcp__drive__memory_open_task",
    ] {
        let other_server = turn(&world, |rec, w| {
            rec.tool(
                name,
                &json!({"kind": "lesson", "title": "t", "body": "b", "task": "forge-1"}),
                &w.forge,
                None,
            );
        });
        assert!(world.bounces(&other_server)?, "{name}");
    }
    let generic = turn(&world, |rec, w| {
        rec.tool(
            "mcp__drive__kioku",
            &json!({"args": ["save", "--kind", "lesson", "--", "t", "b"]}),
            &w.forge,
            None,
        );
    });
    assert!(!world.bounces(&generic)?);
    // The generic tool takes its words as a list, as one line with or without the word `kioku`, or in the one field
    // that a call gives in their place: the three are the same order. `input` is what a command reads, never its words.
    for edit in [
        json!({"words": ["edit", "forge-1", "--title", "t", "--reason", "r"]}),
        json!({"words": "kioku edit forge-1 --title 'a title' --reason r"}),
        json!({"command": "edit forge-1 --title t --reason r", "input": "x"}),
    ] {
        for (server, moves) in [("kioku", true), ("drive", false)] {
            let named_generic = turn(&world, |rec, w| {
                rec.tool(
                    &format!("mcp__{server}__memory_command"),
                    &edit,
                    &w.forge,
                    None,
                );
            });
            assert_eq!(world.bounces(&named_generic)?, !moves, "{server} {edit}");
        }
    }
    for not_an_order in [
        json!({"words": "kioku 'edit"}),
        json!({"command": "edit forge-1", "line": "edit forge-1"}),
        json!({"input": "edit forge-1 --title t --reason r"}),
    ] {
        let unread = turn(&world, |rec, w| {
            rec.tool("mcp__kioku__memory_command", &not_an_order, &w.forge, None);
        });
        assert!(world.bounces(&unread)?, "{not_an_order}");
    }
    Ok(())
}

/// `n` messages of the person, each with its answer, all at the time `at`.
fn talk(n: usize, at: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    for number in 0..n {
        for mut line in [owner(&format!("plain talk {number}")), say()] {
            if let Some(object) = line.as_object_mut() {
                object.insert("timestamp".to_owned(), json!(at));
            }
            lines.push(line);
        }
    }
    lines
}

/// What the moment `moment` says in `session` for a record made of `lines`.
fn said_in(win: &Window, moment: &str, session: &str, lines: &[Value]) -> Res<Option<String>> {
    let path = win.record(&record_of(lines))?;
    let mut call = win.call(moment, &path);
    call.session = Some(session.to_owned());
    Ok(win.answer(&call)?.context)
}

/// Runs a command of Kioku as `agent` in the folder of the house, in `session`, and gives what it printed.
fn write_as(win: &Window, agent: &str, session: &str, args: &[&str]) -> Res<String> {
    let out = win
        .sandbox
        .kioku(args)
        .agent(agent)
        .env("KIOKU_SESSION", session)
        .run()?;
    assert_eq!(out.code, 0, "{args:?}: {out:?}");
    Ok(out.stdout)
}

// H2: whether something was written is asked to the house. After the count of a session began, every kind of write of the
// caller silences the line, though the record shows no call at all: a jot, a memory, a supersede, a task opened, taken,
// noted, parked and closed, a wire and a note of the session. A write of another agent, and the question that the
// opening asks by itself, do not.
#[test]
fn every_write_of_the_caller_in_the_house_counts() -> Res<()> {
    let win = Window::new()?;
    let lines = talk(17, PAST);
    let task = write_as(
        &win,
        "pat",
        "s0",
        &["open", "Mend the gate", "--why", "it squeaks"],
    )?;
    let task = task.split_whitespace().nth(1).ok_or("no task")?.to_owned();
    let saved = write_as(
        &win,
        "pat",
        "s0",
        &["save", "--kind", "lesson", "--", "Oil", "Oil it."],
    )?;
    let memory = saved
        .split_whitespace()
        .nth(1)
        .ok_or("no memory")?
        .trim_start_matches('#')
        .to_owned();
    let writes: Vec<Vec<&str>> = vec![
        vec!["jot", "the hinge is loose"],
        vec![
            "save",
            "--kind",
            "lesson",
            "--",
            "Grease",
            "Grease the hinge.",
        ],
        vec![
            "supersede",
            &memory,
            "--reason",
            "more oil",
            "--",
            "Oil",
            "Oil it twice.",
        ],
        vec!["open", "Buy blue paint", "--why", "the shop closes soon"],
        vec!["take", &task],
        vec!["note", &task, "half done"],
        vec!["park", &task, "--note", "waiting for paint"],
        vec![
            "close", &task, "--done", "--reason", "mended", "--proof", &memory,
        ],
        vec!["wire", &memory, "--thing", "Garden Gate:site"],
        vec!["session", "agree", "short", "answer short"],
    ];
    for (at, args) in writes.iter().enumerate() {
        let session = format!("h2-{at}");
        let first = said_in(&win, PROMPT, &session, &lines)?.ok_or("no line before")?;
        assert!(first.starts_with(START), "{first}");
        write_as(&win, "bo", &session, args)?;
        assert_eq!(said_in(&win, PROMPT, &session, &lines)?, None, "{args:?}");
    }
    let session = "h2-other";
    said_in(&win, PROMPT, session, &lines)?.ok_or("no line")?;
    write_as(&win, "pat", session, &["jot", "not the caller"])?;
    let db = rusqlite::Connection::open(win.sandbox.house().join(".kioku").join("kioku.db"))?;
    db.execute(
        "INSERT INTO event (agent, action, task, detail) VALUES ('bo', 'asked', ?1, 'quiet for a while: is this task dead? close it or leave a note')",
        [&task],
    )?;
    let still = said_in(&win, PROMPT, session, &lines)?.ok_or("silenced")?;
    assert!(still.starts_with(START), "{still}");
    Ok(())
}

/// The number of the memory that `kioku save` printed.
fn saved_number(out: &str) -> Res<String> {
    let word = out.split_whitespace().nth(1).ok_or("no memory")?;
    Ok(word.trim_start_matches('#').to_owned())
}

// H2, the map: each change of the map that leaves no entry in the history silences the line alone, each one written by an
// order that touches only its table or its column: a cable, a cable retired, a thing merged (into a thing of the same name
// in another drawer, so that no alias is kept), an alias, a memory that talks about a thing that exists, and a thing moved.
// Of the newest times of the map, only the one of that change moves, a new thing and a retired mention never move alone,
// and the history of the caller does not grow.
#[test]
fn every_change_of_the_map_counts_alone() -> Res<()> {
    let mut win = Window::new()?;
    win.agent = Some("pat".to_owned());
    let far_drawer = "yard";
    let yard = win.sandbox.add_drawer(far_drawer, far_drawer)?;
    let lines = talk(17, PAST);
    let save = |dir: &std::path::Path, title: &str, body: &str| -> Res<String> {
        let out = win
            .sandbox
            .kioku(&["save", "--kind", "lesson", "--", title, body])
            .agent("pat")
            .env("KIOKU_SESSION", "m0")
            .dir(dir)
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
        saved_number(&out.stdout)
    };
    let house = win.sandbox.house();
    let first = save(&house, "Workshop", "Lathe uses Kiln every night.")?;
    let second = save(&house, "Heat", "The Kiln is hot.")?;
    let far = save(&yard, "Yard", "The Kiln of the yard.")?;
    write_as(
        &win,
        "pat",
        "m0",
        &[
            "wire",
            &first,
            "--thing",
            "Lathe:machine",
            "--thing",
            "Kiln:machine",
            "--thing",
            "Crane:machine",
        ],
    )?;
    let made = win
        .sandbox
        .kioku(&["wire", &far, "--here", "--thing", "Kiln:machine"])
        .agent("pat")
        .env("KIOKU_SESSION", "m0")
        .dir(&yard)
        .run()?;
    assert_eq!(made.code, 0, "{made:?}");
    let db = rusqlite::Connection::open(house.join(".kioku").join("kioku.db"))?;
    let home: String = db.query_row("SELECT id FROM drawer WHERE class = 'home'", [], |row| {
        row.get(0)
    })?;
    let newest = || -> Res<Vec<String>> {
        let mut found = Vec::new();
        for query in [
            "SELECT max(at) FROM cable WHERE agent = 'pat'",
            "SELECT max(retired_at) FROM cable WHERE retired_by = 'pat'",
            "SELECT max(merged_at) FROM thing WHERE merged_by = 'pat'",
            "SELECT max(at) FROM thing_alias WHERE agent = 'pat'",
            "SELECT max(at) FROM mention WHERE agent = 'pat'",
            "SELECT max(at) FROM thing_move WHERE agent = 'pat'",
            "SELECT max(at) FROM thing WHERE agent = 'pat'",
            "SELECT max(retired_at) FROM mention WHERE retired_by = 'pat'",
            "SELECT count(*) FROM event WHERE agent = 'pat'",
        ] {
            let value: Option<String> = db.query_row(query, [], |row| {
                row.get::<_, Option<rusqlite::types::Value>>(0)
                    .map(|value| value.map(|value| format!("{value:?}")))
            })?;
            found.push(value.unwrap_or_default());
        }
        Ok(found)
    };
    let (kiln_home, kiln_far) = (format!("Kiln@{home}"), format!("Kiln@{far_drawer}"));
    let changes: Vec<Vec<&str>> = vec![
        vec![
            "wire",
            &first,
            "--cable",
            "Lathe | uses | Kiln | done | Lathe uses Kiln every night.",
        ],
        vec!["wire", &first, "--retire", "Lathe | uses | Kiln"],
        vec!["admin", "thing", "merge", &kiln_far, "--into", &kiln_home],
        vec!["wire", &first, "--alias", "Big Oven = Kiln"],
        vec!["wire", &second, "--thing", "Kiln"],
        vec![
            "admin", "thing", "move", "Crane", "--from", &home, "--to", "yard",
        ],
    ];
    for (at, args) in changes.iter().enumerate() {
        let session = format!("map-{at}");
        let before = said_in(&win, PROMPT, &session, &lines)?.ok_or("no line before")?;
        assert!(before.starts_with(START), "{before}");
        let was = newest()?;
        write_as(&win, "pat", &session, args)?;
        let now = newest()?;
        let moved: Vec<usize> = (0..now.len())
            .filter(|&i| was.get(i) != now.get(i))
            .collect();
        assert_eq!(moved, [at], "{args:?}: {was:?} -> {now:?}");
        assert_eq!(said_in(&win, PROMPT, &session, &lines)?, None, "{args:?}");
    }
    Ok(())
}

// H3: the line states the fact: with nothing written, how many messages and since when the count of the session runs;
// after a write, only the messages newer than it are counted, and the line names the write with its time.
#[test]
fn the_line_says_how_many_messages_and_the_last_write() -> Res<()> {
    let win = Window::new()?;
    let session = "h3";
    let mark = win.sandbox.house().join(".kioku").join("session");
    std::fs::create_dir_all(&mark)?;
    std::fs::write(
        mark.join(format!("{session}.watch")),
        "2000-01-01T00:00:00.000Z\n",
    )?;
    let none = said_in(&win, PROMPT, session, &talk(16, PAST))?.ok_or("no line")?;
    assert!(
        none.starts_with(&format!(
            "{START} 16 messages of the person and no write of yours in Kioku since this session began (2000-01-01 00:00 UTC). What"
        )),
        "{none}"
    );
    let jotted = write_as(&win, "bo", session, &["jot", "the hinge is loose"])?;
    let number = jotted
        .split_whitespace()
        .find(|word| word.starts_with('#'))
        .ok_or("no jot")?;
    let mut lines = talk(3, PAST);
    lines.extend(talk(15, FUTURE));
    let after = said_in(&win, PROMPT, session, &lines)?.ok_or("no line after")?;
    let head = format!(
        "{START} 15 messages of the person since your last write in Kioku (jotted (jot {number}), "
    );
    assert!(after.starts_with(&head), "{after}");
    let time = after.get(head.len()..head.len() + 23).ok_or("short")?;
    assert!(
        time.ends_with(" UTC). ") && time.as_bytes().get(10) == Some(&b' '),
        "{after}"
    );
    assert_eq!(said_in(&win, PROMPT, session, &talk(14, FUTURE))?, None);
    Ok(())
}

// H4: the line comes only with the message of the person, never after a batch of tools; and after a line of its own the
// watch rests until fifteen more messages, even when one sounds like a correction.
#[test]
fn the_line_comes_only_when_the_person_writes_and_rests_fifteen() -> Res<()> {
    let win = Window::new()?;
    phrases(&win, "not like that\n")?;
    assert!(said_in(&win, PROMPT, "h4-a", &talk(17, PAST))?.is_some());
    assert_eq!(said_in(&win, BATCH, "h4-b", &talk(17, PAST))?, None);
    let after = |n: usize| {
        let mut lines = vec![owner("old"), say(), own_line("UserPromptSubmit")];
        lines.extend(talk(n, PAST));
        lines.push(owner("not like that"));
        lines.push(say());
        lines
    };
    assert_eq!(said_in(&win, PROMPT, "h4-c", &after(13))?, None);
    let line = said_in(&win, PROMPT, "h4-d", &after(14))?.ok_or("no line")?;
    assert!(line.starts_with(&format!("{START} 15 messages ")), "{line}");
    Ok(())
}

// H6: the watch of Antigravity counts the same writes: with nothing written it speaks after two messages that count; a
// jot of the caller in the house, which its record does not show, leaves only the messages of the turns after it.
#[test]
fn the_watch_of_antigravity_counts_the_same_writes() -> TestResult {
    let (sandbox, app) = tasks::ready()?;
    let steps = agy_watch::pairs(3, "before");
    let first = agy_watch::watch(&sandbox, &app, Some("bo"), &steps)?;
    let text = agy_watch::said(&first)?.ok_or("no line before")?;
    assert!(
        text.contains(
            "3 messages of the person and no write of yours in Kioku since this chat began"
        ),
        "{text}"
    );
    let jotted = sandbox
        .kioku(&["jot", "the hinge is loose"])
        .agent("bo")
        .dir(&app)
        .run()?;
    assert_eq!(jotted.code, 0, "{jotted:?}");
    let mut steps = steps;
    steps.push(owner_step("after one"));
    assert_eq!(
        agy_watch::said(&agy_watch::watch(&sandbox, &app, Some("bo"), &steps)?)?,
        None
    );
    steps.push(agy_watch::say());
    steps.push(owner_step("after two"));
    let again = agy_watch::said(&agy_watch::watch(&sandbox, &app, Some("bo"), &steps)?)?;
    let text = again.ok_or("no line after")?;
    assert!(
        text.contains("2 messages of the person since your last write in Kioku (jotted (jot #"),
        "{text}"
    );
    Ok(())
}

/// A message of the owner in a chat of Antigravity that counts.
fn owner_step(tag: &str) -> Value {
    agy_watch::owner(&agy_watch::long(tag))
}
