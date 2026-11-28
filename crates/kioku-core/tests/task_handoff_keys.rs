//! The number of a handing over is the only key to who holds a task, and each part of that key is checked on its own:
//! that the number changes, that it is the newest, and that the personal drawer lets the one who hands over write in
//! it even when the rule that writes the parking note is not there to say it.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, hand, ready, refused, state, step, task};

const ONLY_STEPS: &str = "a task changes state only through its steps or a handing over";

// a task that was handed over and then taken keeps the number of its last handing over: that number is no key to
// park it again by hand, nor is the number of an older handing over a key to give it back.
#[test]
fn an_used_number_of_handing_over_is_no_key() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("home-aaaa", "Dig the well", "ana"))?;
    conn.execute_batch(&hand("home-aaaa", "ana", "bo", "Bo knows wells"))?;
    conn.execute_batch(&step("home-aaaa", "bo", "take"))?;
    conn.execute_batch(&hand("home-aaaa", "bo", "ana", "Back to you"))?;
    conn.execute_batch(&step("home-aaaa", "ana", "take"))?;
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    refused(
        &conn,
        "UPDATE task SET state = 'parked' WHERE id = 'home-aaaa'",
        ONLY_STEPS,
    );
    refused(
        &conn,
        "UPDATE task SET state = 'parked', holder = 'bo', handoff = (SELECT min(id) FROM task_handoff) WHERE id = 'home-aaaa'",
        ONLY_STEPS,
    );
    assert_eq!(state(&conn, "home-aaaa")?, "active ana");
    Ok(())
}

// the one who hands over a task of the personal drawer has to be allowed to write in it; the rule that applies the
// handing over, which writes the parking note that has the same check, is taken out of the house of this test.
#[test]
fn the_personal_drawer_is_checked_by_the_handing_over_itself() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch(&task("personal-cccc", "A private chore", "kai"))?;
    conn.execute_batch("DROP TRIGGER task_handoff_applies")?;
    refused(
        &conn,
        &hand("personal-cccc", "bo", "kai", "x"),
        "only the owner and the agents the owner allowed write in the personal drawer",
    );
    Ok(())
}
