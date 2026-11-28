//! What the database refuses and records by itself when a task is handed over to another agent.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, abandon, hand, park, ready, refused, scalar, state, step, task};

const ONLY_STEPS: &str = "a task changes state only through its steps or a handing over";

// handing over a task that nobody holds, that is in progress or that is parked leaves it parked for the receiver,
// with a parking note that says from whom and why, and one event; nothing else about the task changes.
#[test]
fn a_handing_over_parks_the_task_for_the_receiver_with_its_note_and_its_event() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked bo");
    let event = scalar(
        &conn,
        "SELECT agent || '|' || action || '|' || detail FROM event WHERE action = 'handed'",
    )?;
    assert_eq!(
        event,
        "ana|handed|from nobody to bo | reason: Bo knows wells"
    );
    let note = scalar(
        &conn,
        "SELECT author || '|' || parking || '|' || text FROM task_note WHERE task = 'home-aaaa'",
    )?;
    assert_eq!(note, "ana|1|handed from nobody to bo: Bo knows wells");
    // a handing over writes no parked event: the handed one says it all
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM event WHERE action = 'parked'")?,
        "0"
    );
    // the one who holds it in progress hands it over, and so does anybody else who may write in the drawer
    conn.execute_batch(&step("home-aaaa", "bo", "take"))?;
    conn.execute_batch(&hand("home-aaaa", "bo", "ana", "Ana digs faster"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked ana");
    conn.execute_batch(&hand("home-aaaa", "bo", "bo", "Ana is away"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked bo");
    let events = scalar(
        &conn,
        "SELECT group_concat(detail, ';') FROM (SELECT detail FROM event WHERE action = 'handed' ORDER BY id)",
    )?;
    assert_eq!(
        events,
        "from nobody to bo | reason: Bo knows wells;from bo to ana | reason: Ana digs faster;from ana to bo | reason: Ana is away"
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task")?, "1");
    Ok(())
}

// a handing over needs a task that is not closed, an agent that hands it over who exists, is not a worker and may
// write in the drawer, a reason, and a receiver that exists, is not a worker, may write in the drawer and does not
// hold the task already.
#[test]
fn a_handing_over_that_breaks_a_rule_is_refused() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO agent (name, kind, personal) VALUES ('tia', 'agent', 0);
         INSERT INTO agent_drawer (agent, drawer) VALUES ('tia', 'app');",
    )?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Fell the oak", "ana"))?;
    conn.execute_batch(&task("personal-cccc", "A private chore", "kai"))?;
    refused(&conn, &hand("home-zzzz", "ana", "bo", "x"), "unknown task");
    refused(
        &conn,
        &hand("home-aaaa", "nobody", "bo", "x"),
        "unknown agent",
    );
    refused(
        &conn,
        &hand("home-aaaa", "wil", "bo", "x"),
        "a worker cannot hand over a task",
    );
    refused(
        &conn,
        &hand("personal-cccc", "bo", "kai", "x"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    for reason in ["", "  "] {
        refused(
            &conn,
            &hand("home-aaaa", "ana", "bo", reason),
            "a reason is required to hand over a task",
        );
    }
    refused(
        &conn,
        &hand("home-aaaa", "ana", "nobody", "x"),
        "the receiver is not an agent",
    );
    refused(
        &conn,
        &hand("home-aaaa", "ana", "wil", "x"),
        "a task is not handed to a worker",
    );
    refused(
        &conn,
        &hand("personal-cccc", "kai", "bo", "x"),
        "the receiver may not write in the personal drawer",
    );
    refused(
        &conn,
        &hand("home-aaaa", "ana", "tia", "x"),
        "the receiver is tied to other drawers",
    );
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    refused(
        &conn,
        &hand("home-aaaa", "ana", "bo", "Again"),
        "the receiver already holds the task",
    );
    conn.execute_batch(&abandon("home-bbbb", "ana", "Healthy"))?;
    refused(
        &conn,
        &hand("home-bbbb", "ana", "bo", "Closed"),
        "kioku reopen",
    );
    // giving a task to the owner needs his phrase: a decision of the task, the newest memory, linked to the change
    conn.execute_batch(
        "INSERT INTO memory (drawer, task, kind, title, body, owner) VALUES ('personal', 'personal-cccc', 'decision', 'Take it', 'The owner takes it', 'kai');
         INSERT INTO owner_phrase (task, agent, memory) VALUES ('personal-cccc', 'kai', (SELECT max(id) FROM memory))",
    )?;
    conn.execute_batch(&hand("personal-cccc", "kai", "pat", "The owner takes over"))?;
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_handoff")?, "2");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_note")?, "2");
    Ok(())
}

// who holds a task and its state are not written by hand, and a number of handing over is no key unless it is the
// newest, of this task, to the agent that holds the task afterwards, and leaves it parked.
#[test]
fn nobody_changes_who_holds_a_task_by_hand() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Fell the oak", "ana"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    for sql in [
        "UPDATE task SET holder = 'bo' WHERE id = 'home-aaaa'",
        "UPDATE task SET state = 'parked', holder = 'bo' WHERE id = 'home-aaaa'",
        "UPDATE task SET state = 'active', holder = 'bo' WHERE id = 'home-aaaa'",
        "UPDATE task SET holder = 'bo' WHERE id = 'home-bbbb'",
        "UPDATE task SET state = 'parked', holder = 'bo' WHERE id = 'home-bbbb'",
    ] {
        refused(&conn, sql, ONLY_STEPS);
    }
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    // the number of a handing over of another task is no key, nor is a number that was already applied
    refused(
        &conn,
        "UPDATE task SET state = 'parked', holder = 'bo', handoff = (SELECT max(id) FROM task_handoff) WHERE id = 'home-bbbb'",
        ONLY_STEPS,
    );
    refused(
        &conn,
        "UPDATE task SET handoff = (SELECT max(id) FROM task_handoff) WHERE id = 'home-bbbb'",
        ONLY_STEPS,
    );
    refused(
        &conn,
        "UPDATE task SET holder = 'ana' WHERE id = 'home-aaaa'",
        ONLY_STEPS,
    );
    assert_eq!(state(&conn, "home-aaaa")?, "parked bo");
    assert_eq!(state(&conn, "home-bbbb")?, "active ana");
    Ok(())
}

