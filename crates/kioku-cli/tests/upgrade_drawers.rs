//! A house made by the previous piece, with drawers, aliases, tasks and all their events, is upgraded so that
//! drawers can have more folders and a description; every event it had stays exactly as it was.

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
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '7');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL), ('app', 'The app', 'repo', 'projects/app');
         INSERT INTO drawer_alias (alias, drawer) VALUES ('ap', 'app');
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('app-aaaa', 'app', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('app-aaaa', 'ana', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('app-aaaa', 'ana', 'A loose word');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('app', 'lesson', 'Old note', 'Written before folders.', 'ana'), ('app', 'lesson', 'Newer note', 'Replaces the old one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO jot (drawer, author, text) VALUES ('app', 'wil', 'A jot before folders');",
    )?;
    Ok(())
}

// the drawers keep their names, paths and aliases and every event stays as it was; the new rules are there.
#[test]
fn a_house_of_the_previous_piece_gets_folders_and_descriptions_and_keeps_its_events() -> TestResult
{
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 5, "the old house has its history: {before}");
    let listed = sandbox.kioku(&["admin", "drawer", "list"]).run()?;
    assert_eq!(listed.code, 0, "{listed:?}");
    assert!(
        listed
            .stdout
            .contains("app | projects/app | The app | aliases ap\n"),
        "{listed:?}"
    );
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 15\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    // the old drawers carry no description and no extra folder, and take both
    let plain: i64 = raw.query_row(
        "SELECT count(*) FROM drawer WHERE description IS NOT NULL OR description_by IS NOT NULL OR description_at IS NOT NULL",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(plain, 0);
    raw.execute_batch(
        "INSERT INTO drawer_folder (drawer, path) VALUES ('app', 'misc/x');
         UPDATE drawer SET description = 'Plans', description_by = 'ana' WHERE id = 'app';",
    )?;
    // the old triggers that write events still do, and the new ones come after the old history
    let opened = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "ap",
            "--why",
            "Water",
            "Paint the fence",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    assert_eq!(after, format!("{}opened", last + 1));
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
