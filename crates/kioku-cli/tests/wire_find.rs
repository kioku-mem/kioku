//! `kioku wire` finding a thing that exists: the drawer written with `@` is the only place that is looked at, the drawer of the
//! memory goes before the house, the house before the other drawers that the caller sees, `--here` skips the house, a name
//! found in several places is refused, a thing without a kind is adopted, and a thing that was merged is never used.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at, has_line};

fn home(map: &Map) -> Result<String, Box<dyn std::error::Error>> {
    map.text("SELECT id FROM drawer WHERE class = 'home'")
}

fn merge(map: &Map, from: &str, into: &str) -> TestResult {
    map.hand(&format!(
        "UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = {into} WHERE id = {from}"
    ))
}

// a name with `@` is looked at in that drawer only, and it never makes the thing there.
#[test]
fn a_drawer_written_with_at_is_the_only_place_looked_at_and_makes_nothing() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("yard", "Pottery Kiln", "machine", "bo")?;
    map.hand_thing("app", "Pottery Kiln", "data", "bo")?;
    let out = map.wired("bo", memory, &["--thing", &at("Pottery Kiln", "yard")])?;
    assert!(
        has_line(&out, "  thing Pottery Kiln", &["| used", "machine", "yard"]),
        "{out:?}"
    );
    let yard = map.thing("yard", "pottery kiln", "machine")?;
    assert_eq!(map.mention(memory, &yard)?, "bo|0|-");
    assert_eq!(map.text("SELECT count(*) FROM mention")?, "1");
    let missing = map.refused(
        "bo",
        memory,
        &["--thing", &at("Glaze Room:machine", "yard")],
        1,
    )?;
    assert!(missing.stderr.contains("Glaze Room"), "{missing:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE name = 'Glaze Room'")?,
        "0"
    );
    Ok(())
}

// a drawer that does not exist and a drawer that the caller does not see get the same answer, which lists only the drawers
// that can be named; the personal drawer and the internal one are in no list.
#[test]
fn a_drawer_that_does_not_exist_and_one_that_is_not_seen_get_the_same_answer() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let personal = map.text("SELECT id FROM drawer WHERE class = 'personal'")?;
    let system = map.text("SELECT id FROM drawer WHERE class = 'system'")?;
    let nowhere = map.refused(
        "bo",
        memory,
        &["--thing", &at("Kiln:machine", "nowhere")],
        1,
    )?;
    let hidden = map.refused(
        "bo",
        memory,
        &["--thing", &at("Kiln:machine", &personal)],
        1,
    )?;
    let inner = map.refused("bo", memory, &["--thing", &at("Kiln:machine", &system)], 1)?;
    assert!(
        nowhere.stderr.contains("unknown drawer 'nowhere'"),
        "{nowhere:?}"
    );
    assert_eq!(
        nowhere.stderr.replace("nowhere", "X"),
        hidden.stderr.replace(&personal, "X")
    );
    assert_eq!(
        nowhere.stderr.replace("nowhere", "X"),
        inner.stderr.replace(&system, "X")
    );
    let listed = nowhere.stderr.rsplit(": ").next().unwrap_or_default();
    assert!(
        !listed.contains(&personal) && !listed.contains(&system),
        "{nowhere:?}"
    );
    assert!(
        listed.contains("app") && listed.contains("yard"),
        "{nowhere:?}"
    );
    Ok(())
}

// the drawer of the memory goes before the house, and the house before the other drawers.
#[test]
fn the_drawer_of_the_memory_goes_before_the_house_and_the_house_before_the_rest() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let home = home(&map)?;
    map.hand_thing(&home, "Pottery Kiln", "machine", "pat")?;
    map.hand_thing("yard", "Pottery Kiln", "machine", "bo")?;
    let by_home = map.wired("bo", memory, &["--thing", "Pottery Kiln"])?;
    assert!(
        has_line(&by_home, "  thing Pottery Kiln", &["| used", &home]),
        "{by_home:?}"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "2");
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let here = map.wired("bo", memory, &["--thing", "Pottery Kiln"])?;
    assert!(
        here.stdout
            .contains("  thing Pottery Kiln | used | machine\n"),
        "{here:?}"
    );
    let mine = map.thing("app", "pottery kiln", "machine")?;
    assert_eq!(map.mention(memory, &mine)?, "bo|0|-");
    Ok(())
}

