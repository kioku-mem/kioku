//! Saying a cable again: it is not written twice and the answer says `already there`; with another state or by another agent it is a
//! new cable; and under a cable the answer shows the same union alive in another state.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::{first_line, lines};
use harness::TestResult;
use wiring::{Map, at};

fn units() -> Result<(Map, [String; 3]), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_things(
        "machine",
        &[
            ("app", "Alpha Unit"),
            ("app", "Beta Unit"),
            ("app", "Gamma Unit"),
        ],
    )?;
    let ids = [
        map.thing("app", "alpha unit", "machine")?,
        map.thing("app", "beta unit", "machine")?,
        map.thing("app", "gamma unit", "machine")?,
    ];
    Ok((map, ids))
}

fn counts(memory: i64, cables: usize) -> String {
    format!("wired #{memory} | things 0 | cables {cables} | retired 0 | aliases 0")
}

const FEEDS: &str = "Alpha Unit | uses | Beta Unit | done | Alpha Unit feeds Beta Unit";

// the same cable again is not written, is not counted, keeps its phrase and its mentions, and its line says it is already there; a
// cable that was new in the same order is counted once; another phrase of the same memory is the same cable.
#[test]
fn the_same_cable_again_is_already_there() -> TestResult {
    let (map, _) = units()?;
    let memory = map.say(
        "bo",
        "app",
        "Line notes",
        "Alpha Unit feeds Beta Unit. Alpha Unit may also feed Beta Unit later. Beta Unit waits for Gamma Unit.",
    )?;
    let first = map.cabled("bo", memory, &[FEEDS])?;
    assert_eq!(first_line(&first), counts(memory, 1));
    assert!(!first.stdout.contains("already there"), "{first:?}");
    let again = map.cabled("bo", memory, &[FEEDS])?;
    assert_eq!(first_line(&again), counts(memory, 0));
    assert!(
        lines(&again, "  cable ")
            .iter()
            .any(|line| line.contains("Alpha Unit") && line.ends_with("| already there")),
        "{again:?}"
    );
    assert_eq!(map.text("SELECT count(*) FROM cable")?, "1");
    // saving wired the three units its text names
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory}"
        ))?,
        "3"
    );
    let other = map.cabled(
        "bo",
        memory,
        &["Alpha Unit | uses | Beta Unit | done | Alpha Unit may also feed Beta Unit later"],
    )?;
    assert_eq!(first_line(&other), counts(memory, 0));
    assert_eq!(
        map.text("SELECT phrase FROM cable")?,
        "Alpha Unit feeds Beta Unit"
    );
    let mixed = map.cabled(
        "bo",
        memory,
        &[
            FEEDS,
            "Beta Unit | uses | Gamma Unit | done | Beta Unit waits for Gamma Unit",
        ],
    )?;
    assert_eq!(first_line(&mixed), counts(memory, 1));
    assert_eq!(
        mixed.stdout.matches("already there").count(),
        1,
        "{mixed:?}"
    );
    assert_eq!(map.text("SELECT count(*) FROM cable")?, "2");
    Ok(())
}

