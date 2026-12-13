//! `kioku wire --cable`: a cable joins two things with a kind and a state, from a memory, in the name of who says it; each side is
//! a thing that exists or one that the same order names, and a side never makes a thing.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::{first_line, has_whole_line, lines};
use harness::TestResult;
use kioku_core::{CABLE_KINDS, STATES};
use wiring::{Map, at};

const SHOP: &str =
    "Pottery Kiln feeds Glaze Mixer every Tuesday. Pottery Kiln also heats the Drying Room.";

fn shop() -> Result<(Map, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    // saved before the things exist, so that saving wires none of them
    let memory = map.say("bo", "app", "Shop layout", SHOP)?;
    map.hand_things(
        "machine",
        &[("app", "Pottery Kiln"), ("app", "Glaze Mixer")],
    )?;
    map.hand_thing("app", "Drying Room", "site", "bo")?;
    Ok((map, memory))
}

// a cable keeps from, kind, to, state, memory, phrase, the day of the memory and who says it, not confirmed and with no paper; the
// answer has its line and the count; both sides are things that the memory talks about, in the name of who says the cable, and
// a mention that was there does not change its agent.
#[test]
fn a_cable_keeps_all_its_parts_and_both_sides_are_talked_about() -> TestResult {
    let (map, memory) = shop()?;
    let out = map.cabled(
        "bo",
        memory,
        &["Pottery Kiln | part_of | Glaze Mixer | done | Pottery Kiln feeds Glaze Mixer every Tuesday"],
    )?;
    let day = map.day(memory)?;
    assert_eq!(
        first_line(&out),
        format!("wired #{memory} | things 0 | cables 1 | retired 0 | aliases 0")
    );
    assert!(
        has_whole_line(
            &out,
            &format!("  cable Pottery Kiln | part_of | Glaze Mixer | done | {day}")
        ),
        "{out:?}"
    );
    let kiln = map.thing("app", "pottery kiln", "machine")?;
    let mixer = map.thing("app", "glaze mixer", "machine")?;
    let room = map.thing("app", "drying room", "site")?;
    assert_eq!(
        map.text(
            "SELECT kind || '|' || state || '|' || memory || '|' || phrase || '|' || ifnull(phrase2, '-') || '|' || agent \
             || '|' || confirmed || '|' || ifnull(paper, '-') || '|' || (retired_at IS NULL) || '|' || from_thing || '|' \
             || to_thing || '|' || said_on FROM cable"
        )?,
        format!(
            "part_of|done|{memory}|Pottery Kiln feeds Glaze Mixer every Tuesday|-|bo|0|-|1|{kiln}|{mixer}|{day}"
        )
    );
    assert_eq!(map.mention(memory, &kiln)?, "bo|1|-");
    assert_eq!(map.mention(memory, &mixer)?, "bo|1|-");
    map.cabled(
        "ana",
        memory,
        &["Pottery Kiln | uses | Drying Room | decided | Pottery Kiln also heats the Drying Room"],
    )?;
    assert_eq!(
        map.text("SELECT agent || '|' || state FROM cable WHERE kind = 'uses'")?,
        "ana|decided"
    );
    assert_eq!(map.mention(memory, &kiln)?, "bo|1|-");
    assert_eq!(map.mention(memory, &room)?, "ana|1|-");
    Ok(())
}

// every kind of cable and every state of the lists are accepted, one by one.
#[test]
fn every_kind_and_every_state_of_the_lists_are_accepted() -> TestResult {
    let map = Map::new()?;
    map.hand_things("machine", &[("app", "Left Unit"), ("app", "Right Unit")])?;
    let memory = map.say(
        "bo",
        "app",
        "Paired units",
        "Left Unit and Right Unit stand together in the yard shed",
    )?;
    for entry in &CABLE_KINDS {
        map.cabled(
            "bo",
            memory,
            &[&format!(
                "Left Unit | {} | Right Unit | done | Left Unit and Right Unit stand together",
                entry.value
            )],
        )?;
    }
    assert_eq!(
        map.text("SELECT count(DISTINCT kind) FROM cable")?,
        CABLE_KINDS.len().to_string()
    );
    for entry in &STATES {
        map.cabled(
            "bo",
            memory,
            &[&format!(
                "Right Unit | uses | Left Unit | {} | Left Unit and Right Unit stand together",
                entry.value
            )],
        )?;
    }
    assert_eq!(
        map.text("SELECT count(DISTINCT state) FROM cable WHERE kind = 'uses'")?,
        STATES.len().to_string()
    );
    Ok(())
}