// `--here` with a kind makes the thing in the drawer of the memory although it exists in the house; without a kind and found
// elsewhere it asks for a kind and writes nothing.
#[test]
fn here_makes_the_thing_in_the_drawer_of_the_memory() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    let home = home(&map)?;
    map.hand_thing(&home, "Pottery Kiln", "machine", "pat")?;
    let out = map.wired("bo", memory, &["--here", "--thing", "Pottery Kiln:machine"])?;
    assert!(
        out.stdout
            .contains("  thing Pottery Kiln | new | machine\n"),
        "{out:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE drawer = 'app'")?,
        "1"
    );
    let second = map.save("bo", "app", "Shed notes")?;
    map.hand_thing(&home, "Tongs", "machine", "pat")?;
    let bare = map.refused("bo", second, &["--here", "--thing", "Tongs"], 1)?;
    assert!(bare.stderr.contains("kind"), "{bare:?}");
    let plain = map.wired("bo", second, &["--thing", "Tongs"])?;
    assert!(
        has_line(&plain, "  thing Tongs", &["| used", &home]),
        "{plain:?}"
    );
    Ok(())
}

// a name that is only in other drawers that the caller sees is refused with each drawer where it is and the two ways out: the
// name with `@`, or `--here` to make another one; with `--here` and a kind it is made, and `@` with a kind names one of them.
#[test]
fn a_name_in_other_drawers_is_refused_with_the_ways_out() -> TestResult {
    let map = Map::new()?;
    map.add_drawer("shop", "projects/shop")?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("yard", "Pottery Kiln", "machine", "bo")?;
    let one = map.refused("bo", memory, &["--thing", "Pottery Kiln"], 1)?;
    assert!(
        one.stderr.contains(&at("Pottery Kiln", "yard")) && one.stderr.contains("--here"),
        "{one:?}"
    );
    let kinded = map.refused("bo", memory, &["--thing", "Pottery Kiln:machine"], 1)?;
    assert!(
        kinded.stderr.contains(&at("Pottery Kiln", "yard")),
        "{kinded:?}"
    );
    map.hand_thing("shop", "Pottery Kiln", "data", "bo")?;
    let several = map.refused("bo", memory, &["--thing", "Pottery Kiln"], 1)?;
    assert!(
        several.stderr.contains(&at("Pottery Kiln", "yard"))
            && several.stderr.contains(&at("Pottery Kiln", "shop")),
        "{several:?}"
    );
    let bare = map.refused("bo", memory, &["--here", "--thing", "Pottery Kiln"], 1)?;
    assert!(
        bare.stderr.contains("kind") && bare.stderr.contains("yard"),
        "{bare:?}"
    );
    let made = map.wired("bo", memory, &["--here", "--thing", "Pottery Kiln:machine"])?;
    assert!(
        made.stdout
            .contains("  thing Pottery Kiln | new | machine\n"),
        "{made:?}"
    );
    let typed = map.wired("bo", memory, &["--thing", &at("Pottery Kiln:data", "shop")])?;
    assert!(
        has_line(&typed, "  thing Pottery Kiln", &["| used", "data", "shop"]),
        "{typed:?}"
    );
    Ok(())
}

// an agent tied to a drawer does not find what is in a drawer it does not see: with a kind the thing is made, without one the
// order asks for it.
#[test]
fn a_drawer_that_the_caller_does_not_see_is_not_looked_at() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("tia", "app", "Kiln schedule")?;
    map.hand_thing("yard", "Pottery Kiln", "machine", "bo")?;
    let bare = map.refused("tia", memory, &["--thing", "Pottery Kiln"], 1)?;
    assert!(bare.stderr.contains("kind"), "{bare:?}");
    assert!(!bare.stderr.contains("yard"), "{bare:?}");
    let made = map.wired("tia", memory, &["--thing", "Pottery Kiln:machine"])?;
    assert!(
        made.stdout
            .contains("  thing Pottery Kiln | new | machine\n"),
        "{made:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE drawer = 'app'")?,
        "1"
    );
    let home = home(&map)?;
    map.hand_thing(&home, "Hinge", "machine", "pat")?;
    let at_home = map.refused("tia", memory, &["--thing", "Hinge"], 1)?;
    assert!(
        at_home.stderr.contains("kind") && !at_home.stderr.contains(&home),
        "{at_home:?}"
    );
    let own = map.wired("tia", memory, &["--thing", "Hinge:machine"])?;
    assert!(
        own.stdout.contains("  thing Hinge | new | machine\n"),
        "{own:?}"
    );
    Ok(())
}

