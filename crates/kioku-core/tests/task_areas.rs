//! What the database refuses and writes by itself about areas: an area is born at the first level with its short name,
//! is made by an edit with its reason and never stops being one, and nobody takes it or hands it over.
//!
//! Every refusal is checked against the message of the rule that refuses it, so removing one rule cannot hide behind
//! another rule that happens to refuse the same statement.

#[path = "support/areas.rs"]
mod areas;
#[path = "support/house.rs"]
mod house;
#[path = "support/moves.rs"]
mod moves;
#[path = "support/tasks.rs"]
mod tasks;

use areas::{area, edit_to, idea, step_with_rod};
use moves::{after, mv};
use tasks::{
    TestResult, abandon, child, debt, edit, hand, park, ready, refused, reopen, scalar, state,
    step, task,
};

const FIRST_LEVEL: &str = "an area lives at the first level";
const NAME: &str = "an area needs its short name";
const ALREADY: &str = "an area called that already lives in the drawer";
const STAYS: &str = "an area does not stop being an area";
const TAKEN: &str = "an area is not taken";
const ONLY_EDIT: &str = "a task becomes an area only through kioku edit";

// an area is born at the first level, with its short name, and is not an idea nor a step; its name is not the name of
// another live area of its drawer, whatever the capitals, and a closed area leaves its name free.
#[test]
fn an_area_is_born_at_the_first_level_with_its_own_name() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Order the workshop", "ana"))?;
    refused(
        &conn,
        "INSERT INTO task (id, drawer, parent, title, why, created_by, area, name) VALUES ('home-bbbb', 'home', 'home-aaaa', 'Billing', 'x', 'ana', 1, 'Bill')",
        FIRST_LEVEL,
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, area) VALUES ('home-bbbb', 'home', 'Billing', 'x', 'ana', 1)",
        NAME,
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, area, name, idea) VALUES ('home-bbbb', 'home', 'Billing', 'x', 'ana', 1, 'Bill', 1)",
        "are not areas",
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, area, name, done_when) VALUES ('home-bbbb', 'home', 'Billing', 'x', 'ana', 1, 'Bill', 'Paid')",
        "carries no done-when",
    );
    refused(
        &conn,
        "INSERT INTO task (id, drawer, title, why, created_by, area, name) VALUES ('home-bbbb', 'home', 'Billing', 'x', 'ana', 2, 'Bill')",
        "CHECK constraint failed",
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task")?, "1");
    conn.execute_batch(&area("home-bbbb", "Billing", "Bill", "ana"))?;
    // the event of its birth says that it is an area, and the event of a task does not
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE task = 'home-bbbb' AND action = 'opened'"
        )?,
        "area"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT coalesce(detail, '-') FROM event WHERE task = 'home-aaaa' AND action = 'opened'"
        )?,
        "-"
    );
    refused(
        &conn,
        &area("home-cccc", "Invoices", "BILL", "ana"),
        ALREADY,
    );
    refused(
        &conn,
        &area("home-cccc", "Invoices", "bill", "ana"),
        "home-bbbb",
    );
    conn.execute_batch(&area("app-aaaa", "Bills of the shop", "Bill", "ana"))?;
    // a closed area leaves its name free
    conn.execute_batch(&abandon("home-bbbb", "ana", "No more bills"))?;
    conn.execute_batch(&area("home-cccc", "Invoices", "Bill", "ana"))?;
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task WHERE area = 1")?,
        "3"
    );
    Ok(())
}

// an edit makes an area only on a task that has a name, is not an idea, a debt or a step, is in no order and is not held
// by another agent; the reason and the rest of the rules of every edit answer first when they are the ones broken.
#[test]
fn an_edit_that_makes_an_area_asks_what_an_area_needs() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Order the workshop", "ana"))?;
    conn.execute_batch(&child("home-bbbb", "home-aaaa", "Billing work", "ana"))?;
    refused(
        &conn,
        &edit_to("home-bbbb", "ana", "   ", "name", 1),
        "reason",
    );
    refused(
        &conn,
        &edit_to("home-bbbb", "ana", "A department", "name", 1),
        NAME,
    );
    refused(
        &conn,
        &edit_to("home-bbbb", "ana", "A department", "'Bill'", 2),
        "CHECK constraint failed",
    );
    // held by another agent
    conn.execute_batch(&task("home-cccc", "Keep the books", "ana"))?;
    conn.execute_batch(&step("home-cccc", "bo", "take"))?;
    refused(
        &conn,
        &edit_to("home-cccc", "ana", "Mine now", "'Books'", 1),
        "held by bo",
    );
    // an idea, a debt and a step
    conn.execute_batch(&idea("home-dddd", "Sell honey", "ana"))?;
    refused(
        &conn,
        &edit_to("home-dddd", "ana", "A department", "'Honey'", 1),
        "not made areas",
    );
    conn.execute_batch(&debt("home-eeee", "home-aaaa", "Pay the carpenter", "ana"))?;
    refused(
        &conn,
        &edit_to("home-eeee", "ana", "A department", "'Owed'", 1),
        "a debt is not made an area",
    );
    conn.execute_batch(&step_with_rod("home-ffff", "Paint the door", "ana"))?;
    refused(
        &conn,
        &edit_to("home-ffff", "ana", "A department", "name", 1),
        "carries no done-when",
    );
    // in an order, on either side
    conn.execute_batch(&task("home-gggg", "Buy paint", "ana"))?;
    conn.execute_batch(&task("home-hhhh", "Paint the shed", "ana"))?;
    conn.execute_batch(&after("home-hhhh", "home-gggg", "ana"))?;
    for waiting in ["home-gggg", "home-hhhh"] {
        refused(
            &conn,
            &edit_to(waiting, "ana", "A department", "'Paint'", 1),
            "--drop-after",
        );
    }
    // the name of another live area
    conn.execute_batch(&area("home-iiii", "Every invoice gets paid", "Bill", "ana"))?;
    refused(
        &conn,
        &edit_to("home-bbbb", "ana", "A department", "'bILL'", 1),
        ALREADY,
    );
    refused(
        &conn,
        &edit_to("home-bbbb", "ana", "A department", "'bILL'", 1),
        "home-iiii",
    );
    // nothing was made
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task WHERE area = 1")?,
        "1"
    );
    assert_eq!(scalar(&conn, "SELECT count(*) FROM task_edit")?, "0");
    Ok(())
}

