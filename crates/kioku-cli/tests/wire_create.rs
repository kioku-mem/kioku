//! `kioku wire` with `--thing`: a thing that does not exist is made in the drawer of the memory with its kind, the mention is
//! written in the name of who declares, a name that exists is used whatever its capitals, and what is badly written or cannot
//! be done leaves nothing written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, has_line};

// a thing with a kind is made in the drawer of the memory, with its plain form, at no hand but the one that declared, and the
// answer says what was done.
#[test]
fn a_thing_with_a_kind_is_made_in_the_drawer_of_the_memory() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let out = map.wired("bo", memory, &["--thing", "Pottery Kiln:machine"])?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("wired #{memory} | things 1 | cables 0 | retired 0 | aliases 0").as_str())
    );
    assert!(
        has_line(&out, "  thing ", &["Pottery Kiln", "| new", "| machine"]),
        "{out:?}"
    );
    assert_eq!(
        map.text("SELECT drawer || '|' || name || '|' || plain || '|' || kind || '|' || fixed || '|' || agent FROM thing")?,
        "app|Pottery Kiln|pottery kiln|machine|0|bo"
    );
    let thing = map.thing("app", "pottery kiln", "machine")?;
    assert_eq!(map.mention(memory, &thing)?, "bo|0|-");
    assert_eq!(out.stderr, "");
    Ok(())
}

// the answer does not say the drawer of a thing that is in the drawer of the memory, and calls a thing with no kind so.
#[test]
fn the_answer_leaves_out_the_drawer_of_the_memory_and_says_no_kind() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Notes")?;
    let out = map.wired("bo", memory, &["--thing", "Wheel:machine"])?;
    assert!(
        out.stdout.contains("  thing Wheel | new | machine\n"),
        "{out:?}"
    );
    let saved = map.sandbox.kioku(&[
        "save", "--drawer", "app", "--kind", "lesson", "--thing", "Slip", "--", "T", "B",
    ]);
    assert_eq!(saved.agent("bo").run()?.code, 0);
    let again = map.save("bo", "app", "More notes")?;
    let used = map.wired("bo", again, &["--thing", "Slip"])?;
    assert!(
        used.stdout.contains("  thing Slip | used | no kind\n"),
        "{used:?}"
    );
    Ok(())
}

// a name without a kind that does not exist asks for the kind and writes nothing; so do a memory that does not exist, a
// kind out of the list and an order with nothing to say.
#[test]
fn what_cannot_be_made_is_refused_and_leaves_nothing_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let out = map.refused("bo", memory, &["--thing", "Glaze Room"], 1)?;
    assert!(
        out.stderr.contains("Glaze Room") && out.stderr.contains("kind"),
        "{out:?}"
    );
    assert!(
        out.stderr.contains("machine") && out.stderr.contains("person"),
        "{out:?}"
    );
    let missing = map.refused("bo", 99999, &["--thing", "Ghost Unit:machine"], 1)?;
    assert!(missing.stderr.contains("no memory #99999"), "{missing:?}");
    map.refused("bo", memory, &[], 2)?;
    let bad = map.refused("bo", memory, &["--thing", "Gadget:machin"], 2)?;
    assert!(
        bad.stderr.contains("machin") && bad.stderr.contains("machine"),
        "{bad:?}"
    );
    Ok(())
}

// all or nothing: a good thing and a bad one leave not even the good one.
#[test]
fn a_good_thing_and_a_bad_one_leave_not_even_the_good_one() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.refused(
        "bo",
        memory,
        &["--thing", "Valid Thing:machine", "--thing", "Missing Kind"],
        1,
    )?;
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "0");
    map.refused(
        "bo",
        memory,
        &["--thing", "Valid Thing:machine", "--thing", "Odd:machin"],
        2,
    )?;
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "0");
    Ok(())
}

// a name that exists is used whatever its capitals and its accents, with or without the kind, and no second thing is made.
#[test]
fn a_name_that_exists_is_used_whatever_its_capitals_and_accents() -> TestResult {
    let map = Map::new()?;
    let first = map.save("bo", "app", "Kiln schedule")?;
    let second = map.save("bo", "app", "Glaze tests")?;
    map.wired("bo", first, &["--thing", "Pottery Kiln:machine"])?;
    let thing = map.thing("app", "pottery kiln", "machine")?;
    let out = map.wired("bo", second, &["--thing", "pottery KILN"])?;
    assert!(
        has_line(&out, "  thing Pottery Kiln", &["| used", "machine"]),
        "{out:?}"
    );
    let typed = map.wired("bo", second, &["--thing", "pottery kiln:machine"])?;
    assert!(has_line(&typed, "  thing ", &["| used"]), "{typed:?}");
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "1");
    assert_eq!(map.mention(second, &thing)?, "bo|0|-");
    map.wired("bo", first, &["--thing", "Caf\u{e9} Oven:machine"])?;
    let accent = map.wired("bo", second, &["--thing", "CAFE oven"])?;
    assert!(has_line(&accent, "  thing ", &["| used"]), "{accent:?}");
    assert_eq!(
        map.text("SELECT plain FROM thing WHERE name = 'Caf\u{e9} Oven'")?,
        "cafe oven"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "2");
    Ok(())
}

