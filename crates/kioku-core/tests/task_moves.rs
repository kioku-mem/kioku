//! What the database refuses and records by itself when a task is moved under another parent: the rules of a move,
//! its events, and that nobody changes the parent of a task by hand.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use moves::mv;
use tasks::{TestResult, abandon, child, park, ready, refused, scalar, step, task};

const ONLY_MOVES: &str = "only through kioku move";

const EVENTS: &str = "SELECT group_concat(agent || '|' || action || '|' || task || '|' || detail, ';') \
     FROM (SELECT * FROM event WHERE action IN ('moved', 'child_out', 'child_in') ORDER BY id)";

// a move hangs the task under the new parent with its children and its state, and leaves three events: one in the
// task, one in the parent it leaves and one in the parent it goes to.
#[test]
fn a_move_hangs_the_task_under_the_new_parent_and_leaves_its_events() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "Prune trees", "ana"))?;
    conn.execute_batch(&child("home-dddd", "home-cccc", "Buy shears", "ana"))?;
    conn.execute_batch(&step("home-cccc", "ana", "take"))?;
    conn.execute_batch(&mv("home-cccc", "ana", "home-bbbb", "The barn owns it"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT parent || ' ' || state || ' ' || holder FROM task WHERE id = 'home-cccc'"
        )?,
        "home-bbbb active ana"
    );
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-dddd'")?,
        "home-cccc",
        "what hangs from the task goes with it"
    );
    assert_eq!(
        scalar(&conn, EVENTS)?,
        "ana|moved|home-cccc|from home-aaaa to home-bbbb | reason: The barn owns it;\
         ana|child_out|home-aaaa|home-cccc to home-bbbb | reason: The barn owns it;\
         ana|child_in|home-bbbb|home-cccc from home-aaaa | reason: The barn owns it"
    );
    Ok(())
}

// a task with no parent has nothing to leave: it says so and only the parent it goes to has an event.
#[test]
fn a_task_with_no_parent_leaves_no_event_in_the_parent_it_leaves() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&mv("home-bbbb", "bo", "home-aaaa", "Part of it"))?;
    assert_eq!(
        scalar(&conn, EVENTS)?,
        "bo|moved|home-bbbb|from none to home-aaaa | reason: Part of it;\
         bo|child_in|home-aaaa|home-bbbb from none | reason: Part of it"
    );
    Ok(())
}

// a task hangs from a parent of another drawer and stays in its own drawer; opening a child there is still refused.
#[test]
fn a_move_across_drawers_leaves_the_task_in_its_drawer() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("app-bbbb", "Release", "ana"))?;
    conn.execute_batch(&mv("app-bbbb", "ana", "home-aaaa", "Part of the house"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT drawer || ' ' || parent FROM task WHERE id = 'app-bbbb'"
        )?,
        "app home-aaaa"
    );
    refused(
        &conn,
        &child("app-cccc", "home-aaaa", "Opened by hand", "ana"),
        "a child task lives in the drawer of its parent",
    );
    refused(
        &conn,
        "UPDATE task SET drawer = 'home' WHERE id = 'app-bbbb'",
        "a task keeps its drawer, author and date",
    );
    Ok(())
}

