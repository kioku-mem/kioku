//! What the database keeps about the session of a take, whoever writes in it: the form of a session, one active task
//! for each agent, drawer and session (a take with no session counts as one more session), and a take of an active
//! task from another session, which passes it on and leaves one event.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, park, ready, refused, scalar, state, task};

/// The statement of a take from a session; a session that is not given is a take with no session.
fn take(task: &str, agent: &str, session: Option<&str>) -> String {
    let session = session.map_or_else(|| "NULL".to_owned(), |name| format!("'{name}'"));
    format!(
        "INSERT INTO task_step (task, agent, action, session) VALUES ('{task}', '{agent}', 'take', {session})"
    )
}

// a session is 1 to 128 letters, digits, - and _, and the database says so for anything else.
#[test]
fn the_session_of_a_step_has_a_form() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the gate", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    let long = "x".repeat(129);
    for bad in [
        "''".to_owned(),
        "'with space'".to_owned(),
        "'a/b'".to_owned(),
        "'..'".to_owned(),
        "'caf' || char(233)".to_owned(),
        "'a' || char(10) || 'b'".to_owned(),
        format!("'{long}'"),
    ] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task_step (task, agent, action, session) VALUES ('home-aaaa', 'ana', 'take', {bad})"
            ),
            "a session is 1 to 128 letters, digits, - and _",
        );
    }
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    let widest = "x".repeat(128);
    conn.execute_batch(&take("home-aaaa", "ana", Some(&widest)))?;
    conn.execute_batch(&take("home-bbbb", "ana", Some("a-B_9")))?;
    assert_eq!(state(&conn, "home-bbbb")?, "active ana");
    let kept = scalar(
        &conn,
        "SELECT session FROM task_step WHERE task = 'home-bbbb'",
    )?;
    assert_eq!(kept, "a-B_9");
    Ok(())
}

// one active task for each agent, drawer and session: the same session is stopped with the message of the rule, other
// sessions, other drawers and other agents are not, and a take with no session is one more session of its own.
#[test]
fn one_active_task_for_each_agent_drawer_and_session() -> TestResult {
    let (_temp, conn) = ready()?;
    for (id, title) in [
        ("home-aaaa", "Mend the gate"),
        ("home-bbbb", "Paint the shed"),
        ("home-cccc", "Dig the well"),
        ("home-dddd", "Bake the bread"),
        ("app-eeee", "Keep the bees"),
        ("home-ffff", "Fell the oak"),
    ] {
        conn.execute_batch(&task(id, title, "ana"))?;
    }
    conn.execute_batch(&take("home-aaaa", "ana", Some("s1")))?;
    refused(
        &conn,
        &take("home-bbbb", "ana", Some("s1")),
        "the agent already holds an active task in this drawer: home-aaaa",
    );
    conn.execute_batch(&take("home-bbbb", "ana", Some("s2")))?;
    conn.execute_batch(&take("home-cccc", "ana", None))?;
    refused(
        &conn,
        &take("home-dddd", "ana", None),
        "the agent already holds an active task in this drawer: home-cccc",
    );
    refused(
        &conn,
        &take("home-dddd", "ana", Some("s2")),
        "the agent already holds an active task in this drawer: home-bbbb",
    );
    conn.execute_batch(&take("app-eeee", "ana", Some("s1")))?;
    conn.execute_batch(&take("home-ffff", "bo", Some("s1")))?;
    assert_eq!(state(&conn, "home-dddd")?, "open -");
    assert_eq!(state(&conn, "home-ffff")?, "active bo");
    Ok(())
}

// parking a task frees the place of its session.
#[test]
fn parking_a_task_frees_the_place_of_its_session() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the gate", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    conn.execute_batch(&take("home-aaaa", "ana", Some("s1")))?;
    conn.execute_batch(&park("home-aaaa", "ana", "Resting"))?;
    conn.execute_batch(&take("home-bbbb", "ana", Some("s1")))?;
    assert_eq!(state(&conn, "home-aaaa")?, "parked ana");
    assert_eq!(state(&conn, "home-bbbb")?, "active ana");
    Ok(())
}

// taking an active task from the same session is refused; from another session, or from none, it passes the task on
// to that session, leaves one event more and is the take that counts; another agent still cannot take it.
#[test]
fn taking_an_active_task_from_another_session_passes_it_on() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the gate", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    conn.execute_batch(&take("home-aaaa", "ana", Some("s1")))?;
    refused(
        &conn,
        &take("home-aaaa", "ana", Some("s1")),
        "the task is already active",
    );
    refused(
        &conn,
        &take("home-aaaa", "bo", Some("s3")),
        "the task is held by ana",
    );
    let events = "SELECT group_concat(action, ',') FROM (SELECT action FROM event WHERE task = 'home-aaaa' ORDER BY id)";
    assert_eq!(scalar(&conn, events)?, "opened,taken");
    conn.execute_batch(&take("home-aaaa", "ana", None))?;
    assert_eq!(scalar(&conn, events)?, "opened,taken,taken");
    conn.execute_batch(&take("home-aaaa", "ana", Some("s2")))?;
    assert_eq!(scalar(&conn, events)?, "opened,taken,taken,taken");
    let held = scalar(
        &conn,
        "SELECT (SELECT session FROM task_step WHERE id = task.step) || ' ' || state || ' ' || holder FROM task WHERE id = 'home-aaaa'",
    )?;
    assert_eq!(held, "s2 active ana");
    refused(
        &conn,
        &take("home-bbbb", "ana", Some("s2")),
        "the agent already holds an active task in this drawer: home-aaaa",
    );
    conn.execute_batch(&take("home-bbbb", "ana", Some("s1")))?;
    Ok(())
}

/// The statement that opens an idea, which is a task with the idea mark 1.
fn idea(id: &str, title: &str, by: &str) -> String {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by, idea) VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', 1)"
    )
}

// an idea in progress does not take the place of the task of its session, and the task of a session does not stop
// the idea; the task that comes next is stopped by the task, never by the idea, and the idea can be taken from
// another session like any task.
#[test]
fn an_idea_does_not_take_the_place_of_a_session() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Mend the gate", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Paint the shed", "ana"))?;
    conn.execute_batch(&idea("home-iiii", "A quieter fan", "ana"))?;
    conn.execute_batch(&take("home-aaaa", "ana", Some("s1")))?;
    conn.execute_batch(&take("home-iiii", "ana", Some("s1")))?;
    assert_eq!(state(&conn, "home-iiii")?, "active ana");
    refused(
        &conn,
        &take("home-bbbb", "ana", Some("s1")),
        "the agent already holds an active task in this drawer: home-aaaa",
    );
    conn.execute_batch(&take("home-bbbb", "ana", Some("s2")))?;
    refused(
        &conn,
        &take("home-iiii", "ana", Some("s1")),
        "the task is already active",
    );
    conn.execute_batch(&take("home-iiii", "ana", Some("s2")))?;
    let held = scalar(
        &conn,
        "SELECT (SELECT session FROM task_step WHERE id = task.step) FROM task WHERE id = 'home-iiii'",
    )?;
    assert_eq!(held, "s2");
    Ok(())
}
