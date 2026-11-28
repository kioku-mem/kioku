//! Areas and the tasks that wait for the owner: an area is not opened for him, a task of his is not made an area, an
//! area is not given to him, and an area with a live task of his under it is not closed. Every refusal says what to do
//! instead and leaves nothing written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use owner::{give, owner_open, refuse};
use tasks::{open, opened_id, ready, run, said, state, take};

fn open_area(sandbox: &Sandbox, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let title = format!("The topic of {name}");
    let out = said(
        sandbox,
        "ana",
        0,
        &["open", "--area", &title, "--name", name, "--why", "A topic"],
    )?;
    Ok(opened_id(&out))
}

// an area is not opened for the owner: the options do not go together, and the answer names the area.
#[test]
fn an_area_is_not_opened_for_the_owner() -> TestResult {
    let (sandbox, _) = ready()?;
    let args = [
        "open",
        "--area",
        "Pay the rent",
        "--name",
        "Rent",
        "--why",
        "x",
        "--for",
        "owner",
    ];
    for agent in ["ana", "pat"] {
        refuse(&sandbox, agent, 2, &args, &["area"])?;
    }
    Ok(())
}

// an owner task is not made an area, with his phrase and without it, by an agent and by the owner, with a name and
// without one: the refusal comes before the one about the phrase and says what to do.
#[test]
fn an_owner_task_is_not_made_an_area() -> TestResult {
    let (sandbox, _) = ready()?;
    let asked = owner_open(&sandbox, "bo", "Choose the paint colour")?;
    let plain = ["edit", &asked, "--area", "--reason", "A department"];
    let named = [
        "edit",
        &asked,
        "--area",
        "--name",
        "Paint",
        "--reason",
        "A department",
    ];
    let phrased = [
        "edit",
        &asked,
        "--area",
        "--reason",
        "A department",
        "--ok",
        "Make it so",
    ];
    for (agent, args) in [
        ("ana", &plain[..]),
        ("ana", &named[..]),
        ("ana", &phrased[..]),
        ("pat", &plain[..]),
    ] {
        refuse(
            &sandbox,
            agent,
            1,
            args,
            &["owner task", "kioku open --area", "--parent <area>"],
        )?;
    }
    assert_eq!(state(&sandbox, &asked)?, "parked pat");
    Ok(())
}

// an area is not given to the owner, with his phrase and without it, nor to another agent, and nobody takes it: the
// program answers before the database and says what to do.
#[test]
fn an_area_is_not_given_nor_taken() -> TestResult {
    let (sandbox, _) = ready()?;
    let area = open_area(&sandbox, "Billing")?;
    refuse(
        &sandbox,
        "ana",
        1,
        &give(&area, "owner", None),
        &["an area is not taken", "kioku edit <task> --for <agent>"],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &give(&area, "owner", Some("Take it")),
        &["an area is not taken", "kioku edit <task> --for <agent>"],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &give(&area, "bo", None),
        &["an area is not taken", "kioku edit <task> --for <agent>"],
    )?;
    for agent in ["ana", "pat"] {
        refuse(
            &sandbox,
            agent,
            1,
            &["take", &area],
            &["an area is not taken", "kioku take <task>", "kioku note"],
        )?;
    }
    assert_eq!(state(&sandbox, &area)?, "open -");
    Ok(())
}

// an area with a live task of the owner under it is not closed and closes nothing, with the way of closing it said;
// when the owner closes his task, the area closes.
#[test]
fn an_area_with_a_live_owner_task_is_not_closed() -> TestResult {
    let (sandbox, _) = ready()?;
    let area = open_area(&sandbox, "Billing")?;
    let made = run(
        &sandbox,
        "ana",
        &[
            "open",
            "--for",
            "owner",
            "--why",
            "A form is waiting",
            "--parent",
            &area,
            "--",
            "Sign the bank form",
        ],
    )?;
    assert_eq!(made.code, 0, "{made:?}");
    let asked = opened_id(&made);
    let close = ["close", &area, "--abandoned", "--reason", "No more bills"];
    let every = [
        &asked[..],
        "area",
        "--ok",
        "wait for the owner",
        "kioku close <task>",
    ];
    refuse(&sandbox, "ana", 1, &close, &every)?;
    refuse(&sandbox, "pat", 1, &close, &every)?;
    let with_children = [
        "close",
        &area,
        "--abandoned",
        "--reason",
        "No more bills",
        "--close-children",
    ];
    refuse(
        &sandbox,
        "ana",
        1,
        &with_children,
        &[&asked[..], "area", "--ok"],
    )?;
    assert_eq!(state(&sandbox, &asked)?, "parked pat");
    assert_eq!(state(&sandbox, &area)?, "open -");
    said(
        &sandbox,
        "pat",
        0,
        &["close", &asked, "--abandoned", "--reason", "No form needed"],
    )?;
    said(&sandbox, "ana", 0, &close)?;
    assert_eq!(state(&sandbox, &area)?, "closed ana");
    Ok(())
}

// the other refusals of an area say what to do too: moving it, putting it in order and closing it over live tasks.
#[test]
fn every_refusal_of_an_area_says_what_to_do() -> TestResult {
    let (sandbox, _) = ready()?;
    let area = open_area(&sandbox, "Billing")?;
    let other = open(&sandbox, "ana", "Pay the rent")?;
    refuse(
        &sandbox,
        "ana",
        1,
        &["move", &area, "--to", &other, "--reason", "Under it"],
        &["an area stays at the first level", "kioku move <task> --to"],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &["edit", &area, "--after", &other, "--reason", "Order"],
        &["an area is not put in order", "kioku edit <task> --after"],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &["edit", &other, "--after", &area, "--reason", "Order"],
        &["an area is not put in order", "kioku edit <task> --after"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["move", &other, "--to", &area, "--reason", "Its topic"],
    )?;
    refuse(
        &sandbox,
        "ana",
        1,
        &["close", &area, "--abandoned", "--reason", "Gone"],
        &["live tasks hanging from it", "close or move those first"],
    )?;
    take(&sandbox, "ana", &other)?;
    Ok(())
}
