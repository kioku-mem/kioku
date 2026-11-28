//! A house made by the previous program is upgraded when the new program opens it, and loses nothing.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

fn old_house(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0001_base.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0002_search.sql"))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '2');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0);
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before replacing existed.', 'ana');",
    )?;
    Ok(())
}

// the tables for replacing and linking appear, the old events stay as they were, and new events go on after them.
#[test]
fn a_house_from_the_previous_program_is_upgraded_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    old_house(&sandbox)?;
    let before: (i64, String) =
        sandbox
            .raw()?
            .query_row("SELECT id, at FROM event WHERE memory = 1", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
    let shown = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert!(shown.stdout.contains("Old note"), "{shown:?}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 10\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    for table in ["supersession", "link", "jot"] {
        let found: i64 = raw.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )?;
        assert_eq!(found, 1, "{table}");
    }
    let after: (i64, String) =
        raw.query_row("SELECT id, at FROM event WHERE memory = 1", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    assert_eq!(before, after);
    sandbox.save("ana", "lesson", "New note", "Written after the upgrade.")?;
    let newest: i64 = raw.query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(newest > before.0, "{newest}");
    raw.execute_batch(
        "INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'upgraded and replaced')",
    )?;
    let state: String = raw.query_row("SELECT state FROM memory WHERE id = 1", [], |row| {
        row.get(0)
    })?;
    assert_eq!(state, "superseded");
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}

/// A house made by the previous piece: schema 3, with a replacement, a link and the events they left.
fn house_with_replacements(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0001_base.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0002_search.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0003_supersede.sql"))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '3');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before jots existed.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana'), ('home', 'lesson', 'Third note', 'Linked.', 'ana'), ('home', 'lesson', 'Fourth note', 'Linked too.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO link (a, b, agent) VALUES (3, 4, 'ana');",
    )?;
    Ok(())
}

// the jots appear, every event of the old house stays as it was, and the triggers that write events still work.
#[test]
fn a_house_of_the_previous_piece_gets_jots_and_keeps_its_history() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_replacements(&sandbox)?;
    let events = "SELECT group_concat(id || action || coalesce(memory, '-') || coalesce(detail, ''), ';') FROM event";
    let before: String = sandbox.raw()?.query_row(events, [], |row| row.get(0))?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 10\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after the upgrade')",
    )?;
    let kept: String = raw.query_row(
        "SELECT group_concat(x, ';') FROM (SELECT id || action || coalesce(memory, '-') || coalesce(detail, '') AS x FROM event WHERE id <= 6 ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(kept, before);
    raw.execute_batch(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Fifth', 'Fifth body', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (3, 5, 'ana', 'again');",
    )?;
    let actions: String = raw.query_row(
        "SELECT group_concat(action, ',') FROM (SELECT action FROM event WHERE id > 6 ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(actions, "jotted,saved,superseded");
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}

// a house that changed its splitter before the upgrade gets a jot index with the same splitter.
#[test]
fn the_jot_index_of_an_upgraded_house_uses_the_splitter_of_the_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_replacements(&sandbox)?;
    sandbox.raw()?.execute_batch(
        "DROP TABLE memory_fts;
         CREATE VIRTUAL TABLE memory_fts USING fts5(title, body, content = 'memory', content_rowid = 'id', tokenize = 'trigram remove_diacritics 1');
         INSERT INTO memory_fts (memory_fts) VALUES ('rebuild');
         UPDATE meta SET value = 'trigram' WHERE key = 'search_tokenizer';",
    )?;
    let shown = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    let body = harness::fixture("cjk_body.txt")?;
    let query = harness::fixture("cjk_query.txt")?;
    let raw = sandbox.raw()?;
    raw.execute(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', ?1)",
        [&body],
    )?;
    let found: i64 = raw.query_row(
        "SELECT count(*) FROM jot_fts WHERE jot_fts MATCH ?1",
        [&query],
        |row| row.get(0),
    )?;
    assert_eq!(found, 1);
    Ok(())
}
