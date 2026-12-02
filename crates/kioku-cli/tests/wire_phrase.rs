//! The phrase of a cable: it is copied as it is from the title or the text of the memory, it may hold the bar, a second phrase can be
//! added, and a phrase that is not there refuses the whole order and is the only one that the refusal names.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::Map;

fn plant() -> Result<Map, Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_things(
        "machine",
        &[("app", "Pottery Kiln"), ("app", "Glaze Mixer")],
    )?;
    map.hand(
        "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('app', 'Smith''s Lathe', 'smith''s lathe', 'machine', 'bo')",
    )?;
    map.hand_thing("app", "Drying Room", "site", "bo")?;
    Ok(map)
}

fn phrases(map: &Map, memory: i64) -> Result<String, Box<dyn std::error::Error>> {
    map.text(&format!(
        "SELECT ifnull(group_concat(phrase || '#' || ifnull(phrase2, '-'), ';'), '') FROM cable WHERE memory = {memory}"
    ))
}

// all that follows the state is one phrase when the memory has all of it, bars included; the phrase may be the title, and an
// apostrophe is part of the phrase.
#[test]
fn a_phrase_may_hold_a_bar_be_the_title_and_hold_an_apostrophe() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Workshop notes",
        "Firing: Pottery Kiln heats the Drying Room | and more.\nGlaze Mixer serves Pottery Kiln on Tuesdays. Smith's lathe stands near Glaze Mixer.",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Pottery Kiln | uses | Drying Room | done | Firing: Pottery Kiln heats the Drying Room | and more."],
    )?;
    assert_eq!(
        phrases(&map, memory)?,
        "Firing: Pottery Kiln heats the Drying Room | and more.#-"
    );
    let titled = map.say(
        "bo",
        "app",
        "Glaze Mixer serves Pottery Kiln",
        "Mixed batches go to the cart",
    )?;
    map.cabled(
        "bo",
        titled,
        &["Glaze Mixer | leads_to | Pottery Kiln | done | Glaze Mixer serves Pottery Kiln"],
    )?;
    assert_eq!(phrases(&map, titled)?, "Glaze Mixer serves Pottery Kiln#-");
    map.cabled(
        "bo",
        memory,
        &["Smith's Lathe | uses | Glaze Mixer | done | Smith's lathe stands near Glaze Mixer"],
    )?;
    assert!(phrases(&map, memory)?.contains("Smith's lathe stands near Glaze Mixer#-"));
    Ok(())
}

// the phrase is looked for in the title and in the text, each on its own, and the capitals count.
#[test]
fn the_phrase_is_looked_for_in_the_title_and_in_the_text_with_its_capitals() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Glaze Mixer feeds Pottery Kiln",
        "On Tuesdays the Glaze Mixer serves Pottery Kiln",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Glaze Mixer | uses | Pottery Kiln | done | Glaze Mixer feeds Pottery Kiln"],
    )?;
    map.cabled(
        "bo",
        memory,
        &["Glaze Mixer | marks | Pottery Kiln | done | the Glaze Mixer serves Pottery Kiln"],
    )?;
    let capitals = map.bad_cable(
        "bo",
        memory,
        "Glaze Mixer | produces | Pottery Kiln | done | the glaze mixer serves pottery kiln",
        1,
    )?;
    assert!(
        capitals.stderr.contains("glaze mixer serves"),
        "{capitals:?}"
    );
    Ok(())
}

// two phrases that the memory has go each to its own column, and with one the second stays empty.
#[test]
fn a_second_phrase_is_kept_in_its_own_column() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Room notes",
        "The room is warm. Glaze Mixer stands in Drying Room.",
    )?;
    map.cabled(
        "bo",
        memory,
        &["Glaze Mixer | uses | Drying Room | trial | The room is warm | Glaze Mixer stands in Drying Room"],
    )?;
    assert_eq!(
        phrases(&map, memory)?,
        "The room is warm#Glaze Mixer stands in Drying Room"
    );
    map.cabled(
        "bo",
        memory,
        &["Glaze Mixer | marks | Drying Room | done | Glaze Mixer stands in Drying Room"],
    )?;
    assert_eq!(
        map.text("SELECT count(*) FROM cable WHERE phrase2 IS NOT NULL")?,
        "1"
    );
    let second = map.bad_cable(
        "bo",
        memory,
        "Glaze Mixer | produces | Drying Room | done | The room is warm | Glaze Mixer stands near Drying Room",
        1,
    )?;
    assert!(
        second.stderr.contains("Glaze Mixer stands near"),
        "{second:?}"
    );
    assert!(second.stderr.contains("second phrase"), "{second:?}");
    assert!(!second.stderr.contains("The room is warm"), "{second:?}");
    Ok(())
}

