//! A house made by the piece before this one, at schema 17, with an area, its tasks, its memories and all their events,
//! is upgraded so that areas can be marked as common; every event, task, memory and rule it had stays exactly as it
//! was, and no area is common to anything.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

const TASKS: &str = "SELECT group_concat(id || '|' || drawer || '|' || coalesce(parent, '-') || '|' || title || '|' || why || '|' || state || '|' || coalesce(holder, '-') || '|' || coalesce(name, '-') || '|' || area, ';') FROM (SELECT * FROM task ORDER BY id)";

const MEMORIES: &str = "SELECT group_concat(id || '|' || drawer || '|' || kind || '|' || title || '|' || body || '|' || owner || '|' || state || '|' || coalesce(task, '-'), ';') FROM (SELECT * FROM memory ORDER BY id)";

const EVENTS: &str = "SELECT group_concat(id || '|' || at || '|' || agent || '|' || action || '|' || coalesce(memory, '-') || '|' || coalesce(detail, '-') || '|' || coalesce(task, '-') || '|' || coalesce(step, '-') || '|' || coalesce(note, '-'), ';') FROM (SELECT * FROM event ORDER BY id)";

const RULES: &str = "SELECT group_concat(name || '=' || sql, char(10)) FROM (SELECT name, sql FROM sqlite_master WHERE type = 'trigger' AND name NOT LIKE 'common_area%' ORDER BY name)";

fn house_with_areas(sandbox: &Sandbox) -> TestResult {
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
        include_str!("../../kioku-core/src/sql/0017_areas.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '17');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL), ('motos', 'Motos', 'repo', 'clients/motos');
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by, area, name) VALUES ('home-aaaa', 'home', 'Everything the next client needs', 'Clients', 'ana', 1, 'Clients');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('home-bbbb', 'home', 'home-aaaa', 'How a client is handled', 'Clients', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-bbbb', 'ana', 'take');
         INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'lesson', 'No early referrals', 'Nobody gets a referral before the first job.', 'ana', 'home-bbbb');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before the common areas');",
    )?;
    Ok(())
}

// the history, the tasks, the memories and every rule of the old house stay as they were, the new table is empty, and
// the first mark is written like in a house that was born with it.
#[test]
fn a_house_of_the_previous_piece_gets_common_areas_and_keeps_everything() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_areas(&sandbox)?;
    let old = sandbox.raw()?;
    let one =
        |sql: &str| -> Result<String, rusqlite::Error> { old.query_row(sql, [], |row| row.get(0)) };
    let (events, tasks, memories, rules) = (one(EVENTS)?, one(TASKS)?, one(MEMORIES)?, one(RULES)?);
    drop(old);
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 18\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let now =
        |sql: &str| -> Result<String, rusqlite::Error> { raw.query_row(sql, [], |row| row.get(0)) };
    assert_eq!(now(EVENTS)?, events);
    assert_eq!(now(TASKS)?, tasks);
    assert_eq!(now(MEMORIES)?, memories);
    assert_eq!(now(RULES)?, rules, "a rule that existed was changed");
    assert_eq!(now("SELECT CAST(count(*) AS TEXT) FROM common_area")?, "0");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    raw.execute_batch(
        "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'pat')",
    )?;
    assert_eq!(now("SELECT CAST(count(*) AS TEXT) FROM common_area")?, "1");
    assert_eq!(
        now("SELECT CAST(count(*) AS TEXT) FROM pragma_foreign_key_check")?,
        "0"
    );
    assert_eq!(now("PRAGMA integrity_check")?, "ok");
    assert_eq!(now(EVENTS)?, events, "a mark wrote an event");
    Ok(())
}
