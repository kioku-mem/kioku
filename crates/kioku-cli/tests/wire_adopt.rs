//! Giving a kind to a thing that has none: it is refused with the way forward when a live thing already has that name and
//! kind, an alias never names a thing with a kind that it does not have, and only the things without a kind are looked at.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at, has_line};

fn clean(text: &str) {
    for word in ["database", "constraint", "thing_one", "thing_alias_one"] {
        assert!(!text.contains(word), "{text}");
    }
}

// the thing without a kind has the alias Basin and a live Tub:machine exists: naming Basin:machine would give it a kind that
// clashes, so the order is refused, names the other thing, says to merge and writes nothing, not even the good thing.
#[test]
fn a_kind_that_a_live_thing_has_under_the_same_name_is_not_given() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Tub notes")?;
    map.hand_thing("app", "Tub", "", "bo")?;
    map.wired("bo", memory, &["--alias", "Basin = Tub"])?;
    map.hand_thing("app", "Tub", "machine", "bo")?;
    let out = map.refused(
        "bo",
        memory,
        &["--thing", "Wedge:machine", "--thing", "Basin:machine"],
        1,
    )?;
    assert!(out.stderr.contains("Tub:machine"), "{out:?}");
    assert!(out.stderr.contains("merge"), "{out:?}");
    clean(&out.all());
    assert_eq!(map.thing("app", "wedge", "machine")?, "");
    assert_ne!(map.thing("app", "tub", "")?, "");
    Ok(())
}

// `save --thing` keeps the memory and says the refusal in its `note:` line, without a word of the database.
#[test]
fn save_keeps_the_memory_and_notes_the_refusal_of_a_kind() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Tub notes")?;
    map.hand_thing("app", "Tub", "", "bo")?;
    map.wired("bo", memory, &["--alias", "Basin = Tub"])?;
    map.hand_thing("app", "Tub", "machine", "bo")?;
    let before: i64 = map.text("SELECT count(*) FROM memory")?.parse()?;
    let out = map
        .sandbox
        .kioku(&[
            "save",
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--thing",
            "Basin:machine",
            "--",
            "Basin note",
            "The basin is by the tub",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.starts_with("saved #"), "{out:?}");
    assert!(out.stdout.contains("\nnote: "), "{out:?}");
    clean(&out.all());
    assert_eq!(
        map.text("SELECT count(*) FROM memory")?,
        (before + 1).to_string()
    );
    assert_ne!(map.thing("app", "tub", "")?, "");
    Ok(())
}

// the check is about the same kind only: a live Tub of another kind does not stop the thing without a kind from taking this one.
#[test]
fn a_live_thing_of_another_kind_does_not_stop_the_kind() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Tub notes")?;
    map.hand_thing("app", "Tub", "", "bo")?;
    map.wired("bo", memory, &["--alias", "Basin = Tub"])?;
    map.hand_thing("app", "Tub", "program", "bo")?;
    let out = map.wired("bo", memory, &["--thing", "Basin:machine"])?;
    assert!(
        has_line(&out, "  thing Tub", &["| adopted", "machine"]),
        "{out:?}"
    );
    assert_ne!(map.thing("app", "tub", "machine")?, "");
    Ok(())
}

// an alias does not name with a kind a thing that has none: it is refused with `no kind` and the ways forward, and writes nothing.
// Without a kind it is given, and with `--thing` of the same order it adopts first and is given after.
#[test]
fn an_alias_does_not_name_with_a_kind_a_thing_that_has_none() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Anvil notes")?;
    map.hand_thing("app", "Anvil", "", "bo")?;
    let out = map.refused("bo", memory, &["--alias", "Block = Anvil:person"], 1)?;
    assert!(out.stderr.contains("no kind"), "{out:?}");
    assert!(out.stderr.contains("--thing"), "{out:?}");
    assert_eq!(map.thing("app", "anvil", "person")?, "");
    let bare = map.wired("bo", memory, &["--alias", "Stump = Anvil"])?;
    assert!(has_line(&bare, "  alias Stump", &["Anvil"]), "{bare:?}");
    let both = map.wired(
        "bo",
        memory,
        &["--alias", "Block = Anvil:person", "--thing", "Anvil:person"],
    )?;
    assert!(
        has_line(&both, "  thing Anvil", &["| adopted", "person"]),
        "{both:?}"
    );
    assert!(has_line(&both, "  alias Block", &["Anvil"]), "{both:?}");
    Ok(())
}

// the thing without a kind of the drawer is not jumped over to reach the one of the house; the one of the house is said with `@`.
#[test]
fn the_thing_without_a_kind_is_not_jumped_over_to_the_house() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Forge notes")?;
    map.hand_thing("app", "Forge", "", "bo")?;
    let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
    map.hand_thing(&home, "Forge", "machine", "bo")?;
    let out = map.refused("bo", memory, &["--alias", "Hearth = Forge:machine"], 1)?;
    assert!(out.stderr.contains("no kind"), "{out:?}");
    let named = at("Forge:machine", &home);
    map.wired("bo", memory, &["--alias", &format!("Hearth = {named}")])?;
    assert_eq!(
        map.text(
            "SELECT t.drawer || '|' || ifnull(t.kind, '-') FROM thing_alias a JOIN thing t ON t.id = a.thing WHERE a.plain = 'hearth'"
        )?,
        format!("{home}|machine")
    );
    Ok(())
}

// with a drawer named, nothing changes: a thing that is not there is not made and not adopted.
#[test]
fn an_alias_to_a_named_drawer_is_as_it_was() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "yard", "Anvil notes")?;
    map.hand_thing("app", "Anvil", "", "bo")?;
    let named = at("Anvil:person", "app");
    let out = map.refused("bo", memory, &["--alias", &format!("Block = {named}")], 1)?;
    assert!(out.stderr.contains("never made"), "{out:?}");
    Ok(())
}

// only the live things without a kind count when a kind is given: a live thing of another kind that has the name does not hide
// the thing without a kind that has it as an alias.
#[test]
fn a_live_thing_of_another_kind_does_not_hide_the_bare_thing_with_that_alias() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Spool notes")?;
    map.hand_thing("app", "Spindle", "site", "bo")?;
    map.hand_thing("app", "Spool", "", "bo")?;
    map.hand(
        "INSERT INTO thing_alias (thing, alias, plain, memory, agent) \
         VALUES ((SELECT id FROM thing WHERE plain = 'spool'), 'Spindle', 'spindle', NULL, 'pat')",
    )?;
    let out = map.wired("bo", memory, &["--thing", "Spindle:machine"])?;
    assert!(
        has_line(&out, "  thing Spool", &["| adopted", "machine"]),
        "{out:?}"
    );
    assert_eq!(map.thing("app", "spindle", "machine")?, "");
    assert_ne!(map.thing("app", "spool", "machine")?, "");
    Ok(())
}