// a phrase that is not in the memory refuses the whole order and leaves nothing written, not the things, not the good cables; the
// refusal names the memory and the phrase that fails, and none of the phrases that are good.
#[test]
fn a_phrase_that_is_not_there_refuses_the_order_and_names_only_that_one() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Workshop notes",
        "Glaze Mixer serves Pottery Kiln on Tuesdays.",
    )?;
    let out = map.rejected(
        "bo",
        memory,
        &[
            "--thing",
            "Brand New Press:machine",
            "--cable",
            "Glaze Mixer | marks | Pottery Kiln | done | Glaze Mixer serves Pottery Kiln on Tuesdays",
            "--cable",
            "Glaze Mixer | produces | Drying Room | done | Glaze Mixer ships to Drying Room",
        ],
        1,
    )?;
    assert!(out.stderr.contains("ships to"), "{out:?}");
    assert!(out.stderr.contains(&format!("#{memory}")), "{out:?}");
    assert!(!out.stderr.contains("on Tuesdays"), "{out:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'brand new press'")?,
        "0"
    );
    Ok(())
}

// a bar with an empty side is part of the phrase: the phrase is there with its bar or it fails, and the refusal names all of it.
#[test]
fn a_bar_with_an_empty_side_is_part_of_the_phrase() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Notes",
        "Glaze Mixer serves Pottery Kiln on Tuesdays.",
    )?;
    for cable in [
        "Glaze Mixer | marks | Pottery Kiln | done | Glaze Mixer serves Pottery Kiln on Tuesdays |",
        "Glaze Mixer | marks | Pottery Kiln | done | | Glaze Mixer serves Pottery Kiln on Tuesdays",
    ] {
        let out = map.bad_cable("bo", memory, cable, 1)?;
        assert!(out.stderr.contains("Tuesdays"), "{out:?}");
    }
    Ok(())
}

// with several bars every one is tried, and the refusal names the part that is not in the memory and not the part that is.
#[test]
fn the_refusal_names_the_part_that_is_not_in_the_memory() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Fed notes",
        "Kiln fed. The Glaze Mixer | Drying Room is warm.",
    )?;
    let out = map.bad_cable(
        "bo",
        memory,
        "Pottery Kiln | marks | Drying Room | done | Kiln NOT fed | The Glaze Mixer | Drying Room is warm",
        1,
    )?;
    assert!(out.stderr.contains("Kiln NOT fed"), "{out:?}");
    assert!(!out.stderr.contains("The Glaze Mixer"), "{out:?}");
    Ok(())
}

// a phrase and a second phrase have at most 2000 letters, each one on its own: more is badly written and the answer says which;
// 2000 letters go in whole.
#[test]
fn a_phrase_has_at_most_two_thousand_letters() -> TestResult {
    let map = plant()?;
    map.hand_things("machine", &[("app", "Alpha Unit"), ("app", "Beta Unit")])?;
    let body = format!("Alpha Unit feeds Beta Unit {}", "x".repeat(3000));
    let memory = map.say("bo", "app", "Long line", &body)?;
    let long = |letters: usize| body.chars().take(letters).collect::<String>();
    map.cabled(
        "bo",
        memory,
        &[&format!(
            "Alpha Unit | uses | Beta Unit | done | {}",
            long(2000)
        )],
    )?;
    assert_eq!(map.text("SELECT length(phrase) FROM cable")?, "2000");
    let first = map.bad_cable(
        "bo",
        memory,
        &format!("Alpha Unit | produces | Beta Unit | done | {}", long(2001)),
        2,
    )?;
    assert!(first.stderr.contains("2000"), "{first:?}");
    assert!(!first.stderr.contains("second phrase"), "{first:?}");
    let second = map.bad_cable(
        "bo",
        memory,
        &format!(
            "Alpha Unit | produces | Beta Unit | done | Alpha Unit feeds Beta Unit | {}",
            long(2001)
        ),
        2,
    )?;
    assert!(second.stderr.contains("2000"), "{second:?}");
    assert!(second.stderr.contains("second phrase"), "{second:?}");
    map.cabled(
        "bo",
        memory,
        &[&format!(
            "Alpha Unit | marks | Beta Unit | done | Alpha Unit feeds Beta Unit | {}",
            long(2000)
        )],
    )?;
    assert_eq!(
        map.text("SELECT length(phrase2) FROM cable WHERE kind = 'marks'")?,
        "2000"
    );
    Ok(())
}

