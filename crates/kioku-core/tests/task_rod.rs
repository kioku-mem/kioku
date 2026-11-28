//! What the database refuses and records by itself about the done-when of a task, the memory it comes from and its
//! stuck mark.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, abandon, park, ready, refused, scalar, step, task};

const ROD_ONLY_EDITS: &str = "done-when only through kioku edit";
const MEMORY_ONLY_EDITS: &str = "memory it comes from only through kioku edit";
const ONLY_STUCK: &str = "only through kioku stuck";

/// An edit that keeps the title, the reason, the description and the name, and gives the done-when and the pinned
/// memory it carries; both are pieces of SQL.
fn edit_rod(task: &str, agent: &str, reason: &str, done_when: &str, decision: &str) -> String {
    format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when, decision) \
         SELECT id, '{agent}', '{reason}', title, why, description, name, {done_when}, {decision} \
         FROM task WHERE id = '{task}'"
    )
}

/// An edit that changes the title and keeps all the rest.
fn retitle(task: &str, agent: &str, title: &str) -> String {
    format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when, decision) \
         SELECT id, '{agent}', 'A new title', '{title}', why, description, name, done_when, decision \
         FROM task WHERE id = '{task}'"
    )
}

fn memory(title: &str) -> String {
    format!(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'decision', '{title}', 'Body', 'ana')"
    )
}

fn replace(old: i64, new: i64) -> String {
    format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({old}, {new}, 'ana', 'It changed')"
    )
}

fn last_event(
    conn: &rusqlite::Connection,
    action: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    scalar(
        conn,
        &format!(
            "SELECT coalesce(detail, '-') FROM event WHERE action = '{action}' ORDER BY id DESC LIMIT 1"
        ),
    )
}

// the done-when of a task is never written by hand, and a number of edit is no key unless it is the newest edit,
// of this task, with the done-when it carries.
#[test]
fn the_done_when_of_a_task_changes_only_through_an_edit() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Hang the gate", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET done_when = 'By hand' WHERE id = 'home-aaaa'",
        ROD_ONLY_EDITS,
    );
    conn.execute_batch(&edit_rod(
        "home-aaaa",
        "ana",
        "A rod",
        "'The gate swings'",
        "NULL",
    ))?;
    assert_eq!(
        scalar(&conn, "SELECT done_when FROM task WHERE id = 'home-aaaa'")?,
        "The gate swings"
    );
    refused(
        &conn,
        "UPDATE task SET done_when = NULL WHERE id = 'home-aaaa'",
        ROD_ONLY_EDITS,
    );
    // the number of an edit of another task, or one that was applied already, is no key
    conn.execute_batch(&edit_rod(
        "home-bbbb",
        "ana",
        "Another",
        "'The shed is red'",
        "NULL",
    ))?;
    refused(
        &conn,
        "UPDATE task SET done_when = 'The shed is red', edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-aaaa'",
        ROD_ONLY_EDITS,
    );
    refused(
        &conn,
        "UPDATE task SET done_when = 'The gate swings', edit = (SELECT min(id) FROM task_edit) WHERE id = 'home-bbbb'",
        ROD_ONLY_EDITS,
    );
    refused(
        &conn,
        "UPDATE task SET done_when = 'A lie', edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-bbbb'",
        ROD_ONLY_EDITS,
    );
    assert_eq!(
        scalar(&conn, "SELECT done_when FROM task WHERE id = 'home-aaaa'")?,
        "The gate swings"
    );
    Ok(())
}

