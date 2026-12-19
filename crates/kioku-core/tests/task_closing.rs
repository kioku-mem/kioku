//! What the database refuses and records by itself when a task is closed with its proof, when its children are
//! settled, and when it is reopened.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide
//! behind another rule that happens to refuse the same statement.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use rusqlite::Connection;
use tasks::{
    TestResult, abandon, child, debt, finish, park, ready, refused, reopen, scalar, state, step,
    task,
};

fn close_with(task: &str, result: &str, proof: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, result, reason, proof) VALUES ('{task}', 'ana', 'close', '{result}', 'x', {proof})"
    )
}

// a task is closed as done or abandoned with a reason, and done needs a proof with the form of a commit, a
// memory or a file.
#[test]
fn closing_asks_for_a_result_a_reason_and_for_done_a_proof() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    let result = "a task is closed as done or abandoned";
    refused(&conn, &step("home-aaaa", "ana", "close"), result);
    refused(
        &conn,
        &close_with("home-aaaa", "finished", "'commit abc1234'"),
        result,
    );
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, result, reason, proof) VALUES ('home-aaaa', 'ana', 'close', NULL, 'x', 'commit abc1234')",
        result,
    );
    for reason in ["NULL", "''", "'  '", "char(10)"] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task_step (task, agent, action, result, reason, proof) VALUES ('home-aaaa', 'ana', 'close', 'done', {reason}, 'commit abc1234')"
            ),
            "a closing reason is required",
        );
    }
    let needs = "a done task needs a proof";
    refused(&conn, &close_with("home-aaaa", "done", "NULL"), needs);
    let long_hash = "a".repeat(65);
    let bad = [
        "it works".to_owned(),
        "commit abc123".to_owned(),
        "commit abc 1234".to_owned(),
        "commit abc1234!".to_owned(),
        format!("commit {long_hash}"),
        "memory #".to_owned(),
        "memory 12".to_owned(),
        "memory #12a".to_owned(),
        "memory #1234567890123456789".to_owned(),
        "path".to_owned(),
        "path relative.txt".to_owned(),
        "path /".to_owned(),
        "path C:".to_owned(),
        r"path C:\".to_owned(),
        "path C:/".to_owned(),
        r"path 1:\foo.txt".to_owned(),
        "path C:relative.txt".to_owned(),
        r"path \".to_owned(),
        r"path \\".to_owned(),
    ];
    for proof in bad {
        let proof = format!("'{proof}'");
        refused(&conn, &close_with("home-aaaa", "done", &proof), needs);
        refused(&conn, &close_with("home-aaaa", "abandoned", &proof), needs);
    }
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    for (idx, proof) in [
        "commit abc1234".to_owned(),
        format!("commit {}", "f".repeat(64)),
        "memory #1".to_owned(),
        "memory #123456789012345678".to_owned(),
        "path /tmp/proof.txt".to_owned(),
        r"path C:\Users\ana\report.txt".to_owned(),
        "path D:/work/proof.md".to_owned(),
        r"path \\server\share\proof.txt".to_owned(),
        r"path \\?\C:\tmp\proof.txt".to_owned(),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("home-{idx:04}");
        conn.execute_batch(&task(&id, &format!("Proof {proof}"), "ana"))?;
        conn.execute_batch(&close_with(&id, "done", &format!("'{proof}'")))?;
        assert_eq!(
            scalar(&conn, &format!("SELECT proof FROM task WHERE id = '{id}'"))?,
            proof
        );
    }
    // abandoned asks for no proof, and keeps the one it is given
    conn.execute_batch(&close_with("home-aaaa", "abandoned", "NULL"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "closed ana");
    Ok(())
}

fn children(conn: &Connection) -> TestResult {
    conn.execute_batch(&task("home-mmmm", "Orchard plan", "ana"))?;
    conn.execute_batch(&child("home-kkk1", "home-mmmm", "Prune trees", "ana"))?;
    conn.execute_batch(&debt("home-kkk2", "home-mmmm", "Order mulch", "ana"))?;
    Ok(())
}

