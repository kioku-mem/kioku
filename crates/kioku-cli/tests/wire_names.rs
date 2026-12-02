//! The sides of a cable are named in the phrase: each side is a whole word of the phrase or of the second phrase, by its name or by
//! an alias, without counting capitals or accents; when a side is not named the refusal says which and gives the two ways out.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at};

fn lab() -> Result<Map, Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_thing("app", "Tama", "person", "bo")?;
    map.hand_thing("app", "/srv/labels.db", "data", "bo")?;
    map.hand_things("machine", &[("app", "Rack"), ("app", "Lathe")])?;
    map.hand(
        "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('app', 'Caf\u{e9} Oven', 'cafe oven', 'machine', 'bo')",
    )?;
    Ok(map)
}

// a side is a whole word: Tama is not in Tamara, nor Rack in track, nor in Rack_2 or Tama2 or 2Tama; a name with dots and bars is
// a word, and a bracket, a final point or a possessive does not make a word longer.
#[test]
fn a_side_is_named_as_a_whole_word() -> TestResult {
    let map = lab()?;
    let memory = map.say(
        "bo",
        "app",
        "Intake chat",
        "Tamara uses the lathe. Tama uses /srv/labels.db for reports. The track feeds the lathe. Tama2 uses the lathe. The 2Tama unit sits by the lathe. Rack_2 feeds the lathe. Reports (Tama) go to the lathe. Tama saves to /srv/labels.db. Tama's lathe is old.",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Tama | uses | /srv/labels.db | done | Tama uses /srv/labels.db for reports"],
    )?;
    for (cable, named, other) in [
        (
            "Tama | uses | Lathe | done | Tamara uses the lathe",
            "Tama",
            "Lathe",
        ),
        (
            "Lathe | uses | Tama | done | Tamara uses the lathe",
            "Tama",
            "Lathe",
        ),
        (
            "Rack | uses | Lathe | done | The track feeds the lathe",
            "Rack",
            "Lathe",
        ),
        (
            "Lathe | uses | Rack | done | The track feeds the lathe",
            "Rack",
            "Lathe",
        ),
        (
            "Tama | uses | Lathe | done | Tama2 uses the lathe",
            "Tama",
            "Lathe",
        ),
        (
            "Tama | uses | Lathe | done | The 2Tama unit sits by the lathe",
            "Tama",
            "Lathe",
        ),
        (
            "Rack | uses | Lathe | done | Rack_2 feeds the lathe",
            "Rack",
            "Lathe",
        ),
    ] {
        let out = map.bad_cable("bo", memory, cable, 1)?;
        assert!(out.stderr.contains(named), "{cable}: {out:?}");
        assert!(!out.stderr.contains(other), "{cable}: {out:?}");
    }
    map.cabled(
        "bo",
        memory,
        &[
            "Tama | uses | Lathe | done | Reports (Tama) go to the lathe",
            "Tama | produces | /srv/labels.db | done | Tama saves to /srv/labels.db.",
            "Lathe | marks | Tama | done | Tama's lathe is old.",
        ],
    )?;
    assert_eq!(map.live(memory)?, "4");
    Ok(())
}

// capitals and accents do not count, in the name and in the phrase: a thing without an accent is named in a phrase with one.
#[test]
fn capitals_and_accents_do_not_count_in_the_name_or_in_the_phrase() -> TestResult {
    let map = lab()?;
    map.hand_thing("app", "Cafe Press", "machine", "bo")?;
    let memory = map.say(
        "bo",
        "app",
        "Accent chat",
        "The CAFE OVEN feeds the lathe. Caf\u{e9} Press feeds the lathe",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Cafe Oven | uses | Lathe | done | The CAFE OVEN feeds the lathe"],
    )?;
    map.cabled(
        "bo",
        memory,
        &["Cafe Press | uses | Lathe | done | Caf\u{e9} Press feeds the lathe"],
    )?;
    assert_eq!(map.live(memory)?, "2");
    Ok(())
}

