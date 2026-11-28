//! A house made by the pieces before this one, at schema 16, with tasks, edits, moves, orders, owner tasks and all their
//! events, is upgraded so that areas can be made; every event, task, step and memory it had stays exactly as it was,
//! and the old tasks are not areas.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

const TASKS: &str = "SELECT group_concat(id || '|' || drawer || '|' || coalesce(parent, '-') || '|' || title || '|' || why || '|' || state || '|' || coalesce(holder, '-') || '|' || coalesce(name, '-') || '|' || idea || '|' || for_owner, ';') FROM (SELECT * FROM task ORDER BY id)";

const STEPS: &str = "SELECT group_concat(id || '|' || task || '|' || agent || '|' || action || '|' || coalesce(note, '-') || '|' || coalesce(result, '-') || '|' || coalesce(reason, '-') || '|' || coalesce(children_to, '-'), ';') FROM (SELECT * FROM task_step ORDER BY id)";

const MEMORIES: &str = "SELECT group_concat(id || '|' || drawer || '|' || kind || '|' || title || '|' || body || '|' || owner || '|' || state, ';') FROM (SELECT * FROM memory ORDER BY id)";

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
        include_str!("../../kioku-core/src/sql/0014_language.sql"),
        include_str!("../../kioku-core/src/sql/0015_ways_and_dates.sql"),
        include_str!("../../kioku-core/src/sql/0016_owner_tasks.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '16');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by, name) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana', 'Well'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana', 'Oak'), ('home-cccc', 'home', 'Mend the roof', 'Rain', 'ana', 'Roof');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('home-dddd', 'home', 'home-cccc', 'Buy tiles', 'Tiles', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_edit (task, agent, reason, title, why, description, name) VALUES ('home-aaaa', 'ana', 'Clearer', 'Dig the old well', 'Water', NULL, 'Well');
         INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('home-dddd', 'ana', 'home-bbbb', 'Tiles are for the oak');
         INSERT INTO task_after (task, earlier, agent) VALUES ('home-cccc', 'home-bbbb', 'ana');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before areas.', 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before areas');",
    )?;
    Ok(())
}

// the tasks keep their text and every event; none of them is an area; the old rules still write their events after
// the old history, and in the upgraded house a task becomes an area with its events.
#[test]
fn a_house_of_the_previous_piece_gets_areas_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let old_house = sandbox.raw()?;
    let rows_before: Vec<String> = [TASKS, STEPS, MEMORIES]
        .iter()
        .map(|sql| old_house.query_row(sql, [], |row| row.get(0)))
        .collect::<Result<_, _>>()?;
    drop(old_house);
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 8, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 18\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let rows_kept: Vec<String> = [TASKS, STEPS, MEMORIES]
        .iter()
        .map(|sql| raw.query_row(sql, [], |row| row.get(0)))
        .collect::<Result<_, _>>()?;
    assert_eq!(rows_kept, rows_before);
    let marks: String = raw.query_row(
        "SELECT group_concat(id || ':' || area, ';') FROM (SELECT * FROM task ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(marks, "home-aaaa:0;home-bbbb:0;home-cccc:0;home-dddd:0");
    let run = |args: &[&str]| -> Result<harness::Out, Box<dyn std::error::Error>> {
        sandbox.kioku(args).agent("ana").run()
    };
    let opened = run(&[
        "open",
        "--area",
        "Every invoice gets paid",
        "--name",
        "Billing",
        "--why",
        "x",
    ])?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let made = run(&[
        "edit",
        "home-dddd",
        "--area",
        "--name",
        "Tiles",
        "--reason",
        "A department",
    ])?;
    assert_eq!(made.code, 0, "{made:?}");
    let after: String = raw.query_row(
        "SELECT group_concat(id || action || ':' || coalesce(detail, '-'), ',') FROM (SELECT id, action, detail FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    let first = last + 1;
    let wanted = format!(
        "{first}opened:area,{}edited:name: none -> \"Tiles\" | area: no -> yes | parent: home-bbbb -> none | reason: A department,{}child_out:home-dddd to none | reason: A department",
        first + 1,
        first + 2
    );
    assert_eq!(after, wanted);
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