// an edit that gives a done-when leaves one event with the done-when from before and from after, in full; the
// done-when is changed, never taken away, and it is never blank or longer than a sentence.
#[test]
fn an_edit_of_the_done_when_is_told_in_its_event_and_never_takes_it_away() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Hang the gate", "ana"))?;
    conn.execute_batch(&edit_rod(
        "home-aaaa",
        "bo",
        "A rod",
        "'The gate swings'",
        "NULL",
    ))?;
    assert_eq!(
        last_event(&conn, "edited")?,
        "done-when: none -> \"The gate swings\" | reason: A rod"
    );
    conn.execute_batch(&edit_rod(
        "home-aaaa",
        "ana",
        "Wider",
        "'The gate swings free'",
        "NULL",
    ))?;
    assert_eq!(
        last_event(&conn, "edited")?,
        "done-when: \"The gate swings\" -> \"The gate swings free\" | reason: Wider"
    );
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "Without one", "NULL", "NULL"),
        "changed, not taken away",
    );
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "Blank", "'   '", "NULL"),
        "task_done_when_is_given",
    );
    let long = "x".repeat(301);
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "Long", &format!("'{long}'"), "NULL"),
        "task_done_when_has_its_limit",
    );
    refused(
        &conn,
        &edit_rod(
            "home-aaaa",
            "ana",
            "The same",
            "'The gate swings free'",
            "NULL",
        ),
        "an edit changes at least one of",
    );
    // the other fields keep their own lines in the event, and the done-when comes after the name
    conn.execute_batch(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when, decision) \
         SELECT id, 'ana', 'Both', 'Hang the new gate', why, description, 'Gate', 'The new gate swings', decision \
         FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(
        last_event(&conn, "edited")?,
        "title: \"Hang the gate\" -> \"Hang the new gate\" | name: none -> \"Gate\" | done-when: \"The gate swings free\" -> \"The new gate swings\" | reason: Both"
    );
    Ok(())
}

// a task comes only from a memory that counts today: one that does not exist, or that was replaced, is refused by
// the database with the memory that counts today, and the same one that the task already has is no change.
#[test]
fn a_task_is_pinned_only_to_a_memory_that_counts_today() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Hang the gate", "ana"))?;
    conn.execute_batch(&memory("Gate stays white"))?; // #2: the house brings #1
    conn.execute_batch(&memory("Gate goes blue"))?; // #3
    conn.execute_batch(&memory("Gate goes green"))?; // #4
    conn.execute_batch(&replace(2, 3))?;
    conn.execute_batch(&replace(3, 4))?;
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "Nothing there", "NULL", "99999"),
        "memory #99999 does not exist",
    );
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "An old one", "NULL", "2"),
        "memory #2 is superseded; the one that counts today is #4",
    );
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "A middle one", "NULL", "3"),
        "memory #3 is superseded; the one that counts today is #4",
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, decision) \
         VALUES ('home-cccc', 'home', 'Born old', 'Because', 'ana', 2)",
        "memory #2 is superseded; the one that counts today is #4",
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, decision) \
         VALUES ('home-cccc', 'home', 'Born nowhere', 'Because', 'ana', 99999)",
        "memory #99999 does not exist",
    );
    conn.execute_batch(&edit_rod("home-aaaa", "ana", "Comes from it", "NULL", "4"))?;
    assert_eq!(
        last_event(&conn, "edited")?,
        "decision: none -> #4 | reason: Comes from it"
    );
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by, decision) \
         VALUES ('home-cccc', 'home', 'Born right', 'Because', 'ana', 4)",
    )?;
    // the memory is replaced later: the task keeps pointing at it, and can still be edited for other things
    conn.execute_batch(&memory("Gate goes red"))?; // #5
    conn.execute_batch(&replace(4, 5))?;
    conn.execute_batch(&retitle("home-aaaa", "ana", "Hang the red gate"))?;
    assert_eq!(
        scalar(&conn, "SELECT decision FROM task WHERE id = 'home-aaaa'")?,
        "4"
    );
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "Same old", "NULL", "2"),
        "memory #2 is superseded; the one that counts today is #5",
    );
    conn.execute_batch(&edit_rod("home-aaaa", "ana", "To the new", "NULL", "5"))?;
    assert_eq!(
        last_event(&conn, "edited")?,
        "decision: #4 -> #5 | reason: To the new"
    );
    conn.execute_batch(&edit_rod(
        "home-aaaa",
        "ana",
        "Not from there",
        "NULL",
        "NULL",
    ))?;
    assert_eq!(
        last_event(&conn, "edited")?,
        "decision: #5 -> none | reason: Not from there"
    );
    refused(
        &conn,
        &edit_rod("home-aaaa", "ana", "Nothing changes", "NULL", "NULL"),
        "an edit changes at least one of",
    );
    Ok(())
}

