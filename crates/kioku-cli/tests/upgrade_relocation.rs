//! A house at schema 17, with live and closed tasks, children, a move between
//! drawers, an order, an idea, memories and jots in tasks and all their events, is upgraded by a migration that
//! rebuilds the tables task and event: every event and every row stays as it was, no foreign key is broken, and every
//! trigger and index keeps its text and its order, except the ones the migration names.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use rusqlite::Connection;

const EVENTS: &str = "SELECT group_concat(id || '|' || at || '|' || agent || '|' || action || '|' || coalesce(memory, '-') || '|' || coalesce(detail, '-') || '|' || coalesce(task, '-') || '|' || coalesce(step, '-') || '|' || coalesce(note, '-'), ';') FROM (SELECT * FROM event ORDER BY id)";
const TASKS: &str = "SELECT group_concat(id || '|' || uid || '|' || drawer || '|' || coalesce(parent, '-') || '|' || title || '|' || why || '|' || state || '|' || coalesce(result, '-') || '|' || coalesce(holder, '-') || '|' || created_by || '|' || created_at || '|' || debt || '|' || coalesce(proof, '-') || '|' || coalesce(close_reason, '-') || '|' || note_floor || '|' || coalesce(step, '-') || '|' || coalesce(name, '-') || '|' || coalesce(description, '-') || '|' || coalesce(edit, '-') || '|' || coalesce(handoff, '-') || '|' || idea || '|' || coalesce(done_when, '-') || '|' || coalesce(stuck, '-') || '|' || coalesce(decision, '-') || '|' || coalesce(move, '-') || '|' || for_owner || '|' || area, ';') FROM (SELECT * FROM task ORDER BY id)";

/// The triggers and indexes that later migrations make new in a table they rebuild or change, and that are not in the old list.
const NEW_TRIGGERS: [&str; 8] = [
    "task_id_has_a_form",
    "memory_imported_once",
    "agent_worker_not_personal_update",
    "agent_owner_always_personal",
    "node_id_has_a_form_on_insert",
    "node_id_has_a_form_on_update",
    "memory_index_state",
    "task_closed_archives",
];
/// The triggers whose text the relocation migration changes and whose name and place it keeps.
const CHANGED_TRIGGERS: [&str; 3] = ["task_keep", "memory_keep", "jot_keep"];
/// The triggers whose text the import migration changes and whose name and place it keeps.
const CHANGED_IMPORT_TRIGGERS: [&str; 2] = ["memory_origin_is_valid", "memory_dated_by_database"];
/// The triggers whose text the Windows proof path migration changes and whose name and place it keeps.
const CHANGED_PROOF_TRIGGERS: [&str; 1] = ["task_step_close_needs_a_proof"];
/// The triggers whose text the agent personal-permission migration changes and whose name and place it keeps.
const CHANGED_AGENT_TRIGGERS: [&str; 1] = ["agent_keep"];
/// The triggers whose text the migration of the indexes by state changes and whose name and place it keeps.
const CHANGED_INDEX_TRIGGERS: [&str; 1] = ["memory_index"];

/// The triggers of task as they come after the migration: the new one first, then the old ones in their order.
const TASK_TRIGGERS: [&str; 37] = [
    "task_id_has_a_form",
    "task_known_drawer",
    "task_known_agent",
    "task_not_by_a_worker",
    "task_personal_needs_permission",
    "task_assign_uid",
    "task_index",
    "task_text_index",
    "task_keep",
    "task_text_by_edits",
    "task_keep_delete",
    "task_born_open",
    "task_uid_is_assigned",
    "task_debt_has_a_parent",
    "task_known_parent",
    "task_parent_same_drawer",
    "task_not_a_twin",
    "task_born_with_a_current_decision",
    "task_born_unstuck",
    "task_opened_event",
    "task_state_by_steps",
    "task_idea_keep",
    "task_done_when_by_edits",
    "task_decision_by_edits",
    "task_stuck_by_markings",
    "task_parent_by_moves",
    "task_for_owner_by_handoff",
    "task_area_born_at_the_first_level",
    "task_area_born_with_a_name",
    "task_area_born_not_an_idea",
    "task_area_born_not_a_step",
    "task_area_born_with_its_own_name",
    "task_area_born_not_for_the_owner",
    "task_area_keeps_the_first_level",
    "task_area_stays",
    "task_area_by_edits",
    "task_closed_archives",
];
/// The triggers of event, in their order.
const EVENT_TRIGGERS: [&str; 7] = [
    "event_keep",
    "event_keep_delete",
    "event_asked_has_its_text",
    "event_asked_dated_by_database",
    "event_asked_not_by_a_worker",
    "event_asked_personal_needs_permission",
    "event_dated_by_database",
];