// a parent is not closed as done while a child lives, and the refusal names the children; closed children let it go.
#[test]
fn a_parent_is_not_done_while_a_child_lives() -> TestResult {
    let (_temp, conn) = ready()?;
    children(&conn)?;
    refused(
        &conn,
        &finish("home-mmmm", "ana", "Done"),
        "children home-kkk1, home-kkk2",
    );
    conn.execute_batch(&abandon("home-kkk1", "ana", "Closed first"))?;
    refused(
        &conn,
        &finish("home-mmmm", "ana", "Done"),
        "children home-kkk2",
    );
    conn.execute_batch(&abandon("home-kkk2", "ana", "Closed second"))?;
    conn.execute_batch(&finish("home-mmmm", "ana", "Done"))?;
    assert_eq!(state(&conn, "home-mmmm")?, "closed ana");
    Ok(())
}

fn move_to(parent: &str, target: &str) -> String {
    format!(
        "INSERT INTO task_step (task, agent, action, result, reason, children_to) VALUES ('{parent}', 'ana', 'close', 'abandoned', 'Merged', '{target}')"
    )
}

// the children go only when the parent is abandoned, and only to a live task of the same drawer that is neither
// the parent nor inside it.
#[test]
fn the_children_go_to_a_place_that_is_alive_and_outside() -> TestResult {
    let (_temp, conn) = ready()?;
    children(&conn)?;
    conn.execute_batch(&child("home-ggg1", "home-kkk1", "Dig holes", "ana"))?;
    conn.execute_batch(&task("home-zzz1", "Closed place", "ana"))?;
    conn.execute_batch(&abandon("home-zzz1", "ana", "Closed"))?;
    conn.execute_batch(&task("app-oooo", "Other drawer", "ana"))?;
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, result, reason, proof, children_to) VALUES ('home-mmmm', 'ana', 'close', 'done', 'x', 'commit abc1234', 'home-kkk1')",
        "the children of a task move only when it is closed as abandoned",
    );
    refused(
        &conn,
        "INSERT INTO task_step (task, agent, action, children_to) VALUES ('home-mmmm', 'ana', 'take', 'home-zzz1')",
        "the children of a task move only when it is closed as abandoned",
    );
    let place =
        "the children go to a live task of the same drawer that is neither the task nor inside it";
    for target in [
        "home-zzzz",
        "home-zzz1",
        "home-mmmm",
        "home-kkk1",
        "home-ggg1",
        "app-oooo",
    ] {
        refused(&conn, &move_to("home-mmmm", target), place);
    }
    assert_eq!(state(&conn, "home-mmmm")?, "open -");
    Ok(())
}

// the children that live move to the other parent in their state, a debt stays a debt, each child tells where it
// came from and where it went, and the parents say nothing of moving.
#[test]
fn the_children_that_live_move_and_say_so() -> TestResult {
    let (_temp, conn) = ready()?;
    children(&conn)?;
    conn.execute_batch(&child("home-kkk3", "home-mmmm", "Already closed", "ana"))?;
    conn.execute_batch(&abandon("home-kkk3", "ana", "Done with it"))?;
    conn.execute_batch(&step("home-kkk2", "bo", "take"))?;
    conn.execute_batch(&task("home-oooo", "Other plan", "ana"))?;
    let before = scalar(&conn, "SELECT count(*) FROM event")?.parse::<i64>()?;
    conn.execute_batch(&move_to("home-mmmm", "home-oooo"))?;
    let moved = scalar(
        &conn,
        "SELECT group_concat(id || ' ' || parent || ' ' || debt || ' ' || state, ',') FROM (SELECT * FROM task WHERE id LIKE 'home-kkk%' ORDER BY id)",
    )?;
    assert_eq!(
        moved,
        "home-kkk1 home-oooo 0 open,home-kkk2 home-oooo 1 active,home-kkk3 home-mmmm 0 closed"
    );
    assert_eq!(state(&conn, "home-mmmm")?, "closed ana");
    let events = scalar(
        &conn,
        "SELECT group_concat(task || ':' || action || ':' || coalesce(detail, ''), ',') FROM (SELECT * FROM event WHERE id > (SELECT max(id) - 3 FROM event) ORDER BY id)",
    )?;
    let made = scalar(&conn, "SELECT count(*) FROM event")?.parse::<i64>()?;
    assert_eq!(made, before + 3, "{events}");
    for child in ["home-kkk1", "home-kkk2"] {
        let own = scalar(
            &conn,
            &format!(
                "SELECT detail || '|' || (step = (SELECT max(id) FROM task_step)) FROM event WHERE action = 'moved' AND task = '{child}'"
            ),
        )?;
        assert_eq!(own, "from home-mmmm to home-oooo|1");
    }
    let parents = scalar(
        &conn,
        "SELECT count(*) FROM event WHERE action = 'moved' AND task IN ('home-mmmm', 'home-oooo', 'home-kkk3')",
    )?;
    assert_eq!(parents, "0");
    // the parent that is closed no longer holds live children, so a later close finds none to move
    refused(
        &conn,
        &finish("home-mmmm", "ana", "Again"),
        "a closed task changes only by reopening it",
    );
    Ok(())
}