// the edit that makes an area takes the task up to the first level with its children, leaves it open with nobody
// holding it and with the floor of its notes at the newest note, and writes the events of the task and of the parent.
#[test]
fn the_edit_that_makes_an_area_applies_and_says_what_it_did() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Order the workshop", "ana"))?;
    conn.execute_batch(&child("home-bbbb", "home-aaaa", "Billing work", "ana"))?;
    conn.execute_batch(&child("home-cccc", "home-bbbb", "Collect the bills", "ana"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&park("home-bbbb", "ana", "Waiting for the post"))?;
    conn.execute_batch(&step("home-bbbb", "ana", "take"))?;
    conn.execute_batch(&edit("home-bbbb", "ana", "A name", "name", "'Billing'"))?;
    assert_eq!(state(&conn, "home-bbbb")?, "active ana");
    conn.execute_batch(&edit_to(
        "home-bbbb",
        "ana",
        "It is a department",
        "name",
        1,
    ))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT area || '|' || coalesce(parent, '-') || '|' || state || '|' || coalesce(holder, '-') || '|' || (note_floor = (SELECT max(id) FROM task_note)) FROM task WHERE id = 'home-bbbb'"
        )?,
        "1|-|open|-|1"
    );
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-cccc'")?,
        "home-bbbb"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE task = 'home-bbbb' AND action = 'edited' ORDER BY id DESC LIMIT 1"
        )?,
        "area: no -> yes | parent: home-aaaa -> none | reason: It is a department"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE task = 'home-aaaa' AND action = 'child_out'"
        )?,
        "home-bbbb to none | reason: It is a department"
    );
    // the one that held it can hold something else, and the history never says reopened
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE task = 'home-bbbb' AND action = 'reopened'"
        )?,
        "0"
    );
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    // a task at the first level goes the same way, with no event in a parent
    conn.execute_batch(&edit("home-aaaa", "ana", "A name", "name", "'Workshop'"))?;
    conn.execute_batch(&edit_to("home-aaaa", "ana", "Also a department", "name", 1))?;
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE task = 'home-aaaa' AND action = 'edited' ORDER BY id DESC LIMIT 1"
        )?,
        "area: no -> yes | reason: Also a department"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT count(*) FROM event WHERE action = 'child_out'"
        )?,
        "1"
    );
    // an edit of an area carries the mark; its text changes as the text of any task
    conn.execute_batch(&edit_to("home-bbbb", "ana", "Again", "'Invoices'", 1))?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT area || name FROM task WHERE id = 'home-bbbb'"
        )?,
        "1Invoices"
    );
    assert_eq!(
        scalar(
            &conn,
            "SELECT detail FROM event WHERE task = 'home-bbbb' AND action = 'edited' ORDER BY id DESC LIMIT 1"
        )?,
        "name: \"Billing\" -> \"Invoices\" | reason: Again"
    );
    // an edit that changes nothing is still refused
    refused(
        &conn,
        &edit_to("home-bbbb", "ana", "Nothing", "'Invoices'", 1),
        "an edit changes at least one of the title, reason, description, name, done-when and pinned memory",
    );
    Ok(())
}

