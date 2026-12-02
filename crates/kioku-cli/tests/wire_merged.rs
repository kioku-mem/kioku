//! A thing that was merged into another keeps its name and its kind and is never a side of a cable: in the drawer of the memory, in
//! `home`, in a drawer written with `@` and, from a personal memory, in the personal drawer. The answer says the one that stays only
//! when the caller sees it, and no answer names what the caller does not see.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at};

fn merge(map: &Map, from: (&str, &str), into: (&str, &str)) -> TestResult {
    let old = map.thing(from.0, from.1, "machine")?;
    let new = map.thing(into.0, into.1, "machine")?;
    map.hand(&format!(
        "UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = {new} WHERE id = {old}"
    ))
}

fn pair() -> Result<(Map, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_things("machine", &[("app", "Beta Unit")])?;
    let memory = map.say(
        "bo",
        "app",
        "Merged notes",
        "Old Kiln feeds Beta Unit. Old Printer feeds Beta Unit. Old Crane feeds Beta Unit. Old Key feeds Beta Unit.",
    )?;
    Ok((map, memory))
}

fn cable(from: &str) -> String {
    format!(
        "{from} | uses | Beta Unit | done | {} feeds Beta Unit",
        from.split('@').next().unwrap_or("")
    )
}

// in the drawer of the memory: a side that was merged is refused, the answer says that it was merged and which one stays, and
// the same for what the merged thing was merged into at the end of a chain; nothing is written.
#[test]
fn a_side_that_was_merged_in_the_drawer_of_the_memory_is_refused() -> TestResult {
    let (map, memory) = pair()?;
    map.hand_things(
        "machine",
        &[
            ("app", "Old Kiln"),
            ("app", "Middle Kiln"),
            ("app", "New Kiln"),
        ],
    )?;
    merge(&map, ("app", "old kiln"), ("app", "middle kiln"))?;
    merge(&map, ("app", "middle kiln"), ("app", "new kiln"))?;
    let out = map.bad_cable("bo", memory, &cable("Old Kiln"), 1)?;
    assert!(out.stderr.contains("was merged"), "{out:?}");
    assert!(out.stderr.contains("New Kiln"), "{out:?}");
    let retire = map.bad_retire("bo", memory, "Old Kiln | uses | Beta Unit", 1)?;
    assert!(retire.stderr.contains("was merged"), "{retire:?}");
    let made = map.rejected("bo", memory, &["--thing", "Old Kiln:machine"], 1)?;
    assert!(made.stderr.contains("was merged"), "{made:?}");
    Ok(())
}

// in home, which the caller sees: the same refusal, with the survivor; a thing made with the name and the kind of one that was
// merged in home is refused too, and so is a name that is the same without a kind.
#[test]
fn a_side_that_was_merged_in_home_is_refused() -> TestResult {
    let (map, memory) = pair()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_things("machine", &[(&home, "Old Printer"), (&home, "New Printer")])?;
    merge(&map, (&home, "old printer"), (&home, "new printer"))?;
    let out = map.bad_cable("bo", memory, &cable("Old Printer"), 1)?;
    assert!(out.stderr.contains("was merged"), "{out:?}");
    assert!(out.stderr.contains("New Printer"), "{out:?}");
    let made = map.rejected("bo", memory, &["--thing", "Old Printer:machine"], 1)?;
    assert!(made.stderr.contains("was merged"), "{made:?}");
    let tied = map.bad_cable("tia", memory, &cable("Old Printer"), 1)?;
    assert!(!tied.all().contains("merged"), "{tied:?}");
    assert!(!tied.all().contains("New Printer"), "{tied:?}");
    Ok(())
}

// in a drawer written with an at sign: the same refusal, and to an agent tied to the drawer of the memory the drawer is one that
// does not exist, with no word of what merged or what stays.
#[test]
fn a_side_that_was_merged_in_a_drawer_written_with_at_is_refused() -> TestResult {
    let (map, memory) = pair()?;
    map.hand_things("machine", &[("yard", "Old Crane"), ("yard", "New Crane")])?;
    merge(&map, ("yard", "old crane"), ("yard", "new crane"))?;
    let side = at("Old Crane", "yard");
    let out = map.bad_cable("bo", memory, &cable(&side), 1)?;
    assert!(out.stderr.contains("was merged"), "{out:?}");
    assert!(out.stderr.contains("New Crane"), "{out:?}");
    let tied = map.bad_cable("tia", memory, &cable(&side), 1)?;
    assert!(!tied.stderr.contains("merged"), "{tied:?}");
    assert!(!tied.stderr.contains("New Crane"), "{tied:?}");
    Ok(())
}

// the one that stays is said only when the caller sees where it is: to the agent tied to `app`, a thing of `app` that was merged
// into one of `yard` is merged into another thing, and nothing more.
#[test]
fn the_one_that_stays_is_said_only_to_who_sees_it() -> TestResult {
    let (map, memory) = pair()?;
    map.hand_things("machine", &[("app", "Old Kiln"), ("yard", "New Kiln")])?;
    merge(&map, ("app", "old kiln"), ("yard", "new kiln"))?;
    let seen = map.bad_cable("bo", memory, &cable("Old Kiln"), 1)?;
    assert!(seen.stderr.contains("New Kiln"), "{seen:?}");
    let tied = map.bad_cable("tia", memory, &cable("Old Kiln"), 1)?;
    assert!(
        tied.stderr.contains("was merged into another thing"),
        "{tied:?}"
    );
    assert!(!tied.stderr.contains("New Kiln"), "{tied:?}");
    assert!(!tied.stderr.contains("yard"), "{tied:?}");
    Ok(())
}

// from a personal memory the personal drawer is looked at too: a personal side that was merged is refused and says the one that
// stays to who may see it; from a memory that is not personal, what is personal is not looked at and nothing of it is said.
#[test]
fn a_personal_side_that_was_merged_is_refused_from_a_personal_memory_only() -> TestResult {
    let (map, _) = pair()?;
    map.hand_thing("personal", "Old Key", "machine", "ana")?;
    map.hand_thing("personal", "New Key", "machine", "ana")?;
    let private = map.say(
        "ana",
        "personal",
        "Private notes",
        "Old Key feeds Beta Unit in private",
    )?;
    merge(&map, ("personal", "old key"), ("personal", "new key"))?;
    let out = map.bad_cable("ana", private, &cable("Old Key"), 1)?;
    assert!(out.stderr.contains("was merged"), "{out:?}");
    assert!(out.stderr.contains("New Key"), "{out:?}");
    let shared = map.say("bo", "app", "Shared notes", "Old Key feeds Beta Unit")?;
    let other = map.bad_cable("bo", shared, &cable("Old Key"), 1)?;
    assert!(!other.all().contains("merged"), "{other:?}");
    assert!(!other.all().contains("New Key"), "{other:?}");
    assert!(!other.all().contains("personal"), "{other:?}");
    Ok(())
}