// the memory a task comes from is never written by hand, and a number of edit is no key unless it is the newest
// edit, of this task, with the memory it carries.
#[test]
fn the_memory_a_task_comes_from_changes_only_through_an_edit() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Hang the gate", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    conn.execute_batch(&memory("Gate stays white"))?; // #2
    refused(
        &conn,
        "UPDATE task SET decision = 2 WHERE id = 'home-aaaa'",
        MEMORY_ONLY_EDITS,
    );
    conn.execute_batch(&edit_rod("home-aaaa", "ana", "Pinned", "NULL", "2"))?;
    refused(
        &conn,
        "UPDATE task SET decision = NULL WHERE id = 'home-aaaa'",
        MEMORY_ONLY_EDITS,
    );
    refused(
        &conn,
        "UPDATE task SET decision = 1 WHERE id = 'home-aaaa'",
        MEMORY_ONLY_EDITS,
    );
    // the number of an edit of another task, or one that was applied already, is no key
    conn.execute_batch(&edit_rod("home-bbbb", "ana", "Pinned too", "NULL", "2"))?;
    refused(
        &conn,
        "UPDATE task SET decision = 1, edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-aaaa'",
        MEMORY_ONLY_EDITS,
    );
    refused(
        &conn,
        "UPDATE task SET decision = NULL, edit = (SELECT min(id) FROM task_edit) WHERE id = 'home-bbbb'",
        MEMORY_ONLY_EDITS,
    );
    assert_eq!(
        scalar(&conn, "SELECT group_concat(decision) FROM task")?,
        "2,2"
    );
    Ok(())
}

// stuck is a mark, not a state: putting it and taking it away is one row of task_stuck, with its event, and it never
// moves the state or who holds the task.
#[test]
fn marking_a_task_stuck_leaves_an_event_and_does_not_move_its_state() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Lay the tiles", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(
        "INSERT INTO task_stuck (task, agent, missing) VALUES ('home-aaaa', 'ana', 'The tiles from the supplier')",
    )?;
    assert_eq!(
        scalar(&conn, "SELECT stuck FROM task WHERE id = 'home-aaaa'")?,
        "The tiles from the supplier"
    );
    assert_eq!(tasks::state(&conn, "home-aaaa")?, "active ana");
    assert_eq!(
        scalar(
            &conn,
            "SELECT agent || '|' || coalesce(detail, '-') FROM event WHERE action = 'stuck' AND task = 'home-aaaa' ORDER BY id LIMIT 1"
        )?,
        "ana|missing: The tiles from the supplier"
    );
    // another mark replaces it, and parking leaves it where it was
    conn.execute_batch(
        "INSERT INTO task_stuck (task, agent, missing) VALUES ('home-aaaa', 'ana', 'A second supplier')",
    )?;
    conn.execute_batch(&park("home-aaaa", "ana", "Waiting"))?;
    assert_eq!(
        scalar(&conn, "SELECT stuck FROM task WHERE id = 'home-aaaa'")?,
        "A second supplier"
    );
    assert_eq!(tasks::state(&conn, "home-aaaa")?, "parked ana");
    conn.execute_batch("INSERT INTO task_stuck (task, agent) VALUES ('home-aaaa', 'ana')")?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT coalesce(stuck, '-') FROM task WHERE id = 'home-aaaa'"
        )?,
        "-"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT coalesce(detail, '-') FROM event WHERE action = 'unstuck' AND task = 'home-aaaa'"
        )?,
        "-"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE task = 'home-aaaa' AND action IN ('stuck', 'unstuck')"
        )?,
        "3"
    );
    assert_eq!(tasks::state(&conn, "home-aaaa")?, "parked ana");
    Ok(())
}

