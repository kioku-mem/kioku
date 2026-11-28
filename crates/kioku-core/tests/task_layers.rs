//! Rules that overlap are tested one at a time: the parent of a task is guarded by two rules (the one of the state
//! and the one of moves), and some refusals have a second rule behind them. Each test takes away the rule that would
//! refuse in its place, so that the rule under test is the only one left to refuse, and checks its own message.

#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use moves::{after, after_because, mv, unorder};
use tasks::{TestResult, abandon, child, ready, refused, scalar, task};

const ONLY_MOVES: &str = "only through kioku move";
const ONLY_STEPS: &str = "a task changes state only through its steps or a handing over";

/// The forged updates of a parent, each of which the rule left standing must refuse with `message`. `drop` is the rule
/// that is taken away first. With `key_only`, the forgery that changes the key and leaves the parent as it is is made
/// too: that one is the work of the rule of the state alone.
fn forged_parents(drop: &str, message: &str, key_only: bool) -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Orchard"),
        ("home-bbbb", "Barn"),
        ("home-cccc", "Cellar"),
        ("home-dddd", "Prune trees"),
        ("home-eeee", "Weed the beds"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&format!("DROP TRIGGER {drop}"))?;
    conn.execute_batch(&mv("home-dddd", "ana", "home-aaaa", "First"))?;
    conn.execute_batch(&mv("home-dddd", "ana", "home-bbbb", "Second"))?;
    // the first move is no key any more
    refused(
        &conn,
        "UPDATE task SET parent = 'home-aaaa', move = (SELECT min(id) FROM task_move) WHERE id = 'home-dddd'",
        message,
    );
    // the newest move of another task is no key
    conn.execute_batch(&mv("home-eeee", "ana", "home-aaaa", "The beds"))?;
    // from here on a move is written and not applied, to the parent its task already has, so that its number can be
    // tried as a key
    conn.execute_batch("DROP TRIGGER task_move_changes_the_parent")?;
    conn.execute_batch("DROP TRIGGER task_move_applies")?;
    conn.execute_batch(&mv("home-eeee", "ana", "home-aaaa", "Again"))?;
    refused(
        &conn,
        "UPDATE task SET parent = 'home-aaaa', move = (SELECT max(id) FROM task_move) WHERE id = 'home-dddd'",
        message,
    );
    // the key leads to its parent and to no other
    refused(
        &conn,
        "UPDATE task SET parent = 'home-cccc', move = (SELECT max(id) FROM task_move) WHERE id = 'home-eeee'",
        message,
    );
    if key_only {
        // the number alone, with the parent as it is, is no change that the state may let by
        refused(
            &conn,
            "UPDATE task SET move = (SELECT max(id) FROM task_move) WHERE id = 'home-eeee'",
            message,
        );
    }
    Ok(())
}

// the rule of the state alone refuses a parent that changes with a key that is not the newest move of the task to
// that parent.
#[test]
fn the_rule_of_the_state_alone_guards_the_parent() -> TestResult {
    forged_parents("task_parent_by_moves", ONLY_STEPS, true)
}

// the rule of moves alone refuses the same forgeries, and says the way.
#[test]
fn the_rule_of_moves_alone_guards_the_parent() -> TestResult {
    forged_parents("task_state_by_steps", ONLY_MOVES, false)
}

/// A task that hung from a parent by a move, whose parent was closed and sent it elsewhere: the number of its move is
/// still the newest one, and it is no key to go back.
fn replay(drop: &str, message: &str) -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [("home-aaaa", "Orchard"), ("home-gggg", "Gate")] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&task("home-ffff", "Fix the roof", "ana"))?;
    conn.execute_batch(&format!("DROP TRIGGER {drop}"))?;
    conn.execute_batch(&mv("home-ffff", "ana", "home-aaaa", "Under the orchard"))?;
    conn.execute_batch(
        "INSERT INTO task_step (task, agent, action, result, reason, children_to) \
         VALUES ('home-aaaa', 'ana', 'close', 'abandoned', 'Moved on', 'home-gggg')",
    )?;
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-ffff'")?,
        "home-gggg"
    );
    refused(
        &conn,
        "UPDATE task SET parent = 'home-aaaa' WHERE id = 'home-ffff'",
        message,
    );
    Ok(())
}

