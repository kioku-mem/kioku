//! What the database says about a relocation when it meets the areas and the tasks of the owner, written to without
//! going through the program: an area never changes drawer, a task that waits for the owner and is parked by the owner
//! changes drawer with its tree and stays the owner's, and a task that hangs from an area says so in its history.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/areas.rs"]
mod areas;
#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use tasks::{TestResult, child, park, ready, refused, scalar, step, task};

/// The house of `ready` with the drawer `dos`, the task `app-aaaa` with the child `app-bbbb`, and the area `app-eeee`.
fn house() -> Result<(house::Temp, Connection), Box<dyn std::error::Error>> {
    let (temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO drawer (id, name, class, path) VALUES ('dos', 'Dos', 'repo', 'projects/dos')",
    )?;
    conn.execute_batch(&task("app-aaaa", "Build the shed", "ana"))?;
    conn.execute_batch(&child("app-bbbb", "app-aaaa", "Pour the base", "ana"))?;
    conn.execute_batch(&areas::area(
        "app-eeee",
        "Everything about roofs",
        "Roofs",
        "ana",
    ))?;
    Ok((temp, conn))
}

/// The task of the owner `app-oooo`, opened the way the program opens it: parked, held by the owner of the house.
fn owner_task(conn: &Connection) -> TestResult {
    conn.execute_batch(
        "INSERT INTO task (id, drawer, title, why, created_by, for_owner, state, holder) VALUES ('app-oooo', 'app', 'Sign the permit', 'Because it is needed', 'ana', 1, 'parked', 'pat');
         INSERT INTO task_note (task, author, text, parking) VALUES ('app-oooo', 'ana', 'waiting for the owner', 1)",
    )?;
    Ok(())
}

fn relocation(task: &str, agent: &str, to: &str) -> String {
    format!("INSERT INTO relocation (task, agent, to_drawer) VALUES ('{task}', '{agent}', '{to}')")
}

fn row(relocation: i64, kind: &str, item: &str, from: &str, to: &str) -> String {
    format!(
        "INSERT INTO relocation_row (relocation, kind, item, from_drawer, to_drawer) VALUES ({relocation}, '{kind}', '{item}', '{from}', '{to}')"
    )
}

// an area is not the root of a relocation, and nothing was written by the attempt.
#[test]
fn an_area_is_not_the_root_of_a_relocation() -> TestResult {
    let (_temp, conn) = house()?;
    refused(
        &conn,
        &relocation("app-eeee", "pat", "dos"),
        "an area is not relocated",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation")?, "0");
    assert_eq!(
        scalar(&conn, "SELECT drawer FROM task WHERE id = 'app-eeee'")?,
        "app"
    );
    Ok(())
}

// an area is not a row of a relocation either, whichever relocation the row is added to.
#[test]
fn an_area_is_not_a_row_of_a_relocation() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    refused(
        &conn,
        &row(1, "task", "app-eeee", "app", "dos"),
        "an area is not relocated",
    );
    conn.execute_batch(&row(1, "task", "app-aaaa", "app", "dos"))?;
    assert_eq!(
        scalar(&conn, "SELECT drawer FROM task WHERE id = 'app-eeee'")?,
        "app"
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM relocation_row")?, "1");
    Ok(())
}

// a task of the owner that the owner holds parked is relocated with its tree, and stays the owner's: the mark, the
// state and the holder are the ones it had.
#[test]
fn a_task_of_the_owner_parked_by_the_owner_is_relocated_and_stays_the_owners() -> TestResult {
    let (_temp, conn) = house()?;
    owner_task(&conn)?;
    conn.execute_batch(&child("app-pppp", "app-oooo", "Fetch the stamp", "ana"))?;
    conn.execute_batch(&relocation("app-oooo", "pat", "dos"))?;
    conn.execute_batch(&row(1, "task", "app-oooo", "app", "dos"))?;
    conn.execute_batch(&row(1, "task", "app-pppp", "app", "dos"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT drawer || ' ' || for_owner || ' ' || state || ' ' || holder FROM task WHERE id = 'app-oooo'"
        )?,
        "dos 1 parked pat"
    );
    assert_eq!(
        scalar(&conn, "SELECT drawer FROM task WHERE id = 'app-pppp'")?,
        "dos"
    );
    Ok(())
}

// the exception is for the task of the owner only: a parked task that another agent holds is still refused, and so is
// a task of the owner that the owner took (it is in progress).
#[test]
fn only_the_owners_own_parked_task_is_free_to_relocate() -> TestResult {
    let (_temp, conn) = house()?;
    owner_task(&conn)?;
    conn.execute_batch(&step("app-aaaa", "ana", "take"))?;
    conn.execute_batch(&park("app-aaaa", "ana", "Waiting for wood"))?;
    conn.execute_batch(&relocation("app-aaaa", "pat", "dos"))?;
    refused(
        &conn,
        &row(1, "task", "app-aaaa", "app", "dos"),
        "held by ana",
    );
    conn.execute_batch(&step("app-oooo", "pat", "take"))?;
    conn.execute_batch(&relocation("app-oooo", "pat", "dos"))?;
    refused(
        &conn,
        &row(2, "task", "app-oooo", "app", "dos"),
        "held by pat",
    );
    Ok(())
}

// a task that hangs from an area says so in its history when it is relocated; one that hangs from a task does not.
#[test]
fn a_relocation_says_that_the_task_hangs_from_an_area() -> TestResult {
    let (_temp, conn) = house()?;
    conn.execute_batch(&child("app-ffff", "app-eeee", "Mend the tiles", "ana"))?;
    conn.execute_batch(&relocation("app-ffff", "pat", "dos"))?;
    conn.execute_batch(&relocation("app-bbbb", "pat", "dos"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE action = 'relocated' AND task = 'app-ffff'"
        )?,
        "from app to dos | relocation #1 | hangs from area app-eeee"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE action = 'relocated' AND task = 'app-bbbb'"
        )?,
        "from app to dos | relocation #2"
    );
    Ok(())
}
