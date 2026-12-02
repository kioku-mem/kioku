//! What the caller does not see is not said: to an agent tied to a drawer, a thing of another drawer, of `home` or of the personal
//! drawer is answered byte for byte as a thing that does not exist, in a cable and in a retirement.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::{Out, TestResult};
use wiring::{Map, at};

fn setup() -> Result<(Map, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_things(
        "machine",
        &[
            ("app", "Beta Unit"),
            ("yard", "Dock Crane"),
            (&home, "Shared Printer"),
        ],
    )?;
    map.hand_thing("personal", "Vault Key", "data", "ana")?;
    let memory = map.say(
        "bo",
        "app",
        "Reach notes",
        "Dock Crane feeds Beta Unit. Ghost Crane feeds Beta Unit. Shared Printer feeds Beta Unit. Ghost Printer feeds Beta Unit. Vault Key feeds Beta Unit. Ghost Key feeds Beta Unit.",
    )?;
    Ok((map, memory))
}

fn cable(side: &str, name: &str) -> String {
    format!("{side} | uses | Beta Unit | done | {name} feeds Beta Unit")
}

fn same_but(real: &Out, ghost: &Out, swaps: &[(&str, &str)]) -> bool {
    let mut text = real.stderr.clone();
    for (from, to) in swaps {
        text = text.replace(from, to);
    }
    real.code == ghost.code && text == ghost.stderr
}

// to an agent tied to `app`, a thing of `yard`, said with `@yard`, is answered as a thing of a drawer that does not exist, in a
// cable and in a retirement; the one that does not see it gets nothing more than the one that has no such drawer.
#[test]
fn a_thing_of_a_drawer_that_the_agent_does_not_see_is_answered_as_one_that_does_not_exist()
-> TestResult {
    let (map, memory) = setup()?;
    let swaps = [("Dock Crane", "Ghost Crane"), ("yard", "nowhere")];
    let real = map.bad_cable(
        "tia",
        memory,
        &cable(&at("Dock Crane", "yard"), "Dock Crane"),
        1,
    )?;
    let ghost = map.bad_cable(
        "tia",
        memory,
        &cable(&at("Ghost Crane", "nowhere"), "Ghost Crane"),
        1,
    )?;
    assert!(same_but(&real, &ghost, &swaps), "{real:?} / {ghost:?}");
    let real = map.bad_retire(
        "tia",
        memory,
        &format!("{} | uses | Beta Unit", at("Dock Crane", "yard")),
        1,
    )?;
    let ghost = map.bad_retire(
        "tia",
        memory,
        &format!("{} | uses | Beta Unit", at("Ghost Crane", "nowhere")),
        1,
    )?;
    assert!(same_but(&real, &ghost, &swaps), "{real:?} / {ghost:?}");
    Ok(())
}

// to an agent tied to `app`, a thing of `home` is a thing that does not exist.
#[test]
fn a_thing_of_home_is_answered_as_one_that_does_not_exist_to_a_tied_agent() -> TestResult {
    let (map, memory) = setup()?;
    let swaps = [("Shared Printer", "Ghost Printer")];
    let real = map.bad_cable("tia", memory, &cable("Shared Printer", "Shared Printer"), 1)?;
    let ghost = map.bad_cable("tia", memory, &cable("Ghost Printer", "Ghost Printer"), 1)?;
    assert!(same_but(&real, &ghost, &swaps), "{real:?} / {ghost:?}");
    let real = map.bad_retire("tia", memory, "Shared Printer | uses | Beta Unit", 1)?;
    let ghost = map.bad_retire("tia", memory, "Ghost Printer | uses | Beta Unit", 1)?;
    assert!(same_but(&real, &ghost, &swaps), "{real:?} / {ghost:?}");
    Ok(())
}

// from a memory that is not personal, a personal thing is a thing that does not exist, for the one who may write in the personal
// drawer and for the one who may not.
#[test]
fn a_personal_thing_is_answered_as_one_that_does_not_exist_from_another_memory() -> TestResult {
    let (map, memory) = setup()?;
    let swaps = [("Vault Key", "Ghost Key")];
    for agent in ["bo", "ana", "tia"] {
        let real = map.bad_cable(agent, memory, &cable("Vault Key", "Vault Key"), 1)?;
        let ghost = map.bad_cable(agent, memory, &cable("Ghost Key", "Ghost Key"), 1)?;
        assert!(
            same_but(&real, &ghost, &swaps),
            "{agent}: {real:?} / {ghost:?}"
        );
        let real = map.bad_retire(agent, memory, "Vault Key | uses | Beta Unit", 1)?;
        let ghost = map.bad_retire(agent, memory, "Ghost Key | uses | Beta Unit", 1)?;
        assert!(
            same_but(&real, &ghost, &swaps),
            "{agent}: {real:?} / {ghost:?}"
        );
        assert!(!real.all().contains("personal"), "{agent}: {real:?}");
    }
    Ok(())
}
