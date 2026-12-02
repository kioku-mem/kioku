//! `kioku wire --alias`: another name for a thing that exists, said as `<other name> = <thing>`; it is refused when the name is
//! already the name or an alias of another live thing, a personal memory gives an alias only to a personal thing, and nothing is
//! written when anything of the order is refused.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at, has_line};

fn alias_rows(map: &Map) -> Result<String, Box<dyn std::error::Error>> {
    map.text(
        "SELECT ifnull(group_concat(alias || '>' || plain || '>' || agent || '>' || memory, ';'), '') FROM thing_alias",
    )
}

// an alias is given to a thing of the same order, in the name of who says it and from the memory, and it is answered with its
// own line and counted.
#[test]
fn an_alias_is_given_from_the_memory_in_the_name_of_who_says_it() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Pottery Kiln:machine",
            "--alias",
            "Oven = Pottery Kiln",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(format!("wired #{memory} | things 1 | cables 0 | retired 0 | aliases 1").as_str())
    );
    assert!(
        out.stdout.contains("  alias Oven | Pottery Kiln\n"),
        "{out:?}"
    );
    assert_eq!(alias_rows(&map)?, format!("Oven>oven>bo>{memory}"));
    let found = map.wired("bo", memory, &["--thing", "oven"])?;
    assert!(
        has_line(&found, "  thing Pottery Kiln", &["| used", "alias Oven"]),
        "{found:?}"
    );
    Ok(())
}

// an alias alone records no mention; it needs the thing to exist and never makes it, with a kind or without.
#[test]
fn an_alias_alone_records_no_mention_and_never_makes_the_thing() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let out = map.wired("bo", memory, &["--alias", "Oven = Pottery Kiln"])?;
    assert!(
        out.stdout
            .starts_with(&format!("wired #{memory} | things 0 |")),
        "{out:?}"
    );
    assert!(out.stdout.contains("aliases 1"), "{out:?}");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "0");
    let ghost = map.refused("bo", memory, &["--alias", "Stove = Ghost Unit"], 1)?;
    assert!(ghost.stderr.contains("Ghost Unit"), "{ghost:?}");
    map.refused("bo", memory, &["--alias", "Stove = Ghost Unit:machine"], 1)?;
    map.refused(
        "bo",
        memory,
        &[
            "--thing",
            "Ghost Unit:machine",
            "--alias",
            "Stove = Ghost Unit:data",
        ],
        1,
    )?;
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "1");
    Ok(())
}

// giving an alias that the thing has, or its own name, writes nothing and says so.
#[test]
fn an_alias_that_is_there_already_is_said_and_writes_nothing() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    map.wired("bo", memory, &["--alias", "Oven = Pottery Kiln"])?;
    let again = map.wired("ana", memory, &["--alias", "OVEN = pottery kiln"])?;
    assert!(
        again
            .stdout
            .contains("  alias OVEN | Pottery Kiln | already there\n"),
        "{again:?}"
    );
    assert!(again.stdout.contains("aliases 0"), "{again:?}");
    let own = map.wired("bo", memory, &["--alias", "pottery KILN = Pottery Kiln"])?;
    assert!(own.stdout.contains("| already there\n"), "{own:?}");
    assert_eq!(alias_rows(&map)?, format!("Oven>oven>bo>{memory}"));
    Ok(())
}

// a name that another live thing has, as its name or as an alias, is refused with the thing that has it, in the drawer of the
// thing, in the drawer of the memory and in the house; a merged thing does not hold its name for an alias.
#[test]
fn an_alias_that_another_thing_has_is_refused() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    map.hand_thing("app", "Wheel", "machine", "bo")?;
    map.hand_thing("yard", "Slip Tank", "machine", "bo")?;
    map.hand_thing(&home, "Gate", "machine", "pat")?;
    let by_name = map.refused("bo", memory, &["--alias", "wheel = Pottery Kiln"], 1)?;
    assert!(by_name.stderr.contains("Wheel"), "{by_name:?}");
    let in_home = map.refused("bo", memory, &["--alias", "gate = Pottery Kiln"], 1)?;
    assert!(in_home.stderr.contains("Gate"), "{in_home:?}");
    map.wired("bo", memory, &["--alias", "Oven = Pottery Kiln"])?;
    let by_alias = map.refused("bo", memory, &["--alias", "oven = Wheel"], 1)?;
    assert!(by_alias.stderr.contains("Pottery Kiln"), "{by_alias:?}");
    let from_yard = map.refused(
        "bo",
        memory,
        &["--alias", &format!("Oven = {}", at("Slip Tank", "yard"))],
        1,
    )?;
    assert!(from_yard.stderr.contains("Pottery Kiln"), "{from_yard:?}");
    assert_eq!(alias_rows(&map)?, format!("Oven>oven>bo>{memory}"));
    Ok(())
}

