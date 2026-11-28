//! The number of a move is the only key to the parent of a task, and each part of that key is checked on its own: that
//! the move is the newest, that it is of this task, that it leads to the parent the task is given, and that the key
//! changes nothing else of the task.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use moves::mv;
use tasks::{TestResult, park, ready, refused, scalar, step, task};

const ONLY_MOVES: &str = "only through kioku move";
const ONLY_STEPS: &str = "a task changes state only through its steps or a handing over";

// an old move of the same task is no key, even to the parent it led to.
#[test]
fn an_old_move_of_the_task_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Orchard"),
        ("home-bbbb", "Barn"),
        ("home-cccc", "Cellar"),
        ("home-dddd", "Prune trees"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&mv("home-dddd", "ana", "home-aaaa", "First"))?;
    conn.execute_batch(&mv("home-dddd", "ana", "home-bbbb", "Second"))?;
    refused(
        &conn,
        "UPDATE task SET parent = 'home-aaaa', move = (SELECT min(id) FROM task_move) WHERE id = 'home-dddd'",
        ONLY_MOVES,
    );
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-dddd'")?,
        "home-bbbb"
    );
    Ok(())
}

// the newest move of another task is no key, even to the parent that the change asks for.
#[test]
fn the_move_of_another_task_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Orchard"),
        ("home-bbbb", "Barn"),
        ("home-cccc", "Prune trees"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&mv("home-bbbb", "ana", "home-aaaa", "The barn"))?;
    refused(
        &conn,
        "UPDATE task SET parent = 'home-aaaa', move = (SELECT max(id) FROM task_move) WHERE id = 'home-cccc'",
        ONLY_MOVES,
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT coalesce(parent, '-') FROM task WHERE id = 'home-cccc'"
        )?,
        "-"
    );
    Ok(())
}

// the newest move of the task leads to its parent and to no other.
#[test]
fn a_move_is_no_key_to_another_parent() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Orchard"),
        ("home-bbbb", "Barn"),
        ("home-cccc", "Prune trees"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&mv("home-cccc", "ana", "home-aaaa", "The orchard"))?;
    refused(
        &conn,
        "UPDATE task SET parent = 'home-bbbb', move = (SELECT max(id) FROM task_move) WHERE id = 'home-cccc'",
        ONLY_MOVES,
    );
    refused(
        &conn,
        "UPDATE task SET parent = NULL, move = (SELECT max(id) FROM task_move) WHERE id = 'home-cccc'",
        ONLY_MOVES,
    );
    Ok(())
}

// a move that was applied is no key to change something else along with the parent: the rule that applies the move
// is taken out of the house of this test so that the number can be forged with one more change.
#[test]
fn a_move_changes_the_parent_and_nothing_else() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Prune trees", "ana"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("home-bbbb", "ana", "Left it"))?;
    conn.execute_batch("DROP TRIGGER task_move_applies")?;
    conn.execute_batch(&mv("home-bbbb", "ana", "home-aaaa", "Under the orchard"))?;
    let moved = "UPDATE task SET parent = 'home-aaaa', move = (SELECT max(id) FROM task_move)";
    for more in [
        "holder = 'bo'",
        "state = 'active'",
        "note_floor = 99",
        "result = 'done'",
        "close_reason = 'Forged'",
        "proof = 'commit abc1234'",
        "step = (SELECT max(id) FROM task_step) + 1",
        "handoff = 1",
    ] {
        refused(
            &conn,
            &format!("{moved}, {more} WHERE id = 'home-bbbb'"),
            ONLY_STEPS,
        );
    }
    refused(
        &conn,
        "UPDATE task SET move = (SELECT max(id) FROM task_move) WHERE id = 'home-aaaa'",
        ONLY_STEPS,
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT coalesce(parent, '-') FROM task WHERE id = 'home-bbbb'"
        )?,
        "-"
    );
    conn.execute_batch(&format!("{moved} WHERE id = 'home-bbbb'"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT parent || ' ' || state || ' ' || holder FROM task WHERE id = 'home-bbbb'"
        )?,
        "home-aaaa parked ana"
    );
    Ok(())
}

// a task with no move at all gives no key either: the newest move does not exist.
#[test]
fn without_any_move_a_number_of_move_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Orchard", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Barn", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET parent = 'home-aaaa', move = 1 WHERE id = 'home-bbbb'",
        ONLY_MOVES,
    );
    Ok(())
}