// a mention that was written by hand is not changed by another agent that says it again, and nothing is counted twice; the
// mention of a memory of another agent is in the name of who declares.
#[test]
fn a_mention_that_was_written_is_not_changed() -> TestResult {
    let map = Map::new()?;
    let first = map.save("bo", "app", "Kiln schedule")?;
    let other = map.save("bo", "app", "Shed notes")?;
    map.wired("bo", first, &["--thing", "Pottery Kiln:machine"])?;
    let thing = map.thing("app", "pottery kiln", "machine")?;
    let again = map.wired("ana", first, &["--thing", "pottery kiln"])?;
    assert!(
        again
            .stdout
            .starts_with(&format!("wired #{first} | things 1 |")),
        "{again:?}"
    );
    assert_eq!(map.mention(first, &thing)?, "bo|0|-");
    map.wired("ana", other, &["--thing", "pottery kiln"])?;
    assert_eq!(map.mention(other, &thing)?, "ana|0|-");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "2");
    Ok(())
}

// several things in one order, each with its line; the same thing named twice is one thing and one mention.
#[test]
fn the_same_thing_named_twice_in_an_order_is_one_thing_and_one_mention() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Shed notes")?;
    let out = map.wired(
        "bo",
        memory,
        &["--thing", "Wheel:machine", "--thing", "Slip:data"],
    )?;
    assert!(
        out.stdout
            .starts_with(&format!("wired #{memory} | things 2 |")),
        "{out:?}"
    );
    assert!(
        has_line(&out, "  thing Wheel", &["| new", "machine"]),
        "{out:?}"
    );
    assert!(
        has_line(&out, "  thing Slip", &["| new", "data"]),
        "{out:?}"
    );
    let twice = map.wired(
        "bo",
        memory,
        &["--thing", "Tongs:machine", "--thing", "tongs"],
    )?;
    assert!(
        twice
            .stdout
            .starts_with(&format!("wired #{memory} | things 1 |")),
        "{twice:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'tongs'")?,
        "1"
    );
    let tongs = map.thing("app", "tongs", "machine")?;
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM mention WHERE thing = {tongs}"
        ))?,
        "1"
    );
    assert_eq!(
        twice
            .stdout
            .lines()
            .filter(|line| line.starts_with("  thing "))
            .count(),
        1
    );
    Ok(())
}

// the name is stored as it was written, an apostrophe is a letter, and 200 letters are allowed.
#[test]
fn the_name_is_stored_as_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Shed notes")?;
    map.wired("bo", memory, &["--thing", "Smith's Anvil:machine"])?;
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE name = 'Smith''s Anvil'")?,
        "1"
    );
    let long = "a".repeat(200);
    map.wired("bo", memory, &["--thing", &format!("{long}:machine")])?;
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE length(name) = 200")?,
        "1"
    );
    Ok(())
}

// a name that the database does not hold is badly written: a control character, more than 200 letters, a plain form that is
// empty or too long, and an empty kind; the answer holds no control character and nothing is written.
#[test]
fn a_name_that_the_database_does_not_hold_is_badly_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Shed notes")?;
    let long = "a".repeat(201);
    let wide = "\u{fb00}".repeat(101);
    for name in [
        "Bad\nName:machine".to_owned(),
        "Tab\there:machine".to_owned(),
        format!("{long}:machine"),
        "\"\":machine".to_owned(),
        "\u{ab}\u{bb}:machine".to_owned(),
        format!("{wide}:machine"),
        "Kiln:".to_owned(),
        String::new(),
    ] {
        let out = map.refused("bo", memory, &["--thing", &name], 2)?;
        assert!(
            !out.stderr.contains(&long),
            "the answer repeats the name: {out:?}"
        );
    }
    let alias_long = format!("{long} = Pottery Kiln");
    map.refused("bo", memory, &["--alias", &alias_long], 2)?;
    Ok(())
}

// the lines of the things come in the order that the things were written, not in alphabetical order.
#[test]
fn the_lines_of_the_things_come_in_the_order_they_were_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Shed notes")?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Zebra Crane:machine",
            "--thing",
            "Anvil:machine",
            "--thing",
            "Mallet:machine",
        ],
    )?;
    let names: Vec<&str> = out
        .stdout
        .lines()
        .filter_map(|line| line.strip_prefix("  thing "))
        .filter_map(|rest| rest.split(" |").next())
        .collect();
    assert_eq!(names, ["Zebra Crane", "Anvil", "Mallet"], "{out:?}");
    Ok(())
}