// the same union in another state is a new cable and the answer shows the other one under it; the same by another agent is a new
// cable of that agent and is not already there, while the mentions that were there stay with their agent.
#[test]
fn another_state_and_another_agent_are_new_cables() -> TestResult {
    let (map, _) = units()?;
    let memory = map.say(
        "bo",
        "app",
        "Line notes",
        "Alpha Unit feeds Beta Unit. Beta Unit waits for Gamma Unit.",
    )?;
    map.cabled("bo", memory, &[FEEDS])?;
    let trial = map.cabled(
        "bo",
        memory,
        &["Alpha Unit | uses | Beta Unit | trial | Alpha Unit feeds Beta Unit"],
    )?;
    assert_eq!(first_line(&trial), counts(memory, 1));
    assert!(!trial.stdout.contains("already there"), "{trial:?}");
    let others = lines(&trial, "    other state ");
    assert_eq!(others.len(), 1, "{trial:?}");
    assert!(
        others.iter().all(|line| line.contains("done")
            && line.contains(&format!("#{memory}"))
            && line.contains("bo")),
        "{trial:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE kind = 'uses'")?,
        "2"
    );
    let again = map.cabled(
        "bo",
        memory,
        &["Alpha Unit | uses | Beta Unit | trial | Alpha Unit feeds Beta Unit"],
    )?;
    assert!(again.stdout.contains("| already there"), "{again:?}");
    let by_other = map.cabled("ana", memory, &[FEEDS])?;
    assert_eq!(first_line(&by_other), counts(memory, 1));
    assert!(!by_other.stdout.contains("already there"), "{by_other:?}");
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM cable WHERE kind = 'uses' AND state = 'done' AND memory = {memory}"
        ))?,
        "2"
    );
    // saving wired the three units its text names
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory} AND agent = 'bo'"
        ))?,
        "3"
    );
    Ok(())
}

