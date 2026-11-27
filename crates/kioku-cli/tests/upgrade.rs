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
    assert!(doctor.stdout.contains("schema_version 3\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    for table in ["supersession", "link"] {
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