// a side that the phrase does not name is saved by a second phrase that names it, on the left and on the right; when neither side
// is named the refusal says both and gives the two ways out.
#[test]
fn a_second_phrase_names_a_side_and_a_refusal_says_both_sides() -> TestResult {
    let map = lab()?;
    let memory = map.say(
        "bo",
        "app",
        "Intake chat",
        "Tamara uses the lathe. Tama uses /srv/labels.db for reports. The track feeds the lathe. The CAFE OVEN feeds the lathe.",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Tama | produces | Lathe | done | Tamara uses the lathe | Tama uses /srv/labels.db for reports"],
    )?;
    assert_eq!(
        map.text("SELECT phrase || '#' || phrase2 FROM cable")?,
        "Tamara uses the lathe#Tama uses /srv/labels.db for reports"
    );
    map.cabled(
        "bo",
        memory,
        &["Lathe | marks | Tama | done | The track feeds the lathe | Tama uses /srv/labels.db for reports"],
    )?;
    assert_eq!(map.live(memory)?, "2");
    let both = map.bad_cable(
        "bo",
        memory,
        "Tama | marks | Rack | done | The CAFE OVEN feeds the lathe",
        1,
    )?;
    for word in ["Tama", "Rack", "second phrase", "--alias"] {
        assert!(both.stderr.contains(word), "{word}: {both:?}");
    }
    Ok(())
}

// each phrase is looked at on its own: a name split between the end of the first and the start of the second is in neither.
#[test]
fn a_name_split_between_the_two_phrases_is_in_neither() -> TestResult {
    let map = lab()?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let memory = map.say(
        "bo",
        "app",
        "Split chat",
        "Tama makes Pottery and Kiln is broken",
    )?;
    let out = map.bad_cable(
        "bo",
        memory,
        "Tama | uses | Pottery Kiln | done | Tama makes Pottery | Kiln is broken",
        1,
    )?;
    assert!(out.stderr.contains("Pottery Kiln"), "{out:?}");
    Ok(())
}

// an alias names a thing in the phrase, on both sides; an alias that the same order gives names it too and is written with the
// cable.
#[test]
fn an_alias_names_a_side_and_so_does_one_that_the_order_gives() -> TestResult {
    let map = lab()?;
    let lathe = map.thing("app", "lathe", "machine")?;
    let memory = map.say(
        "bo",
        "app",
        "Alias chat",
        "The Cutter spins for Tama. The turning rig sits by the cafe oven.",
    )?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({lathe}, 'The Cutter', 'the cutter', {memory}, 'bo')"
    ))?;
    map.cabled(
        "bo",
        memory,
        &[
            "Lathe | notifies | Tama | done | The Cutter spins for Tama",
            "Tama | notifies | Lathe | done | The Cutter spins for Tama",
        ],
    )?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--alias",
            "Turning Rig = Lathe",
            "--cable",
            "Lathe | part_of | Cafe Oven | done | The turning rig sits by the cafe oven",
        ],
    )?;
    assert_eq!(
        cabling::first_line(&out),
        format!("wired #{memory} | things 0 | cables 1 | retired 0 | aliases 1")
    );
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM thing_alias WHERE plain = 'turning rig' AND thing = {lathe}"
        ))?,
        "1"
    );
    Ok(())
}