// a side of another drawer is written <name>@<drawer> and the answer says it that way; a side of home is written as it is; one
// that lives in another drawer and is written without the @ is refused, with where it is and how to name it.
#[test]
fn a_side_of_another_drawer_or_of_home_is_named_as_a_thing_is() -> TestResult {
    let (map, _) = shop()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    // saved before the crane and the printer exist, so that saving does not wire them
    let memory = map.say(
        "bo",
        "app",
        "Power sharing",
        "Pottery Kiln shares power with Dock Crane and Shared Printer.",
    )?;
    map.hand_thing("yard", "Dock Crane", "machine", "bo")?;
    map.hand_thing(&home, "Shared Printer", "machine", "bo")?;
    let day = map.day(memory)?;
    let crane = map.cabled(
        "bo",
        memory,
        &[&format!(
            "Pottery Kiln | uses | {} | done | Pottery Kiln shares power with Dock Crane",
            at("Dock Crane", "yard")
        )],
    )?;
    assert!(
        has_whole_line(
            &crane,
            &format!(
                "  cable Pottery Kiln | uses | {} | done | {day}",
                at("Dock Crane", "yard")
            )
        ),
        "{crane:?}"
    );
    let printer = map.cabled(
        "bo",
        memory,
        &["Pottery Kiln | uses | Shared Printer | done | Pottery Kiln shares power with Dock Crane and Shared Printer"],
    )?;
    assert!(
        has_whole_line(
            &printer,
            &format!("  cable Pottery Kiln | uses | Shared Printer@{home} | done | {day}")
        ),
        "{printer:?}"
    );
    let printer_id = map.thing(&home, "shared printer", "machine")?;
    assert_eq!(map.mention(memory, &printer_id)?, "bo|1|-");
    let refused = map.bad_cable(
        "bo",
        memory,
        "Pottery Kiln | marks | Dock Crane | done | Pottery Kiln shares power with Dock Crane",
        1,
    )?;
    assert!(
        refused.stderr.contains(&at("Dock Crane", "yard")),
        "{refused:?}"
    );
    Ok(())
}

// a side that does not exist is not made: the refusal names it and says to name it with --thing in the same order; a side that
// the same order names with --thing is a thing of the memory said by hand, wherever --thing stands on the line.
#[test]
fn a_side_is_never_made_but_the_same_order_can_name_it() -> TestResult {
    let (map, _) = shop()?;
    let memory = map.say(
        "bo",
        "app",
        "Machine room",
        "Ghost Unit leans on Pottery Kiln. Fresh Lathe draws power from Pottery Kiln. Spare Press waits near Pottery Kiln.",
    )?;
    let refused = map.bad_cable(
        "bo",
        memory,
        "Ghost Unit | uses | Pottery Kiln | done | Ghost Unit leans on Pottery Kiln",
        1,
    )?;
    assert!(refused.stderr.contains("Ghost Unit"), "{refused:?}");
    assert!(refused.stderr.contains("--thing"), "{refused:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'ghost unit'")?,
        "0"
    );
    let said = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Fresh Lathe:machine",
            "--cable",
            "Fresh Lathe | uses | Pottery Kiln | done | Fresh Lathe draws power from Pottery Kiln",
        ],
    )?;
    assert_eq!(
        first_line(&said),
        format!("wired #{memory} | things 1 | cables 1 | retired 0 | aliases 0")
    );
    let lathe = map.thing("app", "fresh lathe", "machine")?;
    assert_eq!(map.mention(memory, &lathe)?, "bo|0|-");
    map.wired(
        "bo",
        memory,
        &[
            "--cable",
            "Spare Press | depends_on | Pottery Kiln | done | Spare Press waits near Pottery Kiln",
            "--thing",
            "Spare Press:machine",
        ],
    )?;
    assert_eq!(map.live(memory)?, "2");
    Ok(())
}