// a thing without a kind is adopted when the name comes with one, and keeps the kind it was given; one with a kind is not
// changed.
#[test]
fn a_thing_without_a_kind_is_adopted() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "", "bo")?;
    let out = map.wired("bo", memory, &["--thing", "pottery kiln:machine"])?;
    assert!(
        has_line(&out, "  thing Pottery Kiln", &["| adopted", "machine"]),
        "{out:?}"
    );
    assert_eq!(
        map.text("SELECT kind FROM thing WHERE plain = 'pottery kiln'")?,
        "machine"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "1");
    let again = map.wired("bo", memory, &["--thing", "pottery kiln:machine"])?;
    assert!(
        has_line(&again, "  thing Pottery Kiln", &["| used", "machine"]),
        "{again:?}"
    );
    // the same name with another kind looks alike, so the order stops for it unless it is told that it is another thing
    let stopped = map.wire("bo", memory, &["--thing", "pottery kiln:data"])?;
    assert_eq!(stopped.code, 4, "{stopped:?}");
    let other = map.wired("bo", memory, &["--thing", "pottery kiln:data", "--new"])?;
    assert!(
        has_line(&other, "  thing pottery kiln", &["| new", "data"]),
        "{other:?}"
    );
    assert_eq!(map.text("SELECT count(*) FROM thing")?, "2");
    map.hand_thing("yard", "Slip Tank", "", "bo")?;
    let apart = map.wired("bo", memory, &["--thing", "slip tank:machine"])?;
    assert!(
        has_line(&apart, "  thing slip tank", &["| new", "machine"]),
        "{apart:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE drawer = 'yard' AND plain = 'slip tank' AND kind IS NULL")?,
        "1"
    );
    Ok(())
}

// a thing that was merged into another is not used and not made again with its name and its kind; the thing it was merged
// into is found by its own name.
#[test]
fn a_thing_that_was_merged_is_never_used() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Old Kiln", "machine", "bo")?;
    map.hand_thing("app", "New Kiln", "machine", "bo")?;
    let old = map.thing("app", "old kiln", "machine")?;
    let new = map.thing("app", "new kiln", "machine")?;
    merge(&map, &old, &new)?;
    let refused = map.refused("bo", memory, &["--thing", "Old Kiln:machine"], 1)?;
    assert!(refused.stderr.contains("Old Kiln"), "{refused:?}");
    let bare = map.refused("bo", memory, &["--thing", "Old Kiln"], 1)?;
    assert!(bare.stderr.contains("Old Kiln"), "{bare:?}");
    assert_eq!(
        map.text(&format!("SELECT count(*) FROM mention WHERE thing = {old}"))?,
        "0"
    );
    let made = map.wired("bo", memory, &["--thing", "Old Kiln:data"])?;
    assert!(
        has_line(&made, "  thing Old Kiln", &["| new", "data"]),
        "{made:?}"
    );
    let used = map.wired("bo", memory, &["--thing", "New Kiln"])?;
    assert!(has_line(&used, "  thing New Kiln", &["| used"]), "{used:?}");
    Ok(())
}

// a thing is found by an alias too, and the answer says the alias.
#[test]
fn a_thing_is_found_by_an_alias() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let kiln = map.thing("app", "pottery kiln", "machine")?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({kiln}, 'Oven', 'oven', {memory}, 'bo')"
    ))?;
    let out = map.wired("bo", memory, &["--thing", "oven"])?;
    assert!(
        has_line(
            &out,
            "  thing Pottery Kiln",
            &["| used", "machine", "alias Oven"]
        ),
        "{out:?}"
    );
    assert_eq!(map.mention(memory, &kiln)?, "bo|0|-");
    Ok(())
}

// to an agent tied to a drawer, a drawer that exists and one that it does not see are answered as one that does not exist, and
// the alias of such a drawer is answered as it was typed, never with the id behind it.
#[test]
fn a_tied_agent_is_answered_as_for_a_drawer_that_does_not_exist() -> TestResult {
    let map = Map::new()?;
    let aliased = map
        .sandbox
        .kioku(&["admin", "drawer", "alias", "yard", "backyard"])
        .run()?;
    assert_eq!(aliased.code, 0, "{aliased:?}");
    let memory = map.save("tia", "app", "Kiln schedule")?;
    let nowhere = map.refused(
        "tia",
        memory,
        &["--thing", &at("Kiln:machine", "nowhere")],
        1,
    )?;
    assert!(
        nowhere.stderr.contains("the drawers you see: app\n"),
        "{nowhere:?}"
    );
    for drawer in [
        "yard".to_owned(),
        "backyard".to_owned(),
        home(&map)?,
        "personal".to_owned(),
        "system".to_owned(),
    ] {
        let out = map.refused("tia", memory, &["--thing", &at("Kiln:machine", &drawer)], 1)?;
        assert_eq!(
            out.stderr.replace(&drawer, "X"),
            nowhere.stderr.replace("nowhere", "X"),
            "{drawer}"
        );
    }
    Ok(())
}

