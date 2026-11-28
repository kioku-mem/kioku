//! A house made by the previous piece, with jots and their events, is upgraded to hold tasks and loses nothing.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

fn house_with_jots(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0001_base.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0002_search.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0003_supersede.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0004_jots.sql"))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '4');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before tasks existed.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before tasks');",
    )?;
    Ok(())
}

// the tables of tasks appear, every event of the old house stays as it was, and the triggers that write events
// before and after the rebuild of the event table still work.
#[test]
fn a_house_of_the_previous_piece_gets_tasks_and_keeps_its_history() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_jots(&sandbox)?;
    let events = "SELECT group_concat(id || action || coalesce(memory, '-') || coalesce(detail, ''), ';') FROM (SELECT * FROM event ORDER BY id)";
    let before: String = sandbox.raw()?.query_row(events, [], |row| row.get(0))?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 12\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    for table in ["task", "task_step", "task_note"] {
        let found: i64 = raw.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1 AND sql LIKE '%STRICT%'",
            [table],
            |row| row.get(0),
        )?;
        assert_eq!(found, 1, "{table}");
    }
    let kept: String = raw.query_row(events, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let opened = sandbox
        .kioku(&["open", "--why", "To see it work", "A task in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after tasks');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Third', 'Third body', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (2, 3, 'ana', 'again');
         UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1;",
    )?;
    let actions: String = raw.query_row(
        "SELECT group_concat(action, ',') FROM (SELECT action FROM event WHERE id > (SELECT count(*) FROM event) - 5 ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(actions, "opened,jotted,saved,superseded,reviewed");
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    Ok(())
}