fn house_at_17(sandbox: &Sandbox) -> TestResult {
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
         INSERT INTO drawer (id, name, class, path) VALUES ('home', 'Home', 'home', '.'), ('personal', 'Personal', 'personal', NULL), ('system', 'Internal', 'system', NULL), ('app', 'App', 'repo', 'projects/app');
         INSERT INTO agent (name, kind, personal) VALUES ('pat', 'owner', 1), ('ana', 'agent', 0), ('bo', 'agent', 0), ('wil', 'worker', 0);
         INSERT INTO task (id, drawer, title, why, created_by) VALUES ('home-aaaa', 'home', 'Dig the well', 'Water', 'ana'), ('home-bbbb', 'home', 'Fell the oak', 'Shade', 'ana'), ('home-cccc', 'home', 'Mend the roof', 'Rain', 'ana'), ('app-aaaa', 'app', 'Build the shed', 'Tools', 'ana'), ('app-bbbb', 'app', 'Lay the pipes', 'Water', 'ana');
         INSERT INTO task (id, drawer, parent, title, why, created_by) VALUES ('home-dddd', 'home', 'home-cccc', 'Buy tiles', 'Tiles', 'ana'), ('app-cccc', 'app', 'app-aaaa', 'Pour the base', 'Footing', 'ana');
         INSERT INTO task (id, drawer, title, why, created_by, idea) VALUES ('app-eeee', 'app', 'Ideas', 'The parent of the ideas', 'ana', 2);
         INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) VALUES ('home-gggg', 'home', 'Sign the permit', 'Law', 'ana', 1, 'parked', 'pat');
         INSERT INTO task (id, drawer, title, why, created_by, area, name) VALUES ('home-hhhh', 'home', 'Roofs', 'Everything about roofs', 'ana', 1, 'Roofs');
         INSERT INTO task (id, drawer, parent, title, why, created_by, idea) VALUES ('app-ffff', 'app', 'app-eeee', 'Paint it green', 'A thought', 'ana', 1);
         INSERT INTO task_step (task, agent, action) VALUES ('home-aaaa', 'ana', 'take');
         INSERT INTO task_step (task, agent, action, note) VALUES ('home-aaaa', 'ana', 'park', 'Left it');
         INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose word');
         INSERT INTO task_step (task, agent, action, result, reason) VALUES ('home-bbbb', 'ana', 'close', 'abandoned', 'Healthy');
         INSERT INTO task_step (task, agent, action, reason) VALUES ('home-bbbb', 'ana', 'reopen', 'Sick after all');
         INSERT INTO task_edit (task, agent, reason, title, why) VALUES ('home-aaaa', 'ana', 'Clearer', 'Dig the old well', 'Water');
         INSERT INTO task_handoff (task, agent, to_agent, reason) VALUES ('home-bbbb', 'ana', 'bo', 'Bo knows trees');
         INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('app-bbbb', 'ana', 'home-aaaa', 'The pipes go with the well');
         INSERT INTO task_after (task, earlier, agent) VALUES ('home-cccc', 'home-bbbb', 'ana');
         INSERT INTO memory (drawer, kind, title, body, owner, task) VALUES ('home', 'lesson', 'Well depth', 'Ten meters.', 'ana', 'home-aaaa'), ('app', 'lesson', 'Footing', 'Quartz sand.', 'ana', 'app-cccc'), ('app', 'lesson', 'Loose note', 'No task.', 'ana', NULL);
         INSERT INTO jot (drawer, author, text, task) VALUES ('home', 'wil', 'A jot of the well', 'home-aaaa'), ('app', 'wil', 'A loose jot', NULL);",
    )?;
    Ok(())
}

/// The kind, the name, the table and the text of a trigger or an index.
type Entry = (String, String, String, String);