// the personal drawer is a name only from a personal memory: from any other memory, also for an agent that has the personal
// drawer, it is answered as a drawer that does not exist; from a personal memory it names its things.
#[test]
fn the_personal_drawer_is_a_name_only_from_a_personal_memory() -> TestResult {
    let map = Map::new()?;
    let outside = map.save("ana", "app", "Kiln schedule")?;
    let nowhere = map.refused(
        "ana",
        outside,
        &["--thing", &at("Kiln:machine", "nowhere")],
        1,
    )?;
    let personal = map.refused(
        "ana",
        outside,
        &["--thing", &at("Kiln:machine", "personal")],
        1,
    )?;
    assert_eq!(
        nowhere.stderr.replace("nowhere", "X"),
        personal.stderr.replace("personal", "X")
    );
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
    let inside = wiring::number_of(&saved)?;
    map.wired("ana", inside, &["--thing", "Secret Plan:data"])?;
    let used = map.wired("ana", inside, &["--thing", &at("Secret Plan", "personal")])?;
    assert!(
        has_line(&used, "  thing Secret Plan", &["| used"]),
        "{used:?}"
    );
    Ok(())
}

// a kind is not given to a thing without one when a thing that was merged has that name and that kind: the same refusal as
// for making it, with the thing that stays, and the thing without a kind is left as it was.
#[test]
fn a_kind_is_not_given_when_a_merged_thing_has_that_name_and_kind() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Old Kiln", "machine", "bo")?;
    map.hand_thing("app", "New Kiln", "machine", "bo")?;
    let old = map.thing("app", "old kiln", "machine")?;
    let new = map.thing("app", "new kiln", "machine")?;
    merge(&map, &old, &new)?;
    map.hand_thing("app", "Old Kiln", "", "bo")?;
    let refused = map.refused("bo", memory, &["--thing", "Old Kiln:machine"], 1)?;
    assert!(
        refused.stderr.contains("was merged") && refused.stderr.contains("New Kiln"),
        "{refused:?}"
    );
    assert!(!refused.all().contains("constraint"), "{refused:?}");
    let bare = map.thing("app", "old kiln", "")?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES ({bare}, 'Furnace', 'furnace', {memory}, 'bo')"
    ))?;
    let by_alias = map.refused("bo", memory, &["--thing", "Furnace:machine"], 1)?;
    assert!(by_alias.stderr.contains("was merged"), "{by_alias:?}");
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'old kiln' AND kind IS NULL")?,
        "1"
    );
    Ok(())
}

// the kind filters before the name: after `Kiln:machine` was merged into `Oven:machine` (which keeps the alias `Kiln`), naming
// `Kiln:machine` uses `Oven` by that alias even when a live `Kiln` with no kind is there; nothing is adopted.
#[test]
fn the_kind_filters_before_the_name_so_a_merge_alias_is_used_and_nothing_is_adopted() -> TestResult
{
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Kiln", "machine", "bo")?;
    map.hand_thing("app", "Oven", "machine", "bo")?;
    let old = map.thing("app", "kiln", "machine")?;
    let kept = map.thing("app", "oven", "machine")?;
    merge(&map, &old, &kept)?;
    map.hand(&format!(
        "INSERT INTO thing_alias (thing, alias, plain, agent) VALUES ({kept}, 'Kiln', 'kiln', 'pat')"
    ))?;
    map.hand_thing("app", "Kiln", "", "bo")?;
    let out = map.wired("bo", memory, &["--thing", "Kiln:machine"])?;
    assert!(
        has_line(&out, "  thing Oven", &["| used", "machine", "alias Kiln"]),
        "{out:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain = 'kiln' AND merged_into IS NULL AND kind IS NULL")?,
        "1"
    );
    assert_eq!(map.mention(memory, &kept)?, "bo|0|-");
    Ok(())
}