// a move needs a task and a parent that exist, an agent that exists and is not a worker, a reason, and a parent
// that is not the task itself, not one of its descendants and not the one it hangs from; a closed task is not moved
// and a closed task takes nothing; the task that another agent holds is not moved; the same task is not alive in
// the new parent; and the personal drawer is not mixed with the rest.
#[test]
fn a_move_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "Prune trees", "ana"))?;
    conn.execute_batch(&child("home-dddd", "home-cccc", "Buy shears", "ana"))?;
    conn.execute_batch(&child("home-iiii", "home-bbbb", "prune  TREES", "ana"))?;
    conn.execute_batch(&task("home-eeee", "Old chore", "ana"))?;
    conn.execute_batch(&abandon("home-eeee", "ana", "Not needed"))?;
    conn.execute_batch(&task("home-ffff", "Hold the ladder", "bo"))?;
    conn.execute_batch(&step("home-ffff", "bo", "take"))?;
    conn.execute_batch(&task("personal-gggg", "A private chore", "kai"))?;
    conn.execute_batch(&task("personal-hhhh", "A private errand", "kai"))?;
    refused(
        &conn,
        &mv("home-zzzz", "ana", "home-bbbb", "No task"),
        "unknown task",
    );
    refused(
        &conn,
        &mv("home-cccc", "ana", "home-zzzz", "No parent"),
        "unknown parent task",
    );
    refused(
        &conn,
        &mv("home-bbbb", "nobody", "home-aaaa", "Nobody"),
        "unknown agent",
    );
    refused(
        &conn,
        &mv("home-bbbb", "wil", "home-aaaa", "A worker"),
        "a worker cannot move a task",
    );
    for reason in ["", "   "] {
        refused(
            &conn,
            &mv("home-bbbb", "ana", "home-aaaa", reason),
            "a reason is required to move a task",
        );
    }
    refused(
        &conn,
        &mv("home-aaaa", "ana", "home-aaaa", "Itself"),
        "a task cannot hang from itself",
    );
    refused(
        &conn,
        &mv("home-cccc", "ana", "home-aaaa", "Already there"),
        "already hangs from that parent",
    );
    for deeper in ["home-cccc", "home-dddd"] {
        refused(
            &conn,
            &mv("home-aaaa", "ana", deeper, "A cycle"),
            "would make a cycle",
        );
    }
    refused(
        &conn,
        &mv("home-eeee", "ana", "home-bbbb", "Closed task"),
        "a closed task is not moved: kioku reopen",
    );
    refused(
        &conn,
        &mv("home-bbbb", "ana", "home-eeee", "Closed parent"),
        "the parent is closed",
    );
    refused(
        &conn,
        &mv("home-ffff", "ana", "home-bbbb", "Held by another"),
        "the task is held by bo; leave a note instead",
    );
    refused(
        &conn,
        &mv("home-cccc", "ana", "home-bbbb", "Twin"),
        "the same task is already alive: home-iiii",
    );
    refused(
        &conn,
        &mv("personal-gggg", "kai", "home-bbbb", "Mixing"),
        "personal tasks are not mixed with the others",
    );
    refused(
        &conn,
        &mv("home-bbbb", "kai", "personal-gggg", "Mixing"),
        "personal tasks are not mixed with the others",
    );
    refused(
        &conn,
        &mv("personal-gggg", "bo", "personal-hhhh", "No permission"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task_move")?,
        "0",
        "a refused move leaves no row"
    );
    conn.execute_batch(&mv("personal-gggg", "kai", "personal-hhhh", "Tidy up"))?;
    conn.execute_batch(&mv("home-ffff", "bo", "home-bbbb", "The holder moves it"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_move")?, "2");
    Ok(())
}

// the same task alive under the new parent is the same title without capitals or extra spaces, whatever the drawer of
// each one; the parent itself is not the same task as its child, and a closed task is not in the way.
#[test]
fn the_same_task_is_judged_by_its_title_among_the_children_of_the_new_parent() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "Sweep leaves", "ana"))?;
    conn.execute_batch(&task("app-dddd", "sweep   LEAVES", "ana"))?;
    conn.execute_batch(&child("home-eeee", "home-bbbb", "Barn", "ana"))?;
    refused(
        &conn,
        &mv("app-dddd", "ana", "home-aaaa", "A twin of another drawer"),
        "the same task is already alive: home-cccc",
    );
    conn.execute_batch(&abandon("home-cccc", "ana", "Not needed"))?;
    conn.execute_batch(&mv("app-dddd", "ana", "home-aaaa", "No twin alive"))?;
    // the parent itself is not the same task as the task that goes under it
    conn.execute_batch(&mv("home-eeee", "ana", "home-aaaa", "Out of the barn"))?;
    conn.execute_batch(&task("app-ffff", "Barn", "ana"))?;
    conn.execute_batch(&mv(
        "app-ffff",
        "ana",
        "home-bbbb",
        "Same title as its parent",
    ))?;
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'app-ffff'")?,
        "home-bbbb"
    );
    Ok(())
}

// the parent of a task is never written by hand, not even to take it away, and a number of move is no key.
#[test]
fn the_parent_of_a_task_changes_only_through_a_move() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "Prune trees", "ana"))?;
    for change in ["parent = 'home-bbbb'", "parent = NULL"] {
        refused(
            &conn,
            &format!("UPDATE task SET {change} WHERE id = 'home-cccc'"),
            ONLY_MOVES,
        );
    }
    refused(
        &conn,
        "UPDATE task SET parent = 'home-bbbb' WHERE id = 'home-aaaa'",
        ONLY_MOVES,
    );
    refused(
        &conn,
        "UPDATE task SET move = 1 WHERE id = 'home-cccc'",
        "a task changes state only through its steps or a handing over",
    );
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-cccc'")?,
        "home-aaaa"
    );
    Ok(())
}

// closing a parent that sends its children elsewhere still moves them, with the events it always wrote.
#[test]
fn closing_a_parent_still_sends_its_children_elsewhere() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-aaaa", "Prune trees", "ana"))?;
    conn.execute_batch(
        "INSERT INTO task_step (task, agent, action, result, reason, children_to) \
         VALUES ('home-aaaa', 'ana', 'close', 'abandoned', 'Moved on', 'home-bbbb')",
    )?;
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-cccc'")?,
        "home-bbbb"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE action = 'moved' AND task = 'home-cccc'"
        )?,
        "1"
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task_move")?,
        "0",
        "closing is not a move"
    );
    Ok(())
}

// a move is history: neither the row nor its events are changed or deleted.
#[test]
fn a_move_is_never_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    conn.execute_batch(&mv("home-bbbb", "ana", "home-aaaa", "Part of it"))?;
    refused(
        &conn,
        "UPDATE task_move SET reason = 'changed'",
        "a task move cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_move",
        "a task move cannot be deleted",
    );
    for action in ["moved", "child_in"] {
        refused(
            &conn,
            &format!("UPDATE event SET agent = 'bo' WHERE action = '{action}'"),
            "an event cannot be changed",
        );
        refused(
            &conn,
            &format!("DELETE FROM event WHERE action = '{action}'"),
            "an event cannot be deleted",
        );
    }
    conn.execute_batch(&park_after_move())?;
    Ok(())
}

fn park_after_move() -> String {
    format!(
        "{} ; {}",
        step("home-bbbb", "ana", "take"),
        park("home-bbbb", "ana", "Left it")
    )
}
