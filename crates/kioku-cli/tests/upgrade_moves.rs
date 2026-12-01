//! A house made by the pieces before this one, at schema 11, with tasks, edits, handovers, memories and jots and all
//! their events, is upgraded so that tasks can be moved and ordered; every event it had stays exactly as it was.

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
    ] {
        old.execute_batch(sql)?;
    }
    old.pragma_update(None, "application_id", 0x4B49_4F4B)?;
    old.execute_batch(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16)))), ('schema_version', '11');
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
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Old note', 'Written before moves.', 'ana'), ('home', 'lesson', 'Newer note', 'Replaces the old one.', 'ana'), ('home', 'lesson', 'Side note', 'Goes with the newer one.', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (1, 2, 'ana', 'older');
         INSERT INTO link (a, b, agent) VALUES (2, 3, 'ana');
         INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot before moves');
         UPDATE jot SET state = 'accepted', reviewed_by = 'ana' WHERE id = 1;",
    )?;
    Ok(())
}

// the tasks keep their text, their parents and every event, and the events that the old rules write still come, in
// the number that follows the last old event; the new rules of a move work in the upgraded house.
#[test]
fn a_house_of_the_previous_piece_gets_moves_and_keeps_its_events() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_with_history(&sandbox)?;
    let before: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let last: i64 = sandbox
        .raw()?
        .query_row("SELECT max(id) FROM event", [], |row| row.get(0))?;
    assert!(last > 12, "the old house has its history: {before}");
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 20\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    let kept: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept, before);
    let tree: String = raw.query_row(
        "SELECT group_concat(id || ':' || title || ':' || coalesce(parent, '-') || ':' || state, ';') FROM (SELECT * FROM task ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(
        tree,
        "home-aaaa:Dig the old well:-:parked;home-bbbb:Fell the oak:-:parked;home-cccc:Mend the roof:-:closed;home-dddd:Buy tiles:home-bbbb:open"
    );
    // the old rules that write events still do, and the new ones come after the old history
    let opened = sandbox
        .kioku(&["open", "--why", "To see it work", "A task in an old house"])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    raw.execute_batch(
        "INSERT INTO jot (drawer, author, text) VALUES ('home', 'wil', 'A jot after moves');
         INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', 'Fourth', 'Fourth body', 'ana');
         INSERT INTO supersession (old, new, agent, reason) VALUES (3, 4, 'ana', 'again');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-dddd', 'ana', 'Clearer', 'Buy red tiles', 'Tiles');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-dddd', 'ana', 'bo', 'Bo buys tiles');
         INSERT INTO task_step (task, agent, action) VALUES ('home-dddd', 'bo', 'take');
         INSERT INTO task_note (task, author, text) VALUES ('home-dddd', 'bo', 'Buying');
         INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('home-aaaa', 'ana', 'home-dddd', 'The well needs tiles');
         INSERT INTO task_after (task, earlier, agent) VALUES ('home-aaaa', 'home-bbbb', 'ana');
         INSERT INTO task_after_drop (task, earlier, agent, reason) VALUES ('home-aaaa', 'home-bbbb', 'ana', 'Changed my mind');",
    )?;
    let after: String = raw.query_row(
        "SELECT group_concat(id || action, ',') FROM (SELECT id, action FROM event WHERE id > ?1 ORDER BY id)",
        [last],
        |row| row.get(0),
    )?;
    let expected = [
        "opened",
        "jotted",
        "saved",
        "superseded",
        "edited",
        "handed",
        "taken",
        "noted",
        "moved",
        "child_in",
        "after_added",
        "after_dropped",
    ];
    let wanted: Vec<String> = expected
        .iter()
        .enumerate()
        .map(|(n, action)| format!("{}{action}", last + 1 + i64::try_from(n).unwrap_or(0)))
        .collect();
    assert_eq!(after, wanted.join(","));
    let moved: String = raw.query_row(
        "SELECT parent || '|' || state || '|' || holder FROM task WHERE id = 'home-aaaa'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(moved, "home-dddd|parked|ana");
    // the older rules of a task still hold in the upgraded house: editing and handing over by the program
    let edited = sandbox
        .kioku(&[
            "edit",
            "home-bbbb",
            "--name",
            "Oak",
            "--reason",
            "A short name",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(edited.code, 0, "{edited:?}");
    raw.execute_batch("PRAGMA foreign_keys = ON")?;
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    Ok(())
}
