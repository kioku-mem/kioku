//! What `kioku wire` says and does when things were merged for real, by `kioku admin thing merge`: a thing merged in `home` does not
//! block a thing of the same name in another drawer made with `--here`, a thing merged in the drawer of the memory does not get the
//! advice to make it again, and from a personal memory a thing merged outside is answered with the rule of what is personal.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at};

/// Merges `from` into `into` as the owner, and checks that it was done.
fn merge(map: &Map, from: &str, into: &str) -> TestResult {
    let out = map
        .sandbox
        .kioku(&["admin", "thing", "merge", from, "--into", into])
        .run()?;
    assert_eq!(out.code, 0, "{from} {into}: {out:?}");
    Ok(())
}

// a thing merged in home does not belong to the drawer of the memory: `--here` makes the thing there. The one that stays in home
// has the old name as an alias, so the order asks for `--new` first (it is a question, not a refusal), and with it the thing is made.
#[test]
fn a_thing_merged_in_home_does_not_block_the_same_name_made_here() -> TestResult {
    let map = Map::new()?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing(&home, "OldMotor", "machine", "bo")?;
    map.hand_thing(&home, "NewMotor", "machine", "bo")?;
    merge(
        &map,
        &at("OldMotor:machine", &home),
        &at("NewMotor:machine", &home),
    )?;
    let memory = map.save("ana", "app", "App main")?;

    let asked = map.refused("ana", memory, &["--thing", "OldMotor:machine", "--here"], 4)?;
    assert!(!asked.all().contains("was merged"), "{asked:?}");
    assert!(asked.all().contains("--new"), "{asked:?}");

    map.wired(
        "ana",
        memory,
        &["--thing", "OldMotor:machine", "--here", "--new"],
    )?;
    assert_eq!(
        map.text(
            "SELECT count(*) FROM thing WHERE drawer = 'app' AND plain = 'oldmotor' AND merged_into IS NULL"
        )?,
        "1"
    );
    assert_eq!(
        map.text(&format!(
            "SELECT count(*) FROM thing WHERE drawer = '{home}' AND plain = 'oldmotor' AND merged_into IS NOT NULL"
        ))?,
        "1",
        "the thing merged in home is as it was"
    );
    Ok(())
}

// in the drawer of the memory, a thing merged there is never made again, so the answer for the name that is found in another drawer
// does not advise `--here`; it says the way that is open (the other drawer, written with `@`), and with `--here` it is refused.
#[test]
fn a_thing_merged_here_gets_no_advice_to_make_it_here() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "CrossGear", "machine", "bo")?;
    map.hand_thing("yard", "YardGear", "machine", "bo")?;
    merge(
        &map,
        &at("CrossGear:machine", "app"),
        &at("YardGear:machine", "yard"),
    )?;
    let memory = map.save("ana", "app", "App main")?;

    let out = map.refused("ana", memory, &["--thing", "CrossGear:machine"], 1)?;
    assert!(!out.all().contains("--here"), "{out:?}");
    assert!(
        out.stderr.contains(&at("YardGear", "yard")),
        "the way that is open is said: {out:?}"
    );
    assert!(out.stderr.contains("merged"), "{out:?}");
    let again = map.refused(
        "ana",
        memory,
        &["--thing", "CrossGear:machine", "--here"],
        1,
    )?;
    assert!(again.stderr.contains("was merged"), "{again:?}");
    Ok(())
}

// from a personal memory, an alias to a thing outside the personal drawer is the rule of what is personal; when that thing was merged
// it is the same sentence, and nothing of the one that stayed or of its drawer.
#[test]
fn a_personal_alias_to_a_merged_thing_outside_is_the_rule_of_what_is_personal() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "CrossGear", "machine", "bo")?;
    map.hand_thing("yard", "YardGear", "machine", "bo")?;
    map.hand_thing("yard", "LiveGear", "machine", "bo")?;
    merge(
        &map,
        &at("CrossGear:machine", "app"),
        &at("YardGear:machine", "yard"),
    )?;
    let memory = map.save("ana", "personal", "Private page")?;

    let live = map.refused(
        "ana",
        memory,
        &["--alias", &format!("MyLive = {}", at("LiveGear", "yard"))],
        1,
    )?;
    let merged = map.refused(
        "ana",
        memory,
        &["--alias", &format!("MyGear = {}", at("CrossGear", "app"))],
        1,
    )?;
    assert_eq!(merged.stderr, live.stderr, "the same sentence");
    assert!(merged.stderr.contains("personal"), "{merged:?}");
    assert!(!merged.all().contains("YardGear"), "{merged:?}");
    assert!(!merged.all().contains("yard"), "{merged:?}");
    Ok(())
}

// a name written without a kind finds the thing of another drawer, and the drawer of the memory has a thing merged with that name and
// no kind: making it here with a kind is a different thing (the kind is not the same), so the answer still advises `--here, with its
// kind` and does not say that it was merged; and following the advice works.
#[test]
fn a_name_without_kind_is_still_advised_to_make_it_here_with_its_kind() -> TestResult {
    let map = Map::new()?;
    map.hand_thing("app", "CrossGear", "", "bo")?;
    map.hand_thing("yard", "YardGear", "", "bo")?;
    merge(&map, &at("CrossGear", "app"), &at("YardGear", "yard"))?;
    let memory = map.save("ana", "app", "App main")?;

    let out = map.refused("ana", memory, &["--thing", "CrossGear"], 1)?;
    assert!(
        out.stderr.contains("--here, with its kind"),
        "the advice is given: {out:?}"
    );
    assert!(!out.all().contains("was merged in this drawer"), "{out:?}");

    map.wired("ana", memory, &["--thing", "CrossGear:machine", "--here"])?;
    assert_eq!(
        map.text(
            "SELECT count(*) FROM thing WHERE drawer = 'app' AND plain = 'crossgear' AND kind = 'machine' AND merged_into IS NULL"
        )?,
        "1",
        "the advice works: the thing with its kind is made in the drawer of the memory"
    );
    Ok(())
}