// the name rules over an alias: a thing called so and another that has it as an alias are not two things found; an alias that a
// memory of a drawer that the caller does not see gave names nothing for that caller.
#[test]
fn the_name_rules_over_an_alias_and_a_hidden_alias_names_nothing() -> TestResult {
    let map = lab()?;
    map.hand_things("machine", &[("app", "Alpha Rig"), ("app", "Beta Rig")])?;
    let alpha = map.thing("app", "alpha rig", "machine")?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, agent) VALUES ({alpha}, 'Beta Rig', 'beta rig', 'pat')"
    ))?;
    let memory = map.say(
        "bo",
        "app",
        "Rig chat",
        "Beta Rig feeds the lathe on Fridays",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Beta Rig | uses | Lathe | done | Beta Rig feeds the lathe on Fridays"],
    )?;
    let beta = map.thing("app", "beta rig", "machine")?;
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM cable WHERE from_thing = {beta}"
        ))?,
        "1"
    );
    let lathe = map.thing("app", "lathe", "machine")?;
    let yard = map.say(
        "bo",
        "yard",
        "Yard note",
        "Hidden Name is the other name of the Lathe",
    )?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({lathe}, 'Hidden Name', 'hidden name', {yard}, 'bo')"
    ))?;
    let dawn = map.say("bo", "app", "Dawn chat", "Hidden Name feeds Tama at dawn")?;
    for cable in [
        "Hidden Name | uses | Tama | done | Hidden Name feeds Tama at dawn",
        "Lathe | uses | Tama | done | Hidden Name feeds Tama at dawn",
    ] {
        let out = map.bad_cable("tia", dawn, cable, 1)?;
        assert!(!out.all().contains("yard"), "{cable}: {out:?}");
    }
    map.cabled(
        "bo",
        dawn,
        &["Hidden Name | uses | Tama | done | Hidden Name feeds Tama at dawn"],
    )?;
    let dusk = map.say("bo", "app", "Dusk chat", "Tama feeds Hidden Name at dusk")?;
    let hidden = map.bad_cable(
        "tia",
        dusk,
        "Tama | uses | Lathe | done | Tama feeds Hidden Name at dusk",
        1,
    )?;
    assert!(!hidden.all().contains("yard"), "{hidden:?}");
    map.cabled(
        "bo",
        dusk,
        &["Tama | uses | Lathe | done | Tama feeds Hidden Name at dusk"],
    )?;
    Ok(())
}

// several things with one name, of the same kind, are listed by name and kind and the refusal does not ask for the kind; a side
// written with its kind chooses one of two things of the same name and different kinds.
#[test]
fn several_things_of_one_name_are_listed_and_a_kind_chooses() -> TestResult {
    let map = lab()?;
    map.hand_things("machine", &[("app", "Alpha Rig"), ("app", "Beta Rig")])?;
    let alpha = map.thing("app", "alpha rig", "machine")?;
    let beta = map.thing("app", "beta rig", "machine")?;
    for thing in [&alpha, &beta] {
        map.hand(&format!(
            "INSERT INTO thing_alias (thing, alias, plain, agent) VALUES ({thing}, 'Twin', 'twin', 'pat')"
        ))?;
    }
    let memory = map.say("bo", "app", "Twin chat", "Twin feeds the lathe on Mondays")?;
    for cable in [
        "Twin | leads_to | Lathe | done | Twin feeds the lathe on Mondays",
        "Lathe | leads_to | Twin:machine | done | Twin feeds the lathe on Mondays",
    ] {
        let out = map.bad_cable("bo", memory, cable, 1)?;
        assert!(out.stderr.contains("Alpha Rig:machine"), "{out:?}");
        assert!(out.stderr.contains("Beta Rig:machine"), "{out:?}");
        assert!(!out.stderr.to_lowercase().contains("kind"), "{out:?}");
    }
    map.hand_thing("app", "Hinge", "machine", "bo")?;
    map.hand_thing("app", "Hinge", "program", "bo")?;
    let hinge = map.say("bo", "app", "Hinge chat", "Hinge makes the lathe turn")?;
    let both = map.bad_cable(
        "bo",
        hinge,
        "Hinge | uses | Lathe | done | Hinge makes the lathe turn",
        1,
    )?;
    assert!(both.stderr.contains("Hinge:machine"), "{both:?}");
    assert!(both.stderr.contains("Hinge:program"), "{both:?}");
    map.cabled(
        "bo",
        hinge,
        &["Hinge:program | uses | Lathe | done | Hinge makes the lathe turn"],
    )?;
    let chosen = map.thing("app", "hinge", "program")?;
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM cable WHERE from_thing = {chosen}"
        ))?,
        "1"
    );
    Ok(())
}