// a number of move that was already used is no key to go back to the parent it led to, whichever rule is left.
#[test]
fn a_used_move_is_no_key_to_go_back() -> TestResult {
    replay("task_parent_by_moves", ONLY_STEPS)?;
    replay("task_state_by_steps", ONLY_MOVES)
}

// a closed task is not moved nor put in order, by the agent that closed it or by another one, and the message says
// closed, not who holds it nor which other task is alive.
#[test]
fn a_closed_task_is_refused_as_closed_whoever_asks() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Prune trees", "ana"))?;
    conn.execute_batch(&task("home-cccc", "Cellar", "ana"))?;
    conn.execute_batch(&abandon("home-bbbb", "ana", "Not needed"))?;
    conn.execute_batch(&child("home-dddd", "home-aaaa", "Prune trees", "ana"))?;
    for agent in ["ana", "bo"] {
        refused(
            &conn,
            &mv("home-bbbb", agent, "home-aaaa", "Back"),
            "a closed task is not moved",
        );
        refused(
            &conn,
            &after("home-bbbb", "home-cccc", agent),
            "a closed task is not put in order",
        );
    }
    conn.execute_batch(&after("home-dddd", "home-cccc", "ana"))?;
    conn.execute_batch(&abandon("home-dddd", "ana", "Gone"))?;
    refused(
        &conn,
        &unorder("home-dddd", "home-cccc", "bo", "Not needed"),
        "a closed task is not put in order",
    );
    Ok(())
}

// an order put with a reason leaves an event with a reason: it is not the event that lets it leave the table, and
// neither is the event that takes away another order of the same earlier task.
#[test]
fn an_order_does_not_leave_the_table_by_hand_after_any_event() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Mow the meadow"),
        ("home-bbbb", "Rake the straw"),
        ("home-cccc", "Bale the grain"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&after_because(
        "home-bbbb",
        "home-aaaa",
        "ana",
        "Needs the hay cut",
    ))?;
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-bbbb' AND earlier = 'home-aaaa'",
        "an order is taken away only with kioku edit --drop-after",
    );
    conn.execute_batch(&after("home-cccc", "home-aaaa", "ana"))?;
    conn.execute_batch(&unorder("home-cccc", "home-aaaa", "ana", "Not needed"))?;
    refused(
        &conn,
        "DELETE FROM task_after WHERE task = 'home-bbbb' AND earlier = 'home-aaaa'",
        "an order is taken away only with kioku edit --drop-after",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "1");
    Ok(())
}

// the order to take away is the one of this task: another task that goes after the same earlier task does not count.
#[test]
fn an_order_is_taken_away_from_the_task_that_has_it() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Mow the meadow"),
        ("home-bbbb", "Rake the straw"),
        ("home-cccc", "Bale the grain"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    refused(
        &conn,
        &unorder("home-cccc", "home-aaaa", "ana", "Not mine"),
        "the task does not go after that one",
    );
    Ok(())
}

// the table says an order once and keeps a date and a reason that are well made, even when the rules that check them
// before are not there.
#[test]
fn the_tables_of_moves_and_orders_check_themselves() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mow the meadow", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Rake the straw", "ana"))?;
    conn.execute_batch(&task("home-cccc", "Bale the grain", "ana"))?;
    conn.execute_batch(&after("home-bbbb", "home-aaaa", "ana"))?;
    conn.execute_batch("DROP TRIGGER task_after_not_twice")?;
    refused(
        &conn,
        &after("home-bbbb", "home-aaaa", "bo"),
        "UNIQUE constraint failed: task_after.task, task_after.earlier",
    );
    refused(
        &conn,
        "INSERT INTO task_after (task, earlier, agent, at) VALUES ('home-cccc', 'home-aaaa', 'ana', 'yesterday')",
        "task_after_date_has_a_form",
    );
    refused(
        &conn,
        "INSERT INTO task_after (task, earlier, agent, reason) VALUES ('home-cccc', 'home-aaaa', 'ana', '  ')",
        "task_after_reason_is_given",
    );
    refused(
        &conn,
        "INSERT INTO task_move (task, agent, to_parent, reason, at) VALUES ('home-bbbb', 'ana', 'home-aaaa', 'x', 'yesterday')",
        "task_move_date_has_a_form",
    );
    refused(
        &conn,
        "INSERT INTO task_after_drop (task, earlier, agent, reason, at) VALUES ('home-bbbb', 'home-aaaa', 'ana', 'x', 'yesterday')",
        "task_after_drop_date_has_a_form",
    );
    Ok(())
}