// an agent tied to a drawer does not see the house, so a name of the house is not held against it; one that sees the house is
// refused.
#[test]
fn a_tied_agent_is_not_held_to_the_names_of_a_house_it_does_not_see() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("tia", "app", "Kiln schedule")?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    map.hand_thing(&home, "Gate", "machine", "pat")?;
    let out = map.wired("tia", memory, &["--alias", "Gate = Pottery Kiln"])?;
    assert!(
        out.stdout.contains("  alias Gate | Pottery Kiln\n"),
        "{out:?}"
    );
    assert_eq!(alias_rows(&map)?, format!("Gate>gate>tia>{memory}"));
    map.hand_thing("app", "Wheel", "machine", "bo")?;
    map.hand_thing(&home, "Latch", "machine", "pat")?;
    let other = map.save("bo", "app", "Shed notes")?;
    let seen = map.refused("bo", other, &["--alias", "Latch = Wheel"], 1)?;
    assert!(seen.stderr.contains("Latch"), "{seen:?}");
    Ok(())
}

// a personal memory gives an alias only to a personal thing.
#[test]
fn a_personal_memory_gives_an_alias_only_to_a_personal_thing() -> TestResult {
    let map = Map::new()?;
    let saved = map
        .sandbox
        .kioku(&[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "--",
            "Diary",
            "A private body",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let memory = wiring::number_of(&saved)?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let refused = map.refused("ana", memory, &["--alias", "Oven = Pottery Kiln"], 1)?;
    assert!(refused.stderr.contains("personal"), "{refused:?}");
    assert!(
        !refused.stderr.contains("Pottery") && !refused.stderr.contains("app"),
        "{refused:?}"
    );
    let named = map.refused(
        "ana",
        memory,
        &["--alias", &format!("Oven = {}", at("Pottery Kiln", "app"))],
        1,
    )?;
    assert!(
        named.stderr.contains("personal") && !named.stderr.contains("Pottery"),
        "{named:?}"
    );
    map.wired(
        "ana",
        memory,
        &[
            "--thing",
            "Secret Plan:data",
            "--alias",
            "Scheme = Secret Plan",
        ],
    )?;
    assert_eq!(alias_rows(&map)?, format!("Scheme>scheme>ana>{memory}"));
    let outside = map.save("bo", "app", "Shed notes")?;
    map.hand_thing("app", "Wheel", "machine", "bo")?;
    let given = map.wired("bo", outside, &["--alias", "Scheme = Wheel"])?;
    assert!(
        given.stdout.contains("  alias Scheme | Wheel\n"),
        "{given:?}"
    );
    Ok(())
}

// an alias can be given to a thing of another drawer that the caller sees, said with `@`.
#[test]
fn an_alias_is_given_to_a_thing_of_another_drawer() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("yard", "Slip Tank", "machine", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &["--alias", &format!("Vat = {}", at("Slip Tank", "yard"))],
    )?;
    assert!(out.stdout.contains("  alias Vat | Slip Tank\n"), "{out:?}");
    assert_eq!(map.text("SELECT count(*) FROM thing_alias")?, "1");
    Ok(())
}

// the same order can give an alias and then name the thing by it, with no kind.
#[test]
fn an_order_can_name_a_thing_by_the_alias_it_gives() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &["--thing", "Oven", "--alias", "Oven = Pottery Kiln"],
    )?;
    assert!(
        has_line(&out, "  thing Pottery Kiln", &["| used", "alias Oven"]),
        "{out:?}"
    );
    let kiln = map.thing("app", "pottery kiln", "machine")?;
    assert_eq!(map.mention(memory, &kiln)?, "bo|0|-");
    Ok(())
}

// an alias that is badly written is code 2 and nothing is written; a good thing and an alias that is refused leave not even the
// thing.
#[test]
fn what_is_refused_leaves_nothing_written() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Wheel", "machine", "bo")?;
    for bad in ["Oven", "= Wheel", "Oven =", "  =  ", "Oven = Wheel:machin"] {
        map.refused("bo", memory, &["--alias", bad], 2)?;
    }
    map.refused(
        "bo",
        memory,
        &[
            "--thing",
            "Pottery Kiln:machine",
            "--alias",
            "Wheel = Pottery Kiln",
        ],
        1,
    )?;
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "1");
    Ok(())
}