/// Every trigger and index with a text, in the order they were made.
fn schema(conn: &Connection) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let mut statement = conn.prepare(
        "SELECT type, name, tbl_name, sql FROM sqlite_schema WHERE type IN ('trigger', 'index') AND sql IS NOT NULL ORDER BY rowid",
    )?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// What a trigger answers to: its table and its moment, or the table of an index.
fn group(entry: &Entry) -> String {
    let (kind, _, table, text) = entry;
    if kind == "index" {
        return format!("index on {table}");
    }
    let moment: Vec<&str> = text
        .split_whitespace()
        .skip(3)
        .filter(|word| ["BEFORE", "AFTER", "INSERT", "UPDATE", "DELETE"].contains(word))
        .take(2)
        .collect();
    format!("trigger {} on {table}", moment.join(" "))
}

fn names(rows: &[Entry], kind: &str, table: &str) -> Vec<String> {
    rows.iter()
        .filter(|(k, _, t, _)| k == kind && t == table)
        .map(|(_, name, _, _)| name.clone())
        .collect()
}

// the rows and the events of the old house stay as they were; no foreign key is broken; the program opens the house
// and still refuses a twin of a live task.
#[test]
fn a_house_at_schema_17_is_rebuilt_and_keeps_every_event_and_row() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_at_17(&sandbox)?;
    let events: String = sandbox.raw()?.query_row(EVENTS, [], |row| row.get(0))?;
    let tasks: String = sandbox.raw()?.query_row(TASKS, [], |row| row.get(0))?;
    assert!(
        events.matches(';').count() > 10,
        "the old house has its history: {events}"
    );
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert!(doctor.stdout.contains("schema_version 25\n"), "{doctor:?}");
    let raw = sandbox.raw()?;
    raw.pragma_update(None, "foreign_keys", true)?;
    let kept_events: String = raw.query_row(EVENTS, [], |row| row.get(0))?;
    assert_eq!(kept_events, events);
    let kept_tasks: String = raw.query_row(TASKS, [], |row| row.get(0))?;
    assert_eq!(kept_tasks, tasks);
    let broken: i64 = raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    assert_eq!(broken, 0);
    let check: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(check, "ok");
    let quick: String = raw.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    assert_eq!(quick, "ok");
    let health = sandbox.kioku(&["health"]).agent("ana").run()?;
    assert_eq!(health.code, 0, "{health:?}");
    assert!(health.stdout.contains("kioku ok"), "{health:?}");
    let twin = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "home",
            "--why",
            "Again",
            "Dig the old well",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(twin.code, 1, "{twin:?}");
    assert!(twin.all().contains("already alive"), "{twin:?}");
    // the program still opens a task in the new house, with its event after the old history
    let opened = sandbox
        .kioku(&[
            "open",
            "--drawer",
            "home",
            "--why",
            "To see it work",
            "Sweep the yard",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(opened.code, 0, "{opened:?}");
    let last: String = raw.query_row(
        "SELECT action || '|' || agent FROM event ORDER BY id DESC LIMIT 1",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(last, "opened|ana");
    Ok(())
}

// the 35 triggers and the 4 indexes of task and the 7 triggers and 2 indexes of event come back in the order they had,
// and each with its own text; the triggers of every other table stay as they were and in their order.
#[test]
fn every_trigger_and_index_keeps_its_text_and_its_order() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_at_17(&sandbox)?;
    let before = schema(&sandbox.raw()?)?;
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert_eq!(doctor.code, 0, "{doctor:?}");
    let after = schema(&sandbox.raw()?)?;
    assert_eq!(names(&after, "trigger", "task"), TASK_TRIGGERS);
    assert_eq!(names(&after, "trigger", "event"), EVENT_TRIGGERS);
    assert_eq!(
        names(&after, "index", "task"),
        ["task_drawer", "task_parent", "task_holder", "task_decision"]
    );
    assert_eq!(
        names(&after, "index", "event"),
        ["event_memory", "event_task"]
    );
    // every old trigger and index is there, with the same text unless it is one of the changed ones, and the triggers
    // that run at the same moment of the same table (before or after an insert, an update or a delete) keep the order
    // in which they answer. The ones the migration makes new are not in the old list.
    let mut groups: Vec<String> = before.iter().map(group).collect();
    groups.sort();
    groups.dedup();
    for wanted in groups {
        let old: Vec<_> = before
            .iter()
            .filter(|entry| group(entry) == wanted)
            .collect();
        let kept: Vec<_> = after
            .iter()
            .filter(|entry| group(entry) == wanted && !NEW_TRIGGERS.contains(&entry.1.as_str()))
            .collect();
        let old_names: Vec<_> = old.iter().map(|entry| entry.1.as_str()).collect();
        let kept_names: Vec<_> = kept.iter().map(|entry| entry.1.as_str()).collect();
        assert_eq!(old_names, kept_names, "the order of {wanted} changed");
        for (before_row, after_row) in old.iter().zip(&kept) {
            if CHANGED_TRIGGERS.contains(&before_row.1.as_str()) {
                assert!(
                    after_row.3.contains("kioku admin relocate"),
                    "{} names the way",
                    before_row.1
                );
            } else if CHANGED_IMPORT_TRIGGERS.contains(&before_row.1.as_str()) {
                assert!(
                    after_row.3.contains("'import'"),
                    "{} handles import",
                    before_row.1
                );
            } else if CHANGED_PROOF_TRIGGERS.contains(&before_row.1.as_str()) {
                assert!(
                    after_row.3.contains("path [A-Za-z]:\\?*"),
                    "{} accepts Windows paths",
                    before_row.1
                );
            } else if CHANGED_INDEX_TRIGGERS.contains(&before_row.1.as_str()) {
                assert!(
                    after_row.3.contains("memory_archived_fts"),
                    "{} knows the index of each state",
                    before_row.1
                );
            } else if CHANGED_AGENT_TRIGGERS.contains(&before_row.1.as_str()) {
                assert!(
                    after_row.3.contains("OF name, kind, created_at ON agent"),
                    "{} allows personal updates while keeping other columns immutable",
                    before_row.1
                );
            } else {
                assert_eq!(
                    before_row.3, after_row.3,
                    "the text of {} changed",
                    before_row.1
                );
            }
        }
    }
    Ok(())
}

fn squeeze(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '"')
        .collect()
}

