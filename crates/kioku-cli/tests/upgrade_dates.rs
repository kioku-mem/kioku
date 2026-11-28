//! A house made by the pieces before this one, at schema 14, with events and memories that carry old dates, is
//! upgraded when it is opened: every event and every memory is exactly as it was, with its old date, and from then on
//! what is written by hand with a date that is not the one of the database is refused.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};

const EVENTS: &str = "SELECT group_concat(id || '|' || at || '|' || agent || '|' || action || '|' || coalesce(memory, '-') || '|' || coalesce(detail, '-') || '|' || coalesce(task, '-') || '|' || coalesce(step, '-') || '|' || coalesce(note, '-'), ';') FROM (SELECT * FROM event ORDER BY id)";
const MEMORIES: &str = "SELECT group_concat(id || '|' || created_at || '|' || title || '|' || state || '|' || coalesce(task, '-'), ';') FROM (SELECT * FROM memory ORDER BY id)";

fn house_with_old_dates(sandbox: &Sandbox) -> TestResult {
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
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '14');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana');
         INSERT INTO memory (drawer, kind, title, body, owner, task, created_at) VALUES
            ('home', 'lesson', 'Old note', 'Written long ago.', 'ana', NULL, '2001-02-03T04:05:06.789Z'),
            ('home', 'lesson', 'Old task note', 'Written long ago in a task.', 'ana', 'home-aaaa', '2002-03-04T05:06:07.890Z');",
    )?;
    // the events of the history get old dates: the rule that keeps events as they are is taken out for a moment
    old.execute_batch(
        "DROP TRIGGER event_keep;
         UPDATE event SET at = '2001-02-03T04:05:06.789Z' WHERE action = 'saved' AND memory = 1;
         UPDATE event SET at = '2002-03-04T05:06:07.890Z' WHERE action = 'saved' AND memory = 2;
         UPDATE event SET at = '2003-04-05T06:07:08.901Z' WHERE action = 'opened';
         CREATE TRIGGER event_keep BEFORE UPDATE ON event
         BEGIN
             SELECT RAISE(ABORT, 'an event cannot be changed');
         END;",
    )?;
    Ok(())
}

// the upgrade keeps every event and every memory as it was, old dates included, and the program goes on writing with
// the date of the database; the new rules of the dates refuse what is written by hand with another one.
#[test]
fn a_house_of_the_previous_piece_keeps_its_old_dates_and_refuses_new_ones() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_old_dates(&sandbox)?;
    let events: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let memories: String = sandbox.raw()?.query_row(MEMORIES, [], |row| row.get(0))?;
    assert!(events.contains("2001-02-03T04:05:06.789Z"), "{events}");
    assert!(memories.contains("2002-03-04T05:06:07.890Z"), "{memories}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 19\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    assert_eq!(
        raw.query_row::<String, _, _>(EVENTS, [], |row| row.get(0))?,
        events
    );
    assert_eq!(
        raw.query_row::<String, _, _>(MEMORIES, [], |row| row.get(0))?,
        memories
    );
    // the program writes with the date of the database, in a house with old dates in it
    let opened = sandbox
        .kioku(&["open", "--why", "To see it work", "A task in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let saved = sandbox
        .kioku(&["save", "--kind", "lesson", "--", "A new note", "A new body"])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let (late, newest): (String, String) = raw.query_row(
        "SELECT (SELECT count(*) FROM event WHERE at >= '2020') || '', (SELECT max(at) FROM event)",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!(
        late, "2",
        "the two new events carry a recent date: {newest}"
    );
    // by hand, with another date, an event and a memory are refused
    let mut message = String::new();
    for sql in [
        "INSERT INTO event (at, agent, action, detail) VALUES ('2999-01-01T00:00:00.000Z', 'ana', 'jotted', 'by hand')",
        "INSERT INTO memory (drawer, kind, title, body, owner, created_at) VALUES ('home', 'lesson', 'Planted', 'planted body', 'ana', '2000-01-01T00:00:00.000Z')",
    ] {
        let refused = raw.execute_batch(sql).err().map(|error| error.to_string());
        assert!(
            refused.as_ref().is_some_and(|text| text.contains("date")),
            "{sql}: {refused:?}"
        );
        message.push_str(refused.as_deref().unwrap_or_default());
    }
    assert!(
        message.contains("of an event") && message.contains("of a memory"),
        "{message}"
    );
    Ok(())
}
