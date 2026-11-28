//! A house made by the pieces before this one (schema version 13), with tasks, memories, jots and their events, is upgraded
//! when it is opened: it gets the language setting as `none`, and every event it had stays exactly as it was.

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
        include_str!("../../kioku-core/src/sql/0007_task_edits.sql"),
        include_str!("../../kioku-core/src/sql/0008_drawer_folders.sql"),
        include_str!("../../kioku-core/src/sql/0009_ideas.sql"),
        include_str!("../../kioku-core/src/sql/0010_pins_and_questions.sql"),
        include_str!("../../kioku-core/src/sql/0011_task_rod.sql"),
        include_str!("../../kioku-core/src/sql/0012_task_move_order.sql"),
        include_str!("../../kioku-core/src/sql/0013_task_sessions.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '13');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-bbbb', 'ana', 'Clearer', 'Fell the old oak', 'Shade');
         INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'lesson', 'Old note', 'Written before the language.', 'ana', 'home-aaaa'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana', NULL);
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before the language');",
    )?;
    Ok(())
}

// the house is upgraded when the program opens it; the setting is none, the events are the same, and the new rules of
// the setting hold in the upgraded house.
#[test]
fn a_house_of_the_pieces_before_gets_the_language_as_none_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 5, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 15\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let language: String =
        raw.query_row("SELECT value FROM meta WHERE key = 'language'", [], |row| {
            row.get(0)
        })?;
    assert_eq!(language, "none");
    let shown = sandbox.kioku(&["admin", "language"]).run()?;
    assert_eq!(shown.stdout, "language none\n", "{shown:?}");
    let set = sandbox.kioku(&["admin", "language", "english"]).run()?;
    assert_eq!(set.stdout, "language english | was none\n", "{set:?}");
    let refused = raw.execute_batch("UPDATE meta SET value = 'Bad!' WHERE key = 'language'");
    assert!(refused.is_err());
    let removed = raw.execute_batch("DELETE FROM meta WHERE key = 'language'");
    assert!(removed.is_err());
    // the old triggers that write events still do
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after the language');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Third', 'Third body', 'ana');",
    )?;
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    assert_eq!(
        after,
        format!("{}jotted,{}saved", last + 1, last + 2),
        "the events after the old history follow its number"
    );
    // the program opens a task and saves a memory in the upgraded house
    let opened = sandbox
        .kioku(&["open", "--why", "To see it work", "A task in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
