//! Under the line of a cable the answer shows the same union alive in each other state: the newest cable of each state, once, and
//! the states in the order of the list of states (`done`, `decided`, `trial`), whatever the order in which they were written.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::lines;
use harness::{Out, TestResult};
use wiring::Map;

type Failure = Box<dyn std::error::Error>;

const STATES: [&str; 3] = ["done", "decided", "trial"];

struct Plant {
    map: Map,
    alpha: String,
    beta: String,
    memory: i64,
}

fn plant() -> Result<Plant, Failure> {
    let map = Map::new()?;
    map.hand_things("machine", &[("app", "Alpha Unit"), ("app", "Beta Unit")])?;
    let alpha = map.thing("app", "alpha unit", "machine")?;
    let beta = map.thing("app", "beta unit", "machine")?;
    let memory = map.say("bo", "app", "Line notes", "Alpha Unit feeds Beta Unit.")?;
    Ok(Plant {
        map,
        alpha,
        beta,
        memory,
    })
}

impl Plant {
    // a cable of a paper, which has the day it is given: the owner says it by hand.
    fn paper(&self, state: &str, name: &str, day: &str) -> Result<(), Failure> {
        self.map.hand(&format!(
            "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({}, 'uses', {}, '{state}', '{name}', 'a phrase of the paper', '{day}', 'pat')",
            self.alpha, self.beta
        ))
    }

    // a cable of another memory, with the day of that memory.
    fn memory_cable(&self, state: &str, memory: i64, agent: &str) -> Result<(), Failure> {
        self.map
            .hand_cable((&self.alpha, "uses", &self.beta, state), memory, agent)
    }

    fn declare(&self, state: &str) -> Result<Out, Failure> {
        self.map.cabled(
            "bo",
            self.memory,
            &[&format!(
                "Alpha Unit | uses | Beta Unit | {state} | Alpha Unit feeds Beta Unit"
            )],
        )
    }
}

fn states_of(out: &Out) -> Vec<String> {
    lines(out, "    other state ")
        .iter()
        .map(|line| {
            line.trim_start()
                .strip_prefix("other state ")
                .and_then(|rest| rest.split(" | ").next())
                .unwrap_or("")
                .to_owned()
        })
        .collect()
}

// of the cables of one other state the newest by day comes out, with its day and its origin, whatever the order in which they
// were written; a memory of today is newer than a paper of another year; when two have the same day the last one written comes out.
#[test]
fn the_newest_cable_of_another_state_is_the_one_shown() -> TestResult {
    let plant = plant()?;
    plant.paper("decided", "new.md", "2021-09-01")?;
    plant.paper("decided", "old.md", "2020-03-01")?;
    let out = plant.declare("done")?;
    assert_eq!(
        lines(&out, "    other state "),
        vec!["    other state decided | 2021-09-01 | paper new.md | declared by pat"],
        "{out:?}"
    );
    let second = plant.map.say(
        "bo",
        "app",
        "Line again",
        "Alpha Unit feeds Beta Unit, again",
    )?;
    plant.memory_cable("decided", second, "bo")?;
    let day = plant.map.day(second)?;
    let out = plant.declare("done")?;
    assert_eq!(
        lines(&out, "    other state "),
        vec![format!(
            "    other state decided | {day} | #{second} | declared by bo"
        )],
        "{out:?}"
    );
    let third = plant.map.say(
        "bo",
        "app",
        "Line third",
        "Alpha Unit feeds Beta Unit, third",
    )?;
    let fourth = plant.map.say(
        "bo",
        "app",
        "Line fourth",
        "Alpha Unit feeds Beta Unit, fourth",
    )?;
    plant.memory_cable("trial", third, "ana")?;
    plant.memory_cable("trial", fourth, "bo")?;
    let out = plant.declare("done")?;
    let day = plant.map.day(fourth)?;
    assert!(
        lines(&out, "    other state ").contains(&format!(
            "    other state trial | {day} | #{fourth} | declared by bo"
        )),
        "{out:?}"
    );
    Ok(())
}

// a state that has several live cables of the union comes out once, as one line, not once for each cable.
#[test]
fn a_state_with_several_cables_comes_out_once() -> TestResult {
    let plant = plant()?;
    plant.paper("decided", "one.md", "2020-01-01")?;
    plant.paper("decided", "two.md", "2021-01-01")?;
    let second = plant.map.say(
        "bo",
        "app",
        "Line again",
        "Alpha Unit feeds Beta Unit, again",
    )?;
    plant.memory_cable("decided", second, "bo")?;
    plant.paper("trial", "three.md", "2020-06-01")?;
    plant.paper("trial", "four.md", "2021-06-01")?;
    let out = plant.declare("done")?;
    let states = states_of(&out);
    assert_eq!(states, ["decided", "trial"], "{out:?}");
    Ok(())
}

// the other states come in the order of the list of states, not in the order of their days: each state that is declared, with the
// days of the other two growing along the list and shrinking along it.
#[test]
fn the_other_states_come_in_the_order_of_the_list() -> TestResult {
    for declared in STATES {
        for oldest_first in [true, false] {
            let plant = plant()?;
            let others: Vec<&str> = STATES
                .iter()
                .copied()
                .filter(|state| *state != declared)
                .collect();
            for (position, state) in STATES.iter().copied().enumerate() {
                if state != declared {
                    let year = if oldest_first {
                        2020_usize.saturating_add(position)
                    } else {
                        2030_usize.saturating_sub(position)
                    };
                    plant.paper(state, &format!("{state}.md"), &format!("{year}-05-05"))?;
                }
            }
            let out = plant.declare(declared)?;
            assert_eq!(
                states_of(&out),
                others,
                "declared {declared}, oldest first: {oldest_first}: {out:?}"
            );
        }
    }
    Ok(())
}
