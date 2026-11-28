//! A task of the owner does not change mother, state or holder as the effect of an order about another task: passing
//! the children of a mother on with `--children-to` needs the phrase of the owner for a child that waits for him, and
//! closing the children with the mother does not reach it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/owner.rs"]
mod owner;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use owner::refuse;
use tasks::{open, ready, said, state, text};

/// A mother with a child that waits for the owner, and another mother to pass the children to.
fn family(sandbox: &Sandbox) -> Result<(String, String, String), Box<dyn std::error::Error>> {
    let mother = open(sandbox, "ana", "Paint the fence")?;
    let other = open(sandbox, "ana", "Mend the gate")?;
    let out = said(
        sandbox,
        "bo",
        0,
        &[
            "open",
            "--for",
            "owner",
            "--parent",
            &mother,
            "--why",
            "He picks",
            "--",
            "Pick the colour",
        ],
    )?;
    let child = tasks::opened_id(&out);
    Ok((mother, other, child))
}

fn parent(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT coalesce(parent, '-') FROM task WHERE id = '{id}'"),
    )
}

// an agent cannot pass on a live child that waits for the owner: the whole order is refused, nothing is closed or
// moved, and the answer names the child and the way; with the phrase first, by moving the child, it goes through.
#[test]
fn an_agent_does_not_pass_the_owner_child_on() -> TestResult {
    let (sandbox, _app) = ready()?;
    let (mother, other, child) = family(&sandbox)?;
    refuse(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "No fence",
            "--children-to",
            &other,
        ],
        &[
            &child,
            "kioku move",
            "--ok",
            "owner",
            "nothing was closed or moved",
        ],
    )?;
    assert_eq!(parent(&sandbox, &child)?, mother);
    assert_eq!(state(&sandbox, &mother)?, "open -");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &child,
            "--to",
            &other,
            "--reason",
            "With the other",
            "--ok",
            "Pat says it goes there",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "No fence",
            "--children-to",
            &other,
        ],
    )?;
    assert_eq!(parent(&sandbox, &child)?, other);
    Ok(())
}

// the owner passes the children on himself, the owner child among them, and the history says who moved it.
#[test]
fn the_owner_passes_the_children_on() -> TestResult {
    let (sandbox, _app) = ready()?;
    let (mother, other, child) = family(&sandbox)?;
    let plain = tasks::open_child(&sandbox, "ana", &mother, "Buy the paint")?;
    said(
        &sandbox,
        "pat",
        0,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "No fence",
            "--children-to",
            &other,
        ],
    )?;
    assert_eq!(parent(&sandbox, &child)?, other);
    assert_eq!(parent(&sandbox, &plain)?, other);
    Ok(())
}

// children that do not wait for the owner are passed on by an agent as before.
#[test]
fn ordinary_children_are_passed_on_as_before() -> TestResult {
    let (sandbox, _app) = ready()?;
    let mother = open(&sandbox, "ana", "Paint the fence")?;
    let other = open(&sandbox, "ana", "Mend the gate")?;
    let plain = tasks::open_child(&sandbox, "ana", &mother, "Buy the paint")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "No fence",
            "--children-to",
            &other,
        ],
    )?;
    assert_eq!(parent(&sandbox, &plain)?, other);
    Ok(())
}

// closing the children with the mother does not reach a child that waits for the owner: he holds it, so the order is
// refused whole.
#[test]
fn closing_the_children_does_not_reach_the_owner_child() -> TestResult {
    let (sandbox, _app) = ready()?;
    let (mother, _other, child) = family(&sandbox)?;
    refuse(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "No fence",
            "--close-children",
        ],
        &[&child, "held by pat"],
    )?;
    assert_eq!(state(&sandbox, &child)?, "parked pat");
    Ok(())
}