// the clash and `already there` look at the rows as the database does: an alias that a memory of a drawer that the caller does
// not see gave counts. The refusal names the other thing and neither the memory nor its drawer, and no error of the database
// comes out.
#[test]
fn an_alias_given_by_a_memory_that_the_caller_does_not_see_still_counts() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "Gate", "machine", "bo")?;
    map.hand_thing("app", "Door", "machine", "bo")?;
    let from_yard = map.save("bo", "yard", "Yard notes")?;
    map.wired(
        "bo",
        from_yard,
        &["--alias", &format!("Wicket = {}", at("Gate", "app"))],
    )?;
    let mine = map.save("tia", "app", "Gate notes")?;
    let clash = map.refused("tia", mine, &["--alias", "Wicket = Door"], 1)?;
    assert!(clash.stderr.contains("Gate"), "{clash:?}");
    let said = clash.all().to_lowercase();
    assert!(
        !said.contains("yard") && !said.contains("constraint") && !said.contains("unique"),
        "{clash:?}"
    );
    let same = map.wired("tia", mine, &["--alias", "wicket = Gate"])?;
    assert!(
        same.stdout
            .contains("  alias wicket | Gate | already there\n"),
        "{same:?}"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing_alias")?, "1");
    Ok(())
}

// a thing that was merged into another does not hold its name against an alias, as in the database: giving that name to a live
// thing of the drawer is done and says nothing of the merged one.
#[test]
fn a_merged_thing_does_not_hold_its_name_against_an_alias() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Old Kiln", "machine", "bo")?;
    map.hand_thing("app", "New Kiln", "machine", "bo")?;
    map.hand_thing("app", "Wheel", "machine", "bo")?;
    let old = map.thing("app", "old kiln", "machine")?;
    let kept = map.thing("app", "new kiln", "machine")?;
    map.hand(&format!(
        "UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = {kept} WHERE id = {old}"
    ))?;
    let out = map.wired("bo", memory, &["--alias", "old kiln = Wheel"])?;
    assert!(out.stdout.contains("  alias old kiln | Wheel\n"), "{out:?}");
    assert!(
        !out.all().contains("merged") && !out.all().contains("New Kiln"),
        "{out:?}"
    );
    assert_eq!(alias_rows(&map)?, format!("old kiln>old kiln>bo>{memory}"));
    Ok(())
}

// the lines of the things come in the order that the things were written, also when one of them waited for an alias that the
// same order gives.
#[test]
fn a_thing_that_waited_for_an_alias_keeps_its_place_in_the_lines() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Oven",
            "--thing",
            "Zeta Unit:machine",
            "--alias",
            "Oven = Pottery Kiln",
        ],
    )?;
    let lines: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("  thing "))
        .collect();
    assert_eq!(lines.len(), 2, "{out:?}");
    assert!(lines[0].starts_with("  thing Pottery Kiln |"), "{out:?}");
    assert!(lines[1].starts_with("  thing Zeta Unit |"), "{out:?}");
    Ok(())
}

// a personal memory that gives an alias to what is outside what is personal is told the personal rule whether one thing or
// several have the name, in the house, in a drawer or with `@`: it never names a thing of outside or its drawer. A name that is
// nowhere is "there is no thing", as always.
#[test]
fn the_personal_rule_is_told_when_one_or_several_things_are_outside() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("ana", "personal", "Diary")?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing(&home, "Press", "machine", "ana")?;
    map.hand_thing(&home, "Press", "program", "ana")?;
    map.hand_thing("yard", "Vise", "machine", "bo")?;
    map.hand_thing("yard", "Vise", "program", "bo")?;
    let in_house = map.refused("ana", memory, &["--alias", "Squeezer = Press"], 1)?;
    assert!(in_house.stderr.contains("personal"), "{in_house:?}");
    let named = map.refused(
        "ana",
        memory,
        &["--alias", &format!("Clamp = {}", at("Vise", "yard"))],
        1,
    )?;
    assert!(named.stderr.contains("personal"), "{named:?}");
    for out in [&in_house, &named] {
        for word in ["Press", "Vise", "yard", "needs a kind", &home] {
            assert!(!out.stderr.contains(word), "{word}: {out:?}");
        }
    }
    let nowhere = map.refused("ana", memory, &["--alias", "Ghost Name = No Such Thing"], 1)?;
    assert!(nowhere.stderr.contains("No Such Thing"), "{nowhere:?}");
    let empty = map.refused(
        "ana",
        memory,
        &["--alias", &format!("Ghost Name = Nothing Here{}yard", '@')],
        1,
    )?;
    assert!(
        empty.stderr.contains("there is no thing 'Nothing Here'")
            && !empty.stderr.contains("personal"),
        "{empty:?}"
    );
    map.wired("ana", memory, &["--thing", "Secret Plan:data"])?;
    let own = map.wired(
        "ana",
        memory,
        &["--alias", &format!("Hidden = Secret Plan{}personal", '@')],
    )?;
    assert!(
        own.stdout.contains("  alias Hidden | Secret Plan\n"),
        "{own:?}"
    );
    Ok(())
}