// the new table of the tasks has the same columns in the same order and every rule of the old one except the form of
// the id, which is a trigger now; the table of the events admits the action of a relocation and nothing else is new.
#[test]
fn the_rebuilt_tables_keep_their_columns_and_their_rules() -> TestResult {
    let sandbox = Sandbox::new()?;
    house_at_17(&sandbox)?;
    let columns = "SELECT group_concat(name || ':' || type || ':' || \"notnull\" || ':' || coalesce(dflt_value, '-') || ':' || pk || ':' || hidden, ';') FROM pragma_table_xinfo('";
    let raw = sandbox.raw()?;
    let table_sql = |conn: &Connection, name: &str| -> Result<String, rusqlite::Error> {
        conn.query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = ?1",
            [name],
            |row| row.get(0),
        )
    };
    let old_columns: String = raw.query_row(&format!("{columns}task')"), [], |row| row.get(0))?;
    let old_task = table_sql(&raw, "task")?;
    let old_event_columns: String =
        raw.query_row(&format!("{columns}event')"), [], |row| row.get(0))?;
    let old_event = table_sql(&raw, "event")?;
    drop(raw);
    let doctor = sandbox.kioku(&["admin", "doctor"]).run()?;
    assert_eq!(doctor.code, 0, "{doctor:?}");
    let raw = sandbox.raw()?;
    let new_columns: String = raw.query_row(&format!("{columns}task')"), [], |row| row.get(0))?;
    assert_eq!(new_columns, old_columns);
    let constraint = squeeze(
        "CONSTRAINT task_id_has_a_form CHECK (
            length(id) = length(drawer) + 5
            AND substr(id, 1, length(drawer) + 1) = drawer || '-'
            AND substr(id, -4) NOT GLOB '*[^a-z0-9]*'
        )",
    );
    let without = squeeze(&old_task).replace(&constraint, "");
    assert!(
        squeeze(&old_task).contains(&constraint),
        "the old table has the constraint"
    );
    assert_eq!(squeeze(&table_sql(&raw, "task")?), without);
    let new_event_columns: String =
        raw.query_row(&format!("{columns}event')"), [], |row| row.get(0))?;
    assert_eq!(new_event_columns, old_event_columns);
    let wider = squeeze(&old_event).replace("'after_dropped'", "'after_dropped','relocated'");
    assert_eq!(squeeze(&table_sql(&raw, "event")?), wider);
    Ok(())
}