// what the caller writes comes out as data: a line break in a phrase is no new line and no control byte.
#[test]
fn a_line_break_in_a_phrase_is_written_as_data() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Notes",
        "Glaze Mixer serves Pottery Kiln on Tuesdays.",
    )?;
    let out = map.bad_cable(
        "bo",
        memory,
        "Glaze Mixer | marks | Pottery Kiln | done | Glaze Mixer ships\nto Pottery Kiln",
        1,
    )?;
    assert!(out.stderr.contains("ships"), "{out:?}");
    assert!(
        !out.stderr
            .lines()
            .any(|line| line.starts_with("to Pottery Kiln")),
        "{out:?}"
    );
    Ok(())
}

// the same phrase that fails twice is told once, and a phrase that fails and also names no side is told once.
#[test]
fn a_failure_that_comes_by_two_ways_is_told_once() -> TestResult {
    let map = plant()?;
    let memory = map.say(
        "bo",
        "app",
        "Notes",
        "Glaze Mixer serves Pottery Kiln on Tuesdays.",
    )?;
    let one = "Glaze Mixer | uses | Pottery Kiln | done | nowhere text";
    let single = map.bad_cable("bo", memory, one, 1)?;
    assert_eq!(
        single.stderr.matches("nowhere text").count(),
        1,
        "{single:?}"
    );
    let twice = map.rejected("bo", memory, &["--cable", one, "--cable", one], 1)?;
    assert_eq!(twice.stderr.matches("nowhere text").count(), 1, "{twice:?}");
    Ok(())
}

// a phrase of more than 2000 letters is badly written whatever else the order does: a thing that needs a kind, an alias for a thing
// that does not exist and a retirement with nothing to retire do not turn it into a refusal, and nothing is written.
#[test]
fn a_long_phrase_is_badly_written_before_the_rest_of_the_order_is_looked_at() -> TestResult {
    let map = plant()?;
    map.hand_things("machine", &[("app", "Alpha Unit"), ("app", "Beta Unit")])?;
    let body = format!("Alpha Unit feeds Beta Unit {}", "x".repeat(3000));
    let memory = map.say("bo", "app", "Long line", &body)?;
    let long: String = body.chars().take(2001).collect();
    let cable = format!("Alpha Unit | uses | Beta Unit | done | {long}");
    let others: [&[&str]; 3] = [
        &["--thing", "Ghost Without Kind"],
        &["--alias", "Bad Name = Ghost Thing"],
        &["--retire", "Alpha Unit | uses | Beta Unit"],
    ];
    for other in others {
        let mut args = other.to_vec();
        args.extend(["--cable", cable.as_str()]);
        let out = map.rejected("bo", memory, &args, 2)?;
        assert!(out.stderr.contains("2000"), "{other:?}: {out:?}");
    }
    let mut both = vec!["--cable", cable.as_str(), "--thing", "Ghost Without Kind"];
    both.extend(["--alias", "Bad Name = Ghost Thing"]);
    let first = map.rejected("bo", memory, &both, 2)?;
    assert!(first.stderr.contains("2000"), "{first:?}");
    Ok(())
}

// a phrase that is not in the memory is refused as not in the memory, however long it is, and a memory that does not exist is
// said first: the length is looked at only for a phrase that is in the memory.
#[test]
fn a_long_phrase_that_is_not_in_the_memory_is_refused_for_that() -> TestResult {
    let map = plant()?;
    map.hand_things("machine", &[("app", "Alpha Unit"), ("app", "Beta Unit")])?;
    let memory = map.say("bo", "app", "Short line", "Alpha Unit feeds Beta Unit")?;
    let long = format!("Alpha Unit feeds Beta Unit {}", "y".repeat(2500));
    let cable = format!("Alpha Unit | uses | Beta Unit | done | {long}");
    let out = map.bad_cable("bo", memory, &cable, 1)?;
    assert!(out.stderr.contains("is not in memory"), "{out:?}");
    let missing = map.bad_cable("bo", 99_999, &cable, 1)?;
    assert!(missing.stderr.contains("no memory #99999"), "{missing:?}");
    Ok(())
}
