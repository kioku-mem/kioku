//! What the database refuses and records by itself when tasks are put in order: that a task goes after another, and
//! that the order is taken away with a reason.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use moves::{after, after_because, unorder};
use tasks::{TestResult, abandon, park, ready, refused, scalar, step, task};

const EVENTS: &str = "SELECT group_concat(agent || '|' || action || '|' || task || '|' || detail, ';') \
     FROM (SELECT * FROM event WHERE action IN ('after_added', 'after_dropped') ORDER BY id)";

// an order says that a task goes after another one and who said it, with or without a reason, and leaves an event in
// the task; the earlier task may be closed, held by another agent, or in another drawer.
#[test]
fn an_order_is_kept_with_who_said_it_and_leaves_its_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mow the meadow", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Rake the straw", "ana"))?;
    conn.execute_batch(&task("home-cccc", "Bale the grain", "ana"))?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&after_because(
        "home-cccc",
        "home-aaaa",
        "bo",
        "Needs the hay cut",
    ))?;
    conn.execute_batch(&after("home-cccc", "home-bbbb", "bo"))?;
    assert_eq!(
        scalar(&conn, EVENTS)?,
        "ana|after_added|home-bbbb|after home-aaaa;\
         bo|after_added|home-cccc|after home-aaaa | reason: Needs the hay cut;\
         bo|after_added|home-cccc|after home-bbbb"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT group_concat(task || '>' || earlier || '>' || agent, ',') FROM (SELECT * FROM task_after ORDER BY id)"
        )?,
        "home-bbbb>home-aaaa>ana,home-cccc>home-aaaa>bo,home-cccc>home-bbbb>bo"
    );
    // the earlier task closed, held by another agent, and of another drawer
    conn.execute_batch(&task("home-dddd", "Sell the harvest", "ana"))?;
    conn.execute_batch(&task("home-eeee", "A closed one", "ana"))?;
    conn.execute_batch(&abandon("home-eeee", "ana", "Not needed"))?;
    conn.execute_batch(&task("home-ffff", "Held by Bo", "bo"))?;
    conn.execute_batch(&step("home-ffff", "bo", "take"))?;
    conn.execute_batch(&task("app-gggg", "A task of the app", "ana"))?;
    for earlier in ["home-eeee", "home-ffff", "app-gggg"] {
        conn.execute_batch(&after("home-dddd", earlier, "ana"))?;
    }
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM task_after WHERE task = 'home-dddd'"
        )?,
        "3"
    );
    Ok(())
}

// an order needs a task and an earlier task that exist, an agent that exists and is not a worker, a task that is not
// the earlier one, an order that is not there already, a task that may be put in order (not a closed one, not one
// that another agent holds), and the personal drawer is not mixed with the rest.
#[test]
fn an_order_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mow the meadow", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Rake the straw", "ana"))?;
    conn.execute_batch(&task("home-cccc", "A closed one", "ana"))?;
    conn.execute_batch(&abandon("home-cccc", "ana", "Not needed"))?;
    conn.execute_batch(&task("home-dddd", "Held by Bo", "bo"))?;
    conn.execute_batch(&step("home-dddd", "bo", "take"))?;
    conn.execute_batch(&task("personal-eeee", "A private chore", "kai"))?;
    conn.execute_batch(&task("personal-ffff", "A private errand", "kai"))?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    refused(
        &conn,
        &after("home-zzzz", "home-aaaa", "ana"),
        "unknown task",
    );
    refused(
        &conn,
        &after("home-bbbb", "home-zzzz", "ana"),
        "unknown earlier task",
    );
    refused(
        &conn,
        &after("home-bbbb", "home-cccc", "nobody"),
        "unknown agent",
    );
    refused(
        &conn,
        &after("home-bbbb", "home-cccc", "wil"),
        "a worker cannot put tasks in order",
    );
    refused(
        &conn,
        &after("home-aaaa", "home-aaaa", "ana"),
        "a task cannot go after itself",
    );
    refused(
        &conn,
        &after("home-bbbb", "home-aaaa", "bo"),
        "the task already goes after that one",
    );
    refused(
        &conn,
        &after("home-cccc", "home-aaaa", "ana"),
        "a closed task is not put in order: kioku reopen",
    );
    refused(
        &conn,
        &after("home-dddd", "home-aaaa", "ana"),
        "the task is held by bo; leave a note instead",
    );
    refused(
        &conn,
        &after("personal-eeee", "home-aaaa", "kai"),
        "personal tasks are not put in order with the others",
    );
    refused(
        &conn,
        &after("home-aaaa", "personal-eeee", "kai"),
        "personal tasks are not put in order with the others",
    );
    refused(
        &conn,
        &after("personal-eeee", "personal-ffff", "bo"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "1");
    conn.execute_batch(&after("personal-eeee", "personal-ffff", "kai"))?;
    conn.execute_batch(&after("home-dddd", "home-aaaa", "bo"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "3");
    Ok(())
}

// an order that would close a circle is refused, the direct one and the long one, and the earlier tasks of an earlier
// task count.
#[test]
fn an_order_that_closes_a_circle_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Dig the trench"),
        ("home-bbbb", "Lay the pipe"),
        ("home-cccc", "Fill the gravel"),
        ("home-dddd", "Plant the lawn"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    refused(
        &conn,
        &after("home-aaaa", "home-bbbb", "ana"),
        "the order would make a cycle",
    );
    conn.execute_batch(&after("home-cccc", "home-bbbb", "ana"))?;
    conn.execute_batch(&after("home-dddd", "home-cccc", "ana"))?;
    for (task, earlier) in [
        ("home-aaaa", "home-cccc"),
        ("home-aaaa", "home-dddd"),
        ("home-bbbb", "home-dddd"),
    ] {
        refused(
            &conn,
            &after(task, earlier, "ana"),
            "the order would make a cycle",
        );
    }
    // a task that goes after two others at once, and a second way to the same task, are not circles
    conn.execute_batch(&after("home-dddd", "home-aaaa", "ana"))?;
    conn.execute_batch(&after("home-cccc", "home-aaaa", "ana"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "5");
    Ok(())
}

// taking an order away is a row with a reason: the order goes, the event says which and why, and the history keeps
// that it existed.
#[test]
fn taking_an_order_away_leaves_its_reason_in_the_history() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mow the meadow", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Rake the straw", "ana"))?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&unorder(
        "home-bbbb",
        "home-aaaa",
        "bo",
        "Not needed any more",
    ))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "0");
    assert_eq!(
        scalar(&conn, EVENTS)?,
        "ana|after_added|home-bbbb|after home-aaaa;\
         bo|after_dropped|home-bbbb|after home-aaaa | reason: Not needed any more"
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task_after_drop")?,
        "1",
        "the row that took the order away stays"
    );
    // once the order is away it can be put again, and taken away again
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&unorder("home-bbbb", "home-aaaa", "ana", "Again"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after_drop")?, "2");
    Ok(())
}