// a personal alias names a personal thing from a personal memory, and from outside the thing and its alias do not exist and the
// answer says nothing personal.
#[test]
fn a_personal_alias_names_only_from_a_personal_memory() -> TestResult {
    let map = lab()?;
    map.hand_thing("personal", "Vault Key", "data", "ana")?;
    map.hand_thing("personal", "Ledger Box", "paper", "ana")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let names = map.say(
        "ana",
        "personal",
        "Private names",
        "Skeleton Key is the private name of the Vault Key",
    )?;
    let key = map.thing("personal", "vault key", "data")?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({key}, 'Skeleton Key', 'skeleton key', {names}, 'ana')"
    ))?;
    let vault = map.say(
        "ana",
        "personal",
        "Vault chat",
        "The Skeleton Key opens the Ledger Box",
    )?;
    map.cabled(
        "ana",
        vault,
        &["Vault Key | uses | Ledger Box | done | The Skeleton Key opens the Ledger Box"],
    )?;
    let mixed = map.say(
        "bo",
        "app",
        "Mixed chat",
        "The Skeleton Key opens the Pottery Kiln",
    )?;
    for (agent, side) in [
        ("bo", "Vault Key"),
        ("bo", "Skeleton Key"),
        ("ana", "Skeleton Key"),
    ] {
        let out = map.bad_cable(
            agent,
            mixed,
            &format!(
                "{side} | uses | Pottery Kiln | done | The Skeleton Key opens the Pottery Kiln"
            ),
            1,
        )?;
        assert!(!out.all().contains("personal"), "{agent} {side}: {out:?}");
        if side == "Skeleton Key" {
            assert!(!out.all().contains("Vault"), "{agent} {side}: {out:?}");
        }
    }
    Ok(())
}

// a name that starts or ends with a symbol is not looked at on that side: a name that starts with the at sign is named when a
// letter comes before it, and one that ends with a plus is named when a letter comes after it; the side of a letter is still looked
// at, so a letter before the first letter or after the last one does not name it.
#[test]
fn a_name_that_starts_or_ends_with_a_symbol_is_not_looked_at_on_that_side() -> TestResult {
    let map = lab()?;
    map.hand_thing("app", "@acme", "site", "bo")?;
    map.hand_thing("app", "C++", "program", "bo")?;
    let glued = at("the", "acme");
    let memory = map.say(
        "bo",
        "app",
        "Glued names",
        &format!("{glued} account feeds the lathe. The C++compiler feeds the lathe. The x{glued}y account feeds the lathe. And xC++ feed the lathe."),
    )?;
    map.cabled(
        "bo",
        memory,
        &[
            &format!("@acme | uses | Lathe | done | {glued} account feeds the lathe"),
            "C++ | uses | Lathe | done | The C++compiler feeds the lathe",
        ],
    )?;
    assert_eq!(map.live(memory)?, "2");
    let before = map.bad_cable(
        "bo",
        memory,
        "C++ | produces | Lathe | done | xC++ feed the lathe",
        1,
    )?;
    assert!(before.stderr.contains("'C++'"), "{before:?}");
    let after = map.bad_cable(
        "bo",
        memory,
        &format!("@acme | produces | Lathe | done | The x{glued}y account feeds the lathe"),
        1,
    )?;
    assert!(after.stderr.contains("'@acme'"), "{after:?}");
    Ok(())
}

// a name that first comes inside another word and then comes as a whole word is named: the look goes on after the first place.
#[test]
fn a_name_that_comes_first_inside_a_word_and_then_whole_is_named() -> TestResult {
    let map = lab()?;
    let memory = map.say(
        "bo",
        "app",
        "Later names",
        "The track feeds the lathe, and Rack feeds it too. Tamara and Tama use the lathe.",
    )?;
    map.cabled(
        "bo",
        memory,
        &[
            "Rack | uses | Lathe | done | The track feeds the lathe, and Rack feeds it too",
            "Tama | uses | Lathe | done | Tamara and Tama use the lathe",
        ],
    )?;
    assert_eq!(map.live(memory)?, "2");
    Ok(())
}