// the mark is never taken away, by an update or by an edit, and is put only by an edit that carries it: the number of
// an old edit, or of the edit of another task, is no key. An area never hangs from a task.
#[test]
fn the_mark_of_an_area_is_put_by_an_edit_and_never_taken_away() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&area("home-aaaa", "Every invoice gets paid", "Bill", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Order the workshop", "ana"))?;
    conn.execute_batch(&task("home-cccc", "Plow the field", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET area = 0 WHERE id = 'home-aaaa'",
        STAYS,
    );
    refused(
        &conn,
        &edit_to("home-aaaa", "ana", "Not a department", "'Bill'", 0),
        STAYS,
    );
    refused(
        &conn,
        &edit("home-aaaa", "ana", "A title", "title", "'Bills'"),
        STAYS,
    );
    refused(
        &conn,
        "UPDATE task SET area = 1 WHERE id = 'home-bbbb'",
        ONLY_EDIT,
    );
    refused(
        &conn,
        "UPDATE task SET area = 1, edit = 1 WHERE id = 'home-bbbb'",
        ONLY_EDIT,
    );
    conn.execute_batch(&edit_to(
        "home-bbbb",
        "ana",
        "A department",
        "'Workshop'",
        1,
    ))?;
    // the edit that made one area is no key for another task, nor a second time for itself
    refused(
        &conn,
        "UPDATE task SET area = 1, edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-cccc'",
        ONLY_EDIT,
    );
    conn.execute_batch(&edit("home-cccc", "ana", "A name", "name", "'Field'"))?;
    refused(
        &conn,
        "UPDATE task SET area = 1, edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-cccc'",
        ONLY_EDIT,
    );
    // nothing hangs the area from a task
    refused(
        &conn,
        "UPDATE task SET parent = 'home-cccc' WHERE id = 'home-aaaa'",
        FIRST_LEVEL,
    );
    // the area edit alone cannot be used to change the state or the parent of another task
    refused(
        &conn,
        "UPDATE task SET state = 'closed', edit = (SELECT max(id) FROM task_edit) WHERE id = 'home-cccc'",
        "only through its steps",
    );
    assert_eq!(
        scalar(&conn, "SELECT count(*) FROM task WHERE area = 1")?,
        "2"
    );
    Ok(())
}

// nobody takes an area or hands it over, it is not moved under a task and is not put in order; tasks do hang from it
// and a closed area is reopened only when its name is free.
#[test]
fn nobody_takes_hands_over_moves_or_orders_an_area() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&area("home-aaaa", "Every invoice gets paid", "Bill", "ana"))?;
    conn.execute_batch(&task("home-bbbb", "Order the workshop", "ana"))?;
    conn.execute_batch(&task("home-cccc", "Collect the bills", "ana"))?;
    refused(&conn, &step("home-aaaa", "ana", "take"), TAKEN);
    refused(&conn, &hand("home-aaaa", "ana", "bo", "Yours"), TAKEN);
    refused(&conn, &hand("home-aaaa", "ana", "pat", "Yours"), TAKEN);
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    refused(
        &conn,
        &mv("home-aaaa", "ana", "home-bbbb", "Tuck it away"),
        "an area stays at the first level",
    );
    refused(
        &conn,
        &after("home-aaaa", "home-bbbb", "ana"),
        "an area is not put in order",
    );
    refused(
        &conn,
        &after("home-bbbb", "home-aaaa", "ana"),
        "an area is not put in order",
    );
    conn.execute_batch(&mv("home-cccc", "ana", "home-aaaa", "It is billing"))?;
    assert_eq!(
        scalar(&conn, "SELECT parent FROM task WHERE id = 'home-cccc'")?,
        "home-aaaa"
    );
    // a closed area is reopened only while no other live area has its name
    conn.execute_batch(&abandon("home-cccc", "ana", "Paid"))?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "No more bills"))?;
    conn.execute_batch(&area("home-dddd", "Pay the invoices", "bill", "ana"))?;
    refused(
        &conn,
        &reopen("home-aaaa", "ana", "They came back"),
        ALREADY,
    );
    refused(
        &conn,
        &reopen("home-aaaa", "ana", "They came back"),
        "home-dddd",
    );
    conn.execute_batch(&abandon("home-dddd", "ana", "Gone"))?;
    conn.execute_batch(&reopen("home-aaaa", "ana", "They came back"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "open -");
    Ok(())
}

// the rules of an update of a task answer in the same order as before the areas: the migration recreates the rule of
// the state and the rules that were created after it (the one of the owner mark too), and the new rules of the areas
// come last.
#[test]
fn the_rules_of_an_update_keep_the_order_in_which_they_answer() -> TestResult {
    let (_temp, conn) = ready()?;
    let names = scalar(
        &conn,
        "SELECT group_concat(name, ',') FROM (SELECT name FROM sqlite_master \
         WHERE type = 'trigger' AND tbl_name = 'task' AND sql LIKE '%BEFORE UPDATE ON task%' ORDER BY rowid)",
    )?;
    assert_eq!(
        names,
        "task_keep,task_text_by_edits,task_state_by_steps,task_idea_keep,task_done_when_by_edits,task_decision_by_edits,task_stuck_by_markings,task_parent_by_moves,task_for_owner_by_handoff,task_area_keeps_the_first_level,task_area_stays,task_area_by_edits"
    );
    conn.execute_batch(&task("home-aaaa", "Mend the roof", "ana"))?;
    refused(
        &conn,
        "UPDATE task SET state = 'closed', area = 1 WHERE id = 'home-aaaa'",
        ONLY_EDIT,
    );
    refused(
        &conn,
        "UPDATE task SET state = 'closed' WHERE id = 'home-aaaa'",
        "a task changes state only through its steps or a handing over",
    );
    Ok(())
}