// the mark of a task is never written by hand: not to put it, not to take it away, and not with the number of
// a marking of another task.
#[test]
fn the_mark_of_a_task_changes_only_through_a_marking() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Lay the tiles", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET stuck = 'By hand' WHERE id = 'home-aaaa'",
        ONLY_STUCK,
    );
    conn.execute_batch(
        "INSERT INTO task_stuck (task, agent, missing) VALUES ('home-aaaa', 'ana', 'Tiles')",
    )?;
    refused(
        &conn,
        "UPDATE task SET stuck = NULL WHERE id = 'home-aaaa'",
        ONLY_STUCK,
    );
    refused(
        &conn,
        "UPDATE task SET stuck = 'Other' WHERE id = 'home-aaaa'",
        ONLY_STUCK,
    );
    // the newest marking is of another task: it is no key for this one, not even to take the mark away
    conn.execute_batch(
        "INSERT INTO task_stuck (task, agent, missing) VALUES ('home-bbbb', 'ana', 'Paint')",
    )?;
    refused(
        &conn,
        "UPDATE task SET stuck = NULL WHERE id = 'home-aaaa'",
        ONLY_STUCK,
    );
    refused(
        &conn,
        "UPDATE task SET stuck = 'Paint' WHERE id = 'home-aaaa'",
        ONLY_STUCK,
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, stuck) \
         VALUES ('home-cccc', 'home', 'Born stuck', 'Because', 'ana', 'Born')",
        "born without a stuck mark",
    );
    assert_eq!(
        scalar(&conn, "SELECT group_concat(stuck) FROM task")?,
        "Tiles,Paint"
    );
    Ok(())
}

// a marking is made by an agent that exists and is not a worker, on a task that exists, is not closed and is not
// held by another agent, and it changes the mark; the personal drawer is for those who may write in it.
#[test]
fn a_marking_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Lay the tiles", "ana"))?;
    conn.execute_batch(&task("personal-aaaa", "A private chore", "kai"))?;
    let mark = |task: &str, agent: &str, missing: &str| {
        format!(
            "INSERT INTO task_stuck (task, agent, missing) VALUES ('{task}', '{agent}', {missing})"
        )
    };
    refused(&conn, &mark("home-zzzz", "ana", "'Tiles'"), "unknown task");
    refused(
        &conn,
        &mark("home-aaaa", "nobody", "'Tiles'"),
        "unknown agent",
    );
    refused(
        &conn,
        &mark("home-aaaa", "wil", "'Tiles'"),
        "a worker cannot mark a task stuck",
    );
    refused(
        &conn,
        &mark("personal-aaaa", "ana", "'Tiles'"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    conn.execute_batch(&mark("personal-aaaa", "kai", "'Tiles'"))?;
    refused(
        &conn,
        &mark("home-aaaa", "ana", "'   '"),
        "task_stuck_missing_is_given",
    );
    refused(
        &conn,
        &mark("home-aaaa", "ana", &format!("'{}'", "x".repeat(301))),
        "task_stuck_missing_has_its_limit",
    );
    refused(
        &conn,
        &mark("home-aaaa", "ana", "NULL"),
        "the task is not stuck",
    );
    conn.execute_batch(&mark("home-aaaa", "ana", "'Tiles'"))?;
    refused(
        &conn,
        &mark("home-aaaa", "bo", "'Tiles'"),
        "the task is already stuck with that",
    );
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    refused(
        &conn,
        &mark("home-aaaa", "bo", "'Other'"),
        "the task is held by ana",
    );
    refused(
        &conn,
        &mark("home-aaaa", "bo", "NULL"),
        "the task is held by ana",
    );
    conn.execute_batch(&abandon("home-aaaa", "ana", "No tiles"))?;
    refused(
        &conn,
        &mark("home-aaaa", "ana", "'Late'"),
        "a closed task is not marked stuck",
    );
    refused(
        &conn,
        &mark("home-aaaa", "ana", "NULL"),
        "a closed task is not marked stuck",
    );
    assert_eq!(
        scalar(&conn, "SELECT stuck FROM task WHERE id = 'home-aaaa'")?,
        "Tiles"
    );
    Ok(())
}

// a marking and the events it leaves are never changed or deleted.
#[test]
fn a_marking_is_never_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Lay the tiles", "ana"))?;
    conn.execute_batch(
        "INSERT INTO task_stuck (task, agent, missing) VALUES ('home-aaaa', 'ana', 'Tiles')",
    )?;
    conn.execute_batch("INSERT INTO task_stuck (task, agent) VALUES ('home-aaaa', 'ana')")?;
    refused(
        &conn,
        "UPDATE task_stuck SET missing = 'Else' WHERE id = 1",
        "a task marking cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_stuck WHERE id = 1",
        "a task marking cannot be deleted",
    );
    refused(
        &conn,
        "UPDATE event SET detail = 'Else' WHERE action = 'stuck'",
        "an event cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM event WHERE action IN ('stuck', 'unstuck')",
        "an event cannot be deleted",
    );
    Ok(())
}
