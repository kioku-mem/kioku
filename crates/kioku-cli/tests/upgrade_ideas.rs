//! A house made by the previous piece, with tasks, notes and events, is upgraded to hold ideas and loses nothing:
//! its tasks are tasks of work, its events are the same, and the new rules work in it.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

fn house_with_tasks(sandbox: &Sandbox) -> TestResult {
    std::fs::create_dir_all(sandbox.house().join(".kioku"))?;
    let old = sandbox.raw()?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0001_base.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0002_search.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0003_supersede.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0004_jots.sql"))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0005_tasks.sql"))?;
    old.execute_batch(include_str!(
        "../../kioku-core/src/sql/0006_task_memories.sql"
    ))?;
    old.execute_batch(include_str!("../../kioku-core/src/sql/0007_task_edits.sql"))?;
    old.execute_batch(include_str!(
        "../../kioku-core/src/sql/0008_drawer_folders.sql"
    ))?;
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '8');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Sigma fence', 'The quartz stain shows', 'ana'), ('home-bbbb', 'home', 'Mend the roof', 'Rain gets in', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-bbbb', 'ana', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-bbbb', 'ana', 'The ladder is borrowed');
         INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'lesson', 'Old note', 'Written before ideas.', 'ana', 'home-bbbb');",
    )?;
    Ok(())
}

// the tasks of the old house are tasks of work, every event stays as it was, and the ideas work in the house once
// it is upgraded: the first one makes its parent, and the rule of one task in progress leaves it alone.
#[test]
fn a_house_of_the_previous_piece_gets_ideas_and_keeps_its_history() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_tasks(&sandbox)?;
    let events = "SELECT group_concat(id || action || coalesce(task, '-') || coalesce(memory, '-') || coalesce(detail, ''), ';') FROM (SELECT * FROM event ORDER BY id)";
    let before: String = sandbox.raw()?.query_row(events, [], |row| row.get(0))?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 16\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let marks: String = raw.query_row(
        "SELECT group_concat(id || ':' || idea) FROM (SELECT id, idea FROM task ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(marks, "home-aaaa:0,home-bbbb:0");
    let kept: String = raw.query_row(events, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let listed = sandbox.kioku(&["list"]).agent("ana").run()?;
    assert!(
        listed.stdout.contains("home-aaaa") && listed.stdout.contains("home-bbbb"),
        "{listed:?}"
    );
    let idea = sandbox
        .kioku(&["open", "--idea", "A thought in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(idea.code, 0, "{idea:?}");
    assert!(
        idea.stdout.ends_with(" | drawer home | parked | idea\n"),
        "{idea:?}"
    );
    let state: String = raw.query_row(
        "SELECT state || ' ' || holder FROM task WHERE id = 'home-bbbb'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(state, "active ana");
    let work = sandbox.kioku(&["list"]).agent("ana").run()?;
    assert!(
        !work.stdout.contains("Ideas of") && !work.stdout.contains("old house"),
        "{work:?}"
    );
    let found = sandbox.kioku(&["search", "quartz"]).agent("ana").run()?;
    assert!(found.stdout.contains("home-aaaa"), "{found:?}");
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    let broken: i64 =
        raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    assert_eq!(broken, 0);
    Ok(())
}