// a kind that is written on a side only filters: it does not give a kind to a thing that has none, and a thing without a kind is
// a side by its name alone.
#[test]
fn a_kind_on_a_side_never_gives_a_kind_to_a_thing_without_one() -> TestResult {
    let (map, _) = shop()?;
    map.hand_thing("app", "Kindless Rig", "", "bo")?;
    map.hand_thing("app", "Zed Unit", "machine", "bo")?;
    let memory = map.say("bo", "app", "Rig notes", "Kindless Rig leans on Zed Unit.")?;
    map.bad_cable(
        "bo",
        memory,
        "Kindless Rig:machine | uses | Zed Unit | done | Kindless Rig leans on Zed Unit",
        1,
    )?;
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'kindless rig' AND kind IS NULL")?,
        "1"
    );
    map.cabled(
        "bo",
        memory,
        &["Kindless Rig | uses | Zed Unit | done | Kindless Rig leans on Zed Unit"],
    )?;
    assert_eq!(map.live(memory)?, "1");
    Ok(())
}

// a cable never joins a thing with itself, not even by another name or by an alias that the same order gives; the refusal says
// itself and leaves nothing written, not even the alias.
#[test]
fn a_cable_never_joins_a_thing_with_itself() -> TestResult {
    let (map, _) = shop()?;
    let memory = map.say(
        "bo",
        "app",
        "Oven names",
        "Big Oven is another name for Pottery Kiln",
    )?;
    let same = map.bad_cable(
        "bo",
        memory,
        "Pottery Kiln | uses | pottery kiln | done | Pottery Kiln",
        1,
    )?;
    assert!(
        same.stderr.contains("cannot be joined with itself"),
        "{same:?}"
    );
    assert!(!same.stderr.contains("database"), "{same:?}");
    let aliased = map.rejected(
        "bo",
        memory,
        &[
            "--alias",
            "Big Oven = Pottery Kiln",
            "--cable",
            "Pottery Kiln | uses | Big Oven | done | Big Oven is another name for Pottery Kiln",
        ],
        1,
    )?;
    assert!(
        aliased.stderr.contains("cannot be joined with itself"),
        "{aliased:?}"
    );
    assert!(!aliased.stderr.contains("database"), "{aliased:?}");
    assert_eq!(map.text("SELECT count(*) FROM thing_alias")?, "0");
    Ok(())
}

// --here belongs to --thing: a side never makes or adopts, so with --here a side is still the thing of home that exists.
#[test]
fn here_does_not_change_a_side() -> TestResult {
    let (map, _) = shop()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing(&home, "Shared Printer", "machine", "bo")?;
    let memory = map.say(
        "bo",
        "app",
        "Hoist notes",
        "Local Hoist uses Shared Printer for labels and produces tags for Shared Printer",
    )?;
    let first = map.wired(
        "bo",
        memory,
        &[
            "--here",
            "--thing",
            "Local Hoist:machine",
            "--cable",
            "Local Hoist | uses | Shared Printer | done | Local Hoist uses Shared Printer for labels",
        ],
    )?;
    assert_eq!(
        first_line(&first),
        format!("wired #{memory} | things 1 | cables 1 | retired 0 | aliases 0")
    );
    assert_eq!(lines(&first, "  cable ").len(), 1);
    assert!(
        first.stdout.contains(&format!("Shared Printer@{home}")),
        "{first:?}"
    );
    let second = map.wired(
        "bo",
        memory,
        &[
            "--here",
            "--cable",
            "Local Hoist | produces | Shared Printer:machine | done | Local Hoist uses Shared Printer for labels and produces tags for Shared Printer",
        ],
    )?;
    assert!(
        second.stdout.contains(&format!("Shared Printer@{home}")),
        "{second:?}"
    );
    let retired = map.wired(
        "bo",
        memory,
        &[
            "--here",
            "--retire",
            "Local Hoist | produces | Shared Printer",
        ],
    )?;
    assert_eq!(
        first_line(&retired),
        format!("wired #{memory} | things 0 | cables 0 | retired 1 | aliases 0")
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'shared printer'")?,
        "1"
    );
    Ok(())
}
