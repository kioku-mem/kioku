//! The refusals of the database that a hand-written statement meets say what to do instead, and keep the words they
//! had. The rules that were created again to say it still answer in the order they answered before.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use tasks::{TestResult, park, ready, refused, step, task};

const STATE: &str = "a task changes state only through its steps or a handing over";

fn remember(conn: &Connection, title: &str) -> TestResult {
    conn.execute_batch(&format!(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('home', 'lesson', '{title}', 'a body of {title}', 'ana')"
    ))?;
    Ok(())
}

fn replace(old: i64, new: i64, agent: &str) -> String {
    format!(
        "INSERT INTO supersession (old, new, agent, reason) VALUES ({old}, {new}, '{agent}', 'by hand')"
    )
}

// parking a task that nobody has taken, or that is parked already, says that it is taken first and with which
// command; the rule that asks for a note still answers before it when both are broken.
#[test]
fn parking_what_is_not_active_names_taking_it_first() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    let why = "only an active task can be parked";
    refused(&conn, &park("home-aaaa", "ana", "later"), why);
    refused(
        &conn,
        &park("home-aaaa", "ana", "later"),
        "kioku take home-aaaa",
    );
    refused(
        &conn,
        &step("home-aaaa", "ana", "park"),
        "a parking note is required",
    );
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&park("home-aaaa", "ana", "later"))?;
    refused(&conn, &park("home-aaaa", "ana", "again"), why);
    refused(
        &conn,
        &park("home-aaaa", "ana", "again"),
        "kioku take home-aaaa",
    );
    Ok(())
}

// changing by hand who holds a task names the command that hands it to another agent; changing its state names the
// commands that move it; both words of the old message stay.
#[test]
fn changing_the_holder_or_the_state_by_hand_names_the_commands() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    let holder = "UPDATE task SET holder = 'bo' WHERE id = 'home-aaaa'";
    refused(&conn, holder, STATE);
    refused(
        &conn,
        holder,
        "kioku edit home-aaaa --for <agent> --reason <why>",
    );
    let state = "UPDATE task SET state = 'closed' WHERE id = 'home-aaaa'";
    refused(&conn, state, STATE);
    for command in ["kioku take", "kioku park", "kioku close", "kioku reopen"] {
        refused(&conn, state, command);
    }
    let both = "UPDATE task SET state = 'parked', holder = 'bo' WHERE id = 'home-aaaa'";
    refused(&conn, both, "kioku edit home-aaaa --for");
    refused(&conn, both, "kioku reopen");
    // each message says only what it needs: the state does not send to a handing over and the holder does not send to
    // the steps
    let outcome = conn.execute_batch(state).err().map(|e| e.to_string());
    assert!(
        outcome.is_some_and(|text| !text.contains("kioku edit")),
        "the state message sends to a handing over"
    );
    let outcome = conn.execute_batch(holder).err().map(|e| e.to_string());
    assert!(
        outcome.is_some_and(|text| !text.contains("kioku take")),
        "the holder message sends to the steps"
    );
    Ok(())
}

// the rules on a task that were created after the one of the state answer before it, as they did before it was
// created again: the parent, the idea mark, the done-when, the memory and the stuck mark.
#[test]
fn the_rules_created_after_the_state_still_answer_before_it() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Buy the tiles", "ana"))?;
    for (set, message) in [
        (
            "parent = 'home-bbbb'",
            "a task changes its parent only through kioku move",
        ),
        ("idea = 1", "the idea mark of a task cannot change"),
        (
            "done_when = 'It rains no more'",
            "a task changes its done-when only through kioku edit",
        ),
        (
            "decision = 1",
            "a task changes the memory it comes from only through kioku edit",
        ),
        (
            "stuck = 'A ladder'",
            "a task is marked stuck or cleared only through kioku stuck",
        ),
    ] {
        refused(
            &conn,
            &format!("UPDATE task SET state = 'closed', {set} WHERE id = 'home-aaaa'"),
            message,
        );
    }
    Ok(())
}

// replacing a memory that was replaced already names the memory that replaced it and the command that replaces that
// one; a memory that is archived has no such memory and the message says only what it said.
#[test]
fn replacing_what_was_replaced_names_the_memory_that_replaced_it() -> TestResult {
    let (_temp, conn) = ready()?;
    remember(&conn, "second")?;
    remember(&conn, "third")?;
    conn.execute_batch(&replace(1, 2, "ana"))?;
    let again = replace(1, 3, "ana");
    refused(&conn, &again, "only a current memory can be superseded");
    refused(&conn, &again, "memory #1 was superseded by #2");
    refused(
        &conn,
        &again,
        "kioku supersede 2 --reason <why> <title> <body>",
    );
    conn.execute_batch("DROP TRIGGER memory_keep")?;
    conn.execute_batch("UPDATE memory SET state = 'archived' WHERE id = 3")?;
    let archived = replace(3, 2, "ana");
    refused(&conn, &archived, "only a current memory can be superseded");
    let outcome = conn.execute_batch(&archived).err().map(|e| e.to_string());
    assert!(
        outcome.is_some_and(|text| !text.contains("kioku supersede")),
        "an archived memory has no memory that replaced it"
    );
    Ok(())
}

// the rules on a replacement that were created after the one of the current memory answer before it: the worker,
// the date and the cycle, as before.
#[test]
fn the_rules_created_after_the_current_one_still_answer_before_it() -> TestResult {
    let (_temp, conn) = ready()?;
    remember(&conn, "second")?;
    remember(&conn, "third")?;
    conn.execute_batch(&replace(1, 2, "ana"))?;
    conn.execute_batch(&replace(2, 3, "ana"))?;
    refused(
        &conn,
        &replace(2, 4, "wil"),
        "a worker cannot replace a memory",
    );
    refused(
        &conn,
        "INSERT INTO supersession (old, new, agent, reason, at) VALUES (2, 1, 'ana', 'by hand', '2020-01-01T00:00:00.000Z')",
        "the date of a supersession is set by the database",
    );
    refused(
        &conn,
        &replace(2, 1, "ana"),
        "a supersession cannot make a cycle",
    );
    Ok(())
}

// changing or deleting a memory by hand names the command that replaces it, and deleting a task names the command that
// closes it; the rule that guards the task of a memory still answers before the one that keeps a memory whole.
#[test]
fn changing_or_deleting_by_hand_names_the_command_that_does_it() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    let change = "UPDATE memory SET body = 'other' WHERE id = 1";
    refused(&conn, change, "a memory cannot be changed");
    refused(&conn, change, "kioku supersede <number> --reason <why>");
    let delete = "DELETE FROM memory WHERE id = 1";
    refused(&conn, delete, "a memory cannot be deleted");
    refused(&conn, delete, "kioku supersede <number> --reason <why>");
    let close = "DELETE FROM task WHERE id = 'home-aaaa'";
    refused(&conn, close, "a task cannot be deleted");
    refused(
        &conn,
        close,
        "kioku close <task> --abandoned --reason <why>",
    );
    refused(
        &conn,
        "UPDATE memory SET body = 'other', task = 'home-aaaa' WHERE id = 1",
        "the task of a memory cannot change",
    );
    Ok(())
}