// a task is reopened only when closed, only by the agent who closed it, with a reason, and not when another
// task that is the same lives.
#[test]
fn reopening_asks_for_a_closed_task_its_closer_a_reason_and_no_twin() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "The printer again", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Open one", "ana"))?;
    conn.execute_batch(&finish("home-aaaa", "ana", "Done once"))?;
    refused(
        &conn,
        &reopen("home-bbbb", "ana", "It is not closed"),
        "only a closed task can be reopened; this one is not closed",
    );
    refused(
        &conn,
        &reopen("home-aaaa", "bo", "Not the closer"),
        "a task is reopened by the agent who closed it: ana",
    );
    for reason in ["NULL", "''", "'   '"] {
        refused(
            &conn,
            &format!(
                "INSERT INTO task_step (task, agent, action, reason) VALUES ('home-aaaa', 'ana', 'reopen', {reason})"
            ),
            "a reason is required to reopen a task",
        );
    }
    refused(&conn, &reopen("home-zzzz", "ana", "x"), "unknown task");
    refused(&conn, &reopen("home-aaaa", "wil", "x"), "worker");
    conn.execute_batch(&task("home-cccc", "The printer again", "bo"))?;
    refused(
        &conn,
        &reopen("home-aaaa", "ana", "A twin lives now"),
        "the same task is already alive: home-cccc",
    );
    conn.execute_batch(&abandon("home-cccc", "bo", "Closed too"))?;
    conn.execute_batch(&reopen("home-aaaa", "ana", "Now it can"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    Ok(())
}

// reopening leaves the task clean and takes the parking note of before out of sight; the notes and the steps
// of before stay.
#[test]
fn reopening_clears_the_close_and_the_parking_note_but_keeps_the_history() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Fix the printer", "ana"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&park("home-aaaa", "ana", "The parked note"))?;
    conn.execute_batch(
        "INSERT INTO task_note (task, author, text) VALUES ('home-aaaa', 'bo', 'A loose note')",
    )?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    conn.execute_batch(&finish("home-aaaa", "ana", "Done once"))?;
    conn.execute_batch(&reopen("home-aaaa", "ana", "It broke again"))?;
    let floor = scalar(&conn, "SELECT note_floor FROM task WHERE id = 'home-aaaa'")?;
    let newest = scalar(&conn, "SELECT max(id) FROM task_note")?;
    assert_eq!(floor, newest);
    let visible = scalar(
        &conn,
        "SELECT group_concat(text, ',') FROM task_note AS n WHERE task = 'home-aaaa' AND (parking = 0 OR id > (SELECT note_floor FROM task WHERE id = n.task))",
    )?;
    assert_eq!(visible, "A loose note");
    let steps = scalar(
        &conn,
        "SELECT group_concat(action, ',') FROM task_step ORDER BY id",
    )?;
    assert_eq!(steps, "take,park,take,close,reopen");
    // a closed and reopened task closes again, and the second closer may reopen it
    conn.execute_batch(&abandon("home-aaaa", "bo", "Closed by another"))?;
    refused(
        &conn,
        &reopen("home-aaaa", "ana", "Not mine to reopen"),
        "a task is reopened by the agent who closed it: bo",
    );
    conn.execute_batch(&reopen("home-aaaa", "bo", "Mine to reopen"))?;
    Ok(())
}
