//! A house made by the pieces before this one, at schema 15, with tasks, edits, handovers, moves, memories and jots and
//! all their events, is upgraded so that a task can wait for the owner and memories can be disputed; every event it had
//! stays exactly as it was, and the rules of the older tasks still hold.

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
        include_str!("../../kioku-core/src/sql/0014_language.sql"),
        include_str!("../../kioku-core/src/sql/0015_ways_and_dates.sql"),
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '15');
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL);
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana'), ('home-cccc', 'home', 'Mend the roof', 'Rain', 'ana');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('home-dddd', 'home', 'home-cccc', 'Buy tiles', 'Tiles', 'ana');
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-bbbb', 'ana', 'close', 'abandoned', 'Healthy');
         INSERT INTO task_step (task, agent, action, reason) VALUES ('home-bbbb', 'ana', 'reopen', 'Sick after all');
         INSERT INTO task_step (task, agent, action, result, reason, children_to) VALUES ('home-cccc', 'ana', 'close', 'abandoned', 'Moved on', 'home-bbbb');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-aaaa', 'ana', 'Clearer', 'Dig the old well', 'Water');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-bbbb', 'ana', 'bo', 'Bo knows trees');
         INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('home-dddd', 'ana', 'home-aaaa', 'The well needs tiles');
         INSERT INTO task_after (task, earlier, agent) VALUES ('home-aaaa', 'home-bbbb', 'ana');
         INSERT INTO task_stuck (task, agent, missing) VALUES ('home-aaaa', 'ana', 'A rope');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before owners.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana'), ('home', 'lesson', 'Side note', 'Goes with the newer one.', 'bo');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO link (a, b, agent) VALUES (2, 3, 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before owners');
         UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1;",
    )?;
    Ok(())
}

// the tasks keep their text, their parents and every event, the events that the old rules write still come after the
// old history, and a task for the owner and a dispute work in the upgraded house.
#[test]
fn a_house_of_the_previous_piece_gets_owner_tasks_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 12, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 18\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let marks: String = raw.query_row(
        "SELECT group_concat(id || for_owner, ',') FROM (SELECT id, for_owner FROM task ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(marks, "home-aaaa0,home-bbbb0,home-cccc0,home-dddd0");
    // a task for the owner is opened by the program, and its events come after the old history
    let opened = sandbox
        .kioku(&[
            "open",
            "--for",
            "owner",
            "--why",
            "To see it work",
            "Ask in an old house",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    assert!(opened.stdout.contains("| parked | for owner"), "{opened:?}");
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    assert!(after.starts_with(&format!("{}opened", last + 1)), "{after}");
    // two memories of different authors are disputed
    let disputed = sandbox
        .kioku(&["dispute", "2", "--against", "3"])
        .agent("ana")
        .run()?;
    assert_eq!(disputed.code, 0, "{disputed:?}");
    assert!(
        disputed
            .stdout
            .starts_with("disputed #2 against #3 | task "),
        "{disputed:?}"
    );
    // the older rules of a task still hold: an ordinary task is held by who holds it
    let refused = sandbox
        .kioku(&[
            "edit",
            "home-aaaa",
            "--title",
            "Dig a new well",
            "--reason",
            "Not mine",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.all().contains("held by ana"), "{refused:?}");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
