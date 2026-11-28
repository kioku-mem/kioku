//! A house made by the previous piece, with tasks, steps, notes, memories and jots and all their events, is upgraded
//! so that tasks can be edited and handed over; every event it had stays exactly as it was.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

const EVENTS: &str = "SELECT group_concat(id || '|' || at || '|' || agent || '|' || action || '|' || coalesce(memory, '-') || '|' || coalesce(detail, '-') || '|' || coalesce(task, '-') || '|' || coalesce(step, '-') || '|' || coalesce(note, '-'), ';') FROM (SELECT * FROM event ORDER BY id)";

fn house_with_history(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    for sql in [
        include_str!("../../kioku-core/src/sql/0001_base.sql"),
        include_str!("../../kioku-core/src/sql/0002_search.sql"),
        include_str!("../../kioku-core/src/sql/0003_supersede.sql"),
        include_str!("../../kioku-core/src/sql/0004_jots.sql"),
        include_str!("../../kioku-core/src/sql/0005_tasks.sql"),
        include_str!("../../kioku-core/src/sql/0006_task_memories.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '6');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana'), ('home-cccc', 'home', 'Mend the roof', 'Rain', 'ana');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('home-dddd', 'home', 'home-cccc', 'Buy tiles', 'Tiles', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-bbbb', 'ana', 'close', 'abandoned', 'Healthy');
         INSERT INTO task_step (task, agent, action, reason) VALUES ('home-bbbb', 'ana', 'reopen', 'Sick after all');
         INSERT INTO task_step (task, agent, action, result, reason, children_to) VALUES ('home-cccc', 'ana', 'close', 'abandoned', 'Moved on', 'home-bbbb');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before edits.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana'), ('home', 'lesson', 'Side note', 'Goes with the newer one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO link (a, b, agent) VALUES (2, 3, 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before edits');
         UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1;",
    )?;
    Ok(())
}

// the tasks keep their text and every event stays as it was; the rules of the house after the upgrade work, the
// events of the old triggers still come, and the ones after the last old event follow its number.
#[test]
fn a_house_of_the_previous_piece_gets_edits_and_handovers_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 10, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 10\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let titles: String = raw.query_row(
        "SELECT group_concat(id || ':' || title || ':' || coalesce(name, '-') || ':' || coalesce(description, '-'), ';') FROM (SELECT * FROM task ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(
        titles,
        "home-aaaa:Dig the well:-:-;home-bbbb:Fell the oak:-:-;home-cccc:Mend the roof:-:-;home-dddd:Buy tiles:-:-"
    );
    // the old triggers that write events still do, and the new ones come after the old history
    let opened = sandbox
        .kioku(&["open", "--why", "To see it work", "A task in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after edits');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Fourth', 'Fourth body', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (3, 4, 'ana', 'again');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-aaaa', 'ana', 'Clearer', 'Dig the old well', 'Water');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-aaaa', 'ana', 'bo', 'Bo knows wells');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'bo', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'Digging');",
    )?;
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    let expected = [
        "opened",
        "jotted",
        "saved",
        "superseded",
        "edited",
        "handed",
        "taken",
        "noted",
    ];
    let wanted: Vec<String> = expected
        .iter()
        .enumerate()
        .map(|(n, action)| format!("{}{action}", last + 1 + i64::try_from(n).unwrap_or(0)))
        .collect();
    assert_eq!(after, wanted.join(","));
    let state: String = raw.query_row(
        "SELECT title || '|' || state || '|' || holder FROM task WHERE id = 'home-aaaa'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(state, "Dig the old well|active|bo");
    // the program edits and hands over in the upgraded house
    let edited = sandbox
        .kioku(&[
            "edit",
            "home-dddd",
            "--name",
            "Tiles",
            "--reason",
            "A short name",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(edited.code, 0, "{edited:?}");
    let handed = sandbox
        .kioku(&[
            "edit",
            "home-dddd",
            "--for",
            "ana",
            "--reason",
            "Ana buys tiles",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(handed.code, 0, "{handed:?}");
    let last_row: String = raw.query_row(
        "SELECT name || '|' || state || '|' || holder FROM task WHERE id = 'home-dddd'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(last_row, "Tiles|parked|ana");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