// the handing over that leaves the task in progress, to somebody else than the receiver, or with another change
// mixed in is refused even with the right number; with its own state and receiver it passes. The rule that applies
// the handing over is taken out of the house of this test so that the number can be forged.
#[test]
fn a_handing_over_cannot_leave_the_task_in_progress() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Fell the oak", "ana"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch("DROP TRIGGER task_handoff_applies")?;
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    let mark = "handoff = (SELECT max(id) FROM task_handoff)";
    refused(
        &conn,
        &format!("UPDATE task SET state = 'active', holder = 'bo', {mark} WHERE id = 'home-aaaa'"),
        ONLY_STEPS,
    );
    refused(
        &conn,
        &format!("UPDATE task SET state = 'parked', holder = 'ana', {mark} WHERE id = 'home-aaaa'"),
        ONLY_STEPS,
    );
    refused(
        &conn,
        &format!(
            "UPDATE task SET state = 'parked', holder = 'bo', note_floor = 3, {mark} WHERE id = 'home-aaaa'"
        ),
        ONLY_STEPS,
    );
    refused(
        &conn,
        &format!(
            "UPDATE task SET state = 'parked', holder = 'bo', parent = 'home-bbbb', {mark} WHERE id = 'home-aaaa'"
        ),
        "a task changes its parent only through kioku move",
    );
    for change in [
        "result = 'done'",
        "close_reason = 'x'",
        "proof = 'commit abc1234'",
        "step = (SELECT max(id) FROM task_step)",
    ] {
        refused(
            &conn,
            &format!(
                "UPDATE task SET state = 'parked', holder = 'bo', {change}, {mark} WHERE id = 'home-aaaa'"
            ),
            ONLY_STEPS,
        );
    }
    conn.execute_batch(&format!(
        "UPDATE task SET state = 'parked', holder = 'bo', {mark} WHERE id = 'home-aaaa'"
    ))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked bo");
    Ok(())
}

// the agent that receives a task does not get a second one in progress: the task comes parked, and the one in
// progress stays as it was.
#[test]
fn the_receiver_does_not_get_two_in_progress() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Fell the oak", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "bo", "take"))?;
    conn.execute_batch(&hand("home-bbbb", "ana", "bo", "Yours now"))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM task WHERE holder = 'bo' AND state = 'active'"
        )?,
        "1"
    );
    assert_eq!(state(&conn, "home-aaaa")?, "active bo");
    assert_eq!(state(&conn, "home-bbbb")?, "parked bo");
    Ok(())
}

// a parking note comes only from a step that parks or from the handing over that parks; a note of a handing over
// is written by the agent that hands the task over and belongs to its task; a loose note has neither.
#[test]
fn a_parking_note_comes_from_a_step_or_a_handing_over() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Fell the oak", "ana"))?;
    conn.execute_batch("DROP TRIGGER task_handoff_applies")?;
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    let note = |task: &str, author: &str, parking: u8, handoff: &str, step: &str| {
        format!(
            "INSERT INTO task_note (task, author, text, parking, handoff, step) VALUES ('{task}', '{author}', 'x', {parking}, {handoff}, {step})"
        )
    };
    let newest = "(SELECT max(id) FROM task_handoff)";
    let said = "a parking note comes only from parking the task or handing it over, and a loose note has neither";
    refused(&conn, &note("home-aaaa", "ana", 0, newest, "NULL"), said);
    refused(&conn, &note("home-aaaa", "bo", 1, newest, "NULL"), said);
    refused(&conn, &note("home-bbbb", "ana", 1, newest, "NULL"), said);
    refused(&conn, &note("home-aaaa", "ana", 1, "NULL", "NULL"), said);
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    refused(
        &conn,
        &note(
            "home-aaaa",
            "ana",
            1,
            newest,
            "(SELECT max(id) FROM task_step)",
        ),
        said,
    );
    conn.execute_batch(&park("home-bbbb", "ana", "Left it"))?;
    conn.execute_batch(&note("home-aaaa", "ana", 1, newest, "NULL"))?;
    Ok(())
}

// a handing over is never changed or deleted.
#[test]
fn a_handing_over_is_never_changed_or_deleted() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    refused(
        &conn,
        "UPDATE task_handoff SET reason = 'changed'",
        "a handing over cannot be changed",
    );
    refused(
        &conn,
        "DELETE FROM task_handoff",
        "a handing over cannot be deleted",
    );
    refused(
        &conn,
        "DELETE FROM event WHERE action = 'handed'",
        "an event cannot be deleted",
    );
    Ok(())
}
