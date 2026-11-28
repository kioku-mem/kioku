//! What the database holds by itself about ideas under a move and an order: an idea and the parent of the ideas are
//! neither moved nor hung from, and they neither go after a task nor are gone after, whoever writes to the database.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide behind
//! another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use moves::{after, after_because, mv};
use tasks::{TestResult, ready, refused, scalar, task};

const NOT_MOVED: &str =
    "an idea and the parent of the ideas are not moved, and no task of work hangs from them";
const NOT_ORDERED: &str =
    "an idea and the parent of the ideas are not put in order, and no task waits for them";

/// The statement that opens a task with the idea mark `mark`.
fn marked(id: &str, title: &str, mark: i64) -> String {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by, idea) VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', 'ana', {mark})"
    )
}

/// A house with a task of work, an idea and the parent of the ideas.
fn world() -> Result<(house::Temp, rusqlite::Connection), Box<dyn std::error::Error>> {
    let (temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Dig the well", "ana"))?;
    conn.execute_batch(&marked("home-cccc", "Ideas of home", 2))?;
    conn.execute_batch(&marked("home-dddd", "A quieter fan", 1))?;
    Ok((temp, conn))
}

// an idea is not moved, and nothing of work is hung from an idea; the same for the parent of the ideas, in both
// directions, and a task of work still moves under another task of work.
#[test]
fn an_idea_and_its_parent_are_not_moved_and_nothing_hangs_from_them() -> TestResult {
    let (_temp, conn) = world()?;
    for (task, to) in [
        ("home-dddd", "home-aaaa"),
        ("home-cccc", "home-aaaa"),
        ("home-aaaa", "home-dddd"),
        ("home-aaaa", "home-cccc"),
    ] {
        refused(&conn, &mv(task, "ana", to, "Try it"), NOT_MOVED);
    }
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_move")?, "0");
    conn.execute_batch(&mv("home-aaaa", "ana", "home-bbbb", "A task of work"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_move")?, "1");
    Ok(())
}

// an idea does not go after a task and a task does not go after an idea; the same for the parent of the ideas, with
// or without a reason, and a task of work still goes after another task of work.
#[test]
fn an_idea_and_its_parent_are_not_put_in_order_and_nothing_waits_for_them() -> TestResult {
    let (_temp, conn) = world()?;
    for (task, earlier) in [
        ("home-dddd", "home-aaaa"),
        ("home-cccc", "home-aaaa"),
        ("home-aaaa", "home-dddd"),
        ("home-aaaa", "home-cccc"),
    ] {
        refused(&conn, &after(task, earlier, "ana"), NOT_ORDERED);
        refused(
            &conn,
            &after_because(task, earlier, "ana", "Try it"),
            NOT_ORDERED,
        );
    }
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "0");
    conn.execute_batch(&after("home-aaaa", "home-bbbb", "ana"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_after")?, "1");
    Ok(())
}