// the other state comes from another memory that is current, or from a paper, and the newest of each state; it does not come from a
// memory that was replaced, from the union the other way round or from the same state.
#[test]
fn the_other_state_is_shown_from_a_current_memory_or_a_paper() -> TestResult {
    let (map, [alpha, beta, gamma]) = units()?;
    let first = map.say(
        "bo",
        "app",
        "Line notes",
        "Alpha Unit feeds Beta Unit. Beta Unit waits for Gamma Unit.",
    )?;
    let plan = map.say(
        "bo",
        "app",
        "Line plan",
        "Alpha Unit feeds Beta Unit as of today. Gamma Unit uses Beta Unit.",
    )?;
    let old = map.say(
        "bo",
        "app",
        "Old line",
        "Alpha Unit feeds Beta Unit in the old plant. Beta Unit moves Gamma Unit.",
    )?;
    let again = map.say(
        "bo",
        "app",
        "Line again",
        "Alpha Unit feeds Beta Unit, says the note",
    )?;
    map.hand_cable((&alpha, "uses", &beta, "decided"), plan, "bo")?;
    let said = map.cabled(
        "bo",
        again,
        &["Alpha Unit | uses | Beta Unit | done | Alpha Unit feeds Beta Unit"],
    )?;
    assert!(
        lines(&said, "    other state ")
            .iter()
            .any(|line| line.contains("decided") && line.contains(&format!("#{plan}"))),
        "{said:?}"
    );
    map.hand_cable((&beta, "uses", &gamma, "trial"), old, "bo")?;
    let replaced = map
        .sandbox
        .kioku(&[
            "supersede",
            &old.to_string(),
            "--reason",
            "closed",
            "Old line, closed",
            "Alpha Unit feeds Beta Unit no more. Beta Unit moves Gamma Unit no more.",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(replaced.code, 0, "{replaced:?}");
    map.hand_cable((&gamma, "uses", &beta, "trial"), plan, "bo")?;
    map.hand(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({beta}, 'uses', {gamma}, 'decided', 'plan.md', 'a phrase of the paper', '2026-06-10', 'pat')"
    ))?;
    let out = map.cabled(
        "ana",
        first,
        &["Beta Unit | uses | Gamma Unit | done | Beta Unit waits for Gamma Unit"],
    )?;
    let others = lines(&out, "    other state ");
    assert_eq!(others.len(), 1, "{out:?}");
    assert!(
        others.iter().all(|line| line.contains("decided")
            && line.contains("plan.md")
            && line.contains("pat")),
        "{out:?}"
    );
    Ok(())
}

// the other state is looked at as the caller may see it: a memory of a drawer that a tied agent does not see, and a personal one
// when the memory is not personal, do not come out; a personal memory sees its own and the rest.
#[test]
fn the_other_state_only_comes_from_what_the_caller_may_see() -> TestResult {
    let (map, _) = units()?;
    map.hand_things("machine", &[("app", "Omega Unit"), ("app", "Sigma Unit")])?;
    let omega = map.thing("app", "omega unit", "machine")?;
    let sigma = map.thing("app", "sigma unit", "machine")?;
    let work = map.say("bo", "app", "Omega plan", "Omega Unit feeds Sigma Unit")?;
    let yard = map.say(
        "bo",
        "yard",
        "Yard plan",
        "Omega Unit feeds Sigma Unit in the yard",
    )?;
    let again = map.say(
        "bo",
        "app",
        "Omega again",
        "Omega Unit feeds Sigma Unit, again",
    )?;
    let private = map.say(
        "ana",
        "personal",
        "Private plan",
        "Omega Unit feeds Sigma Unit in private",
    )?;
    let twice = map.say(
        "ana",
        "personal",
        "Private plan two",
        "Omega Unit feeds Sigma Unit in private, twice",
    )?;
    map.hand_cable((&omega, "uses", &sigma, "decided"), yard, "bo")?;
    map.hand_cable((&omega, "uses", &sigma, "trial"), private, "ana")?;
    let cable = "Omega Unit | uses | Sigma Unit | done | Omega Unit feeds Sigma Unit";
    let tied = map.cabled("tia", work, &[cable])?;
    assert!(!tied.stdout.contains("other state"), "{tied:?}");
    let seen = map.cabled("bo", work, &[cable])?;
    assert_eq!(lines(&seen, "    other state ").len(), 1, "{seen:?}");
    assert!(seen.stdout.contains(&format!("#{yard}")), "{seen:?}");
    assert!(!seen.stdout.contains(&format!("#{private}")), "{seen:?}");
    let ana = map.cabled(
        "ana",
        again,
        &["Omega Unit | uses | Sigma Unit | done | Omega Unit feeds Sigma Unit, again"],
    )?;
    assert!(!ana.stdout.contains(&format!("#{private}")), "{ana:?}");
    let own = map.cabled(
        "ana",
        twice,
        &[&format!(
            "{} | uses | {} | done | Omega Unit feeds Sigma Unit in private, twice",
            at("Omega Unit", "app"),
            at("Sigma Unit", "app")
        )],
    )?;
    let others = lines(&own, "    other state ");
    assert!(
        others
            .iter()
            .any(|line| line.contains("trial") && line.contains(&format!("#{private}"))),
        "{own:?}"
    );
    assert!(
        others
            .iter()
            .any(|line| line.contains("decided") && line.contains(&format!("#{yard}"))),
        "{own:?}"
    );
    Ok(())
}

// the same failing thing, named apart and inside a cable or in two cables, is refused once.
#[test]
fn a_thing_that_fails_by_two_ways_is_told_once() -> TestResult {
    let (map, _) = units()?;
    map.hand_thing("yard", "Dock Crane", "machine", "bo")?;
    let memory = map.say(
        "bo",
        "app",
        "Crane talk",
        "Dock Crane lifts Alpha Unit. Dock Crane powers Beta Unit.",
    )?;
    let apart = map.rejected(
        "bo",
        memory,
        &[
            "--thing",
            "Dock Crane",
            "--cable",
            "Dock Crane | uses | Alpha Unit | done | Dock Crane lifts Alpha Unit",
        ],
        1,
    )?;
    assert_eq!(apart.stderr.matches("kioku: ").count(), 1, "{apart:?}");
    let two = map.rejected(
        "bo",
        memory,
        &[
            "--cable",
            "Dock Crane | uses | Alpha Unit | done | Dock Crane lifts Alpha Unit",
            "--cable",
            "Dock Crane | uses | Beta Unit | done | Dock Crane powers Beta Unit",
        ],
        1,
    )?;
    assert_eq!(two.stderr.matches("kioku: ").count(), 1, "{two:?}");
    Ok(())
}