// taking an order away needs a task and an agent that exist, an agent that is not a worker, a reason, an order that
// is there, and a task that may be put in order.
#[test]
fn taking_an_order_away_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mow the meadow", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Rake the straw", "ana"))?;
    conn.execute_batch(&task("personal-cccc", "A private chore", "kai"))?;
    conn.execute_batch(&task("personal-dddd", "A private errand", "kai"))?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&after("personal-cccc", "personal-dddd", "kai"))?;
    refused(
        &conn,
        &unorder("home-zzzz", "home-aaaa", "ana", "No task"),
        "unknown task",
    );
    refused(
        &conn,
        &unorder("home-bbbb", "home-aaaa", "nobody", "Nobody"),
        "unknown agent",
    );
    refused(
        &conn,
        &unorder("home-bbbb", "home-aaaa", "wil", "A worker"),
        "a worker cannot put tasks in order",
    );
    for reason in ["", "   "] {
        refused(
            &conn,
            &unorder("home-bbbb", "home-aaaa", "ana", reason),
            "a reason is required to take an order away",
        );
    }
    refused(
        &conn,
        &unorder("home-aaaa", "home-bbbb", "ana", "Wrong way round"),
        "the task does not go after that one",
    );
    refused(
        &conn,
        &unorder("personal-cccc", "personal-dddd", "bo", "No permission"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("home-bbbb", "ana", "Left it"))?;
    refused(
        &conn,
        &unorder("home-bbbb", "home-aaaa", "bo", "Not mine"),
        "the task is held by ana; leave a note instead",
    );
    conn.execute_batch(&abandon("home-bbbb", "ana", "Dropped"))?;
    refused(
        &conn,
        &unorder("home-bbbb", "home-aaaa", "ana", "Closed"),
        "a closed task is not put in order: kioku reopen",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after_drop")?, "0");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "2");
    conn.execute_batch(&unorder("personal-cccc", "personal-dddd", "kai", "Tidy up"))?;
    Ok(())
}

// an order is history: it is never changed, an order is taken away only by the row that says why, and neither the
// rows nor the events are changed or deleted.
#[test]
fn an_order_is_taken_away_only_by_a_row_that_says_why() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Mow the meadow"),
        ("home-bbbb", "Rake the straw"),
        ("home-cccc", "Turn the stalks"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch(&after("home-cccc", "home-bbbb", "ana"))?;
    refused(
        &conn,
        "UPDATE task_after SET earlier = 'home-cccc' WHERE task = 'home-bbbb'",
        "an order cannot be changed",
    );
    refused(
        &conn,
        "UPDATE task_after SET agent = 'bo'",
        "an order cannot be changed",
    );
    for delete in [
        "DELETE FROM task_after WHERE task = 'home-bbbb'",
        "DELETE FROM task_after",
    ] {
        refused(&conn, delete, "kioku edit --drop-after");
    }
    conn.execute_batch(&unorder("home-cccc", "home-bbbb", "ana", "Not needed"))?;
    // what was taken away stays in the history; the order that is left cannot be deleted behind it
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-bbbb'",
        "kioku edit --drop-after",
    );
    // the row that took an order away is no key to delete another order, nor the same order put again
    conn.execute_batch(&after("home-cccc", "home-bbbb", "ana"))?;
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-cccc'",
        "kioku edit --drop-after",
    );
    refused(
        &conn,
        "UPDATE task_after_drop SET reason = 'changed'",
        "a dropped order cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_after_drop",
        "a dropped order cannot be deleted",
    );
    for action in ["after_added", "after_dropped"] {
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
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "2");
    Ok(())
}
