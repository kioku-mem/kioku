//! A house at schema 9, with tasks, memories, jots and all their events, is upgraded so that memories
//! can be pinned and quiet tasks asked about; every event it had stays exactly as it was, and the rules that write
//! events still run in the order they ran before.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

const EVENTS: &str = "SELECT group_concat(id || '|' || at || '|' || agent || '|' || action || '|' || coalesce(memory, '-') || '|' || coalesce(detail, '-') || '|' || coalesce(task, '-') || '|' || coalesce(step, '-') || '|' || coalesce(note, '-'), ';') FROM (SELECT * FROM event ORDER BY id)";

// task_opened_event, task_edit_applies and memory_saved_event are left out: they belong to tables that a later
// migration rebuilds or makes again, and they come back in their own place among the triggers of that table (the tests
// of the rebuild compare them one by one). relocation_event is left out: it is new, from the migration of the
// relocations.
const WRITERS: &str = "SELECT group_concat(name, ',') FROM (SELECT name FROM sqlite_schema WHERE type = 'trigger' AND sql LIKE '%INTO event%' AND name NOT IN ('pin_event', 'task_stuck_applies', 'task_move_applies', 'task_after_applies', 'task_after_drop_applies', 'task_edit_applies', 'task_opened_event', 'relocation_event', 'memory_saved_event') ORDER BY rowid)";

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
        include_str!("../../kioku-core/src/sql/0007_task_edits.sql"),
        include_str!("../../kioku-core/src/sql/0008_drawer_folders.sql"),
        include_str!("../../kioku-core/src/sql/0009_ideas.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '9');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-aaaa', 'ana', 'Clearer', 'Dig the old well', 'Water');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-aaaa', 'ana', 'bo', 'Bo knows wells');
         INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-bbbb', 'ana', 'close', 'abandoned', 'Healthy');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before pins.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana'), ('home', 'lesson', 'Side note', 'Goes with the newer one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO link (a, b, agent) VALUES (2, 3, 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before pins');
         UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1;",
    )?;
    Ok(())
}

// every event stays as it was, the rules that write events keep their order, the old rules still write theirs and
// the new ones follow the number of the last old event.
#[test]
fn a_house_at_schema_9_gets_pins_and_questions_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let writers_before: String = sandbox.raw()?.query_row(WRITERS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 10, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 22\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let writers_after: String = raw.query_row(WRITERS, [], |row| row.get(0))?;
    assert_eq!(writers_after, writers_before);
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after pins');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Fourth', 'Fourth body', 'ana');
         INSERT INTO pin (memory, paper, agent) VALUES (4, 'docs/fourth.md', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (3, 4, 'ana', 'again');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-aaaa', 'bo', 'Clearer', 'Dig the new well', 'Water');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'bo', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'Digging');
         INSERT INTO event (agent, action, task, detail) VALUES ('bo', 'asked', 'home-aaaa', 'quiet for a while: is this task dead? close it or leave a note');",
    )?;
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    let expected = [
        "jotted",
        "saved",
        "pinned",
        "superseded",
        "edited",
        "taken",
        "noted",
        "asked",
    ];
    let wanted: Vec<String> = expected
        .iter()
        .enumerate()
        .map(|(n, action)| format!("{}{action}", last + 1 + i64::try_from(n).unwrap_or(0)))
        .collect();
    assert_eq!(after, wanted.join(","));
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
