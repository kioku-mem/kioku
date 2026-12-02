//! Who may say a cable and from which memory: a worker does not, a caller must be known, a memory that was replaced is not said, an
//! agent tied to a drawer says in its drawer only, and what is personal does not cross. No answer names what the caller does not see.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::first_line;
use harness::{Out, TestResult};
use wiring::{Map, number_of};

const SHOP: &str =
    "Pottery Kiln feeds Glaze Mixer every Tuesday. Pottery Kiln also heats the Drying Room.";
const LINE: &str =
    "Pottery Kiln | marks | Glaze Mixer | trial | Pottery Kiln feeds Glaze Mixer every Tuesday";

fn shop() -> Result<(Map, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    map.hand_things(
        "machine",
        &[("app", "Pottery Kiln"), ("app", "Glaze Mixer")],
    )?;
    let memory = map.say("bo", "app", "Shop layout", SHOP)?;
    Ok((map, memory))
}

fn supersede(
    map: &Map,
    number: i64,
    title: &str,
    body: &str,
) -> Result<i64, Box<dyn std::error::Error>> {
    let out: Out = map
        .sandbox
        .kioku(&[
            "supersede",
            &number.to_string(),
            "--reason",
            "it changed",
            title,
            body,
        ])
        .agent("bo")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    number_of(&out)
}

// a worker does not say a cable (it leaves a note), and a caller that is not named or not known is refused too.
#[test]
fn a_worker_and_an_unknown_caller_do_not_say_a_cable() -> TestResult {
    let (map, memory) = shop()?;
    let worker = map.bad_cable("wil", memory, LINE, 1)?;
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    let none = map
        .sandbox
        .kioku(&["wire", &memory.to_string(), "--cable", LINE])
        .run()?;
    assert_eq!(none.code, 2, "{none:?}");
    let stranger = map.bad_cable("zed", memory, LINE, 1)?;
    assert!(!stranger.stderr.is_empty());
    Ok(())
}

// a memory that was replaced is refused with the number that counts today, at the end of the chain.
#[test]
fn a_replaced_memory_says_the_one_that_counts_today() -> TestResult {
    let (map, first) = shop()?;
    let second = supersede(
        &map,
        first,
        "Plan two",
        "Pottery Kiln feeds Glaze Mixer on Tuesday",
    )?;
    let third = supersede(
        &map,
        second,
        "Plan three",
        "Pottery Kiln feeds Glaze Mixer on Wednesday",
    )?;
    let refused = map.bad_cable("bo", first, LINE, 1)?;
    assert!(refused.stderr.contains("superseded"), "{refused:?}");
    assert!(refused.stderr.contains(&format!("#{third}")), "{refused:?}");
    assert!(
        !refused.stderr.contains(&format!("#{second}")),
        "{refused:?}"
    );
    Ok(())
}

// a memory that does not exist and one of the internal drawer are answered the same, but for the number.
#[test]
fn a_missing_memory_and_an_internal_one_are_answered_the_same() -> TestResult {
    let (map, _) = shop()?;
    let missing = map.bad_cable("bo", 99_999, LINE, 1)?;
    assert!(missing.stderr.contains("#99999"), "{missing:?}");
    map.hand(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('system', 'lesson', 'Engine note', 'Pottery Kiln feeds Glaze Mixer in the engine', 'pat')",
    )?;
    let internal: i64 = map.text("SELECT max(id) FROM memory")?.parse()?;
    let same = map.bad_cable("bo", internal, LINE, 1)?;
    assert_eq!(
        same.stderr.replace(&format!("#{internal}"), "#99999"),
        missing.stderr
    );
    let owner = map.bad_retire("ana", internal, "Pottery Kiln | uses | Glaze Mixer", 1)?;
    assert!(!owner.stderr.contains("system"), "{owner:?}");
    Ok(())
}

// an agent tied to a drawer says a cable in its drawer, in its own name; a memory of a drawer that it does not see is, for it, a
// memory that does not exist, and the answer does not name the drawer.
#[test]
fn a_tied_agent_says_cables_in_its_drawer_only() -> TestResult {
    let (map, memory) = shop()?;
    let out = map.cabled("tia", memory, &[LINE])?;
    assert_eq!(
        first_line(&out),
        format!("wired #{memory} | things 0 | cables 1 | retired 0 | aliases 0")
    );
    assert_eq!(
        map.text("SELECT agent FROM cable WHERE kind = 'marks'")?,
        "tia"
    );
    map.hand_thing("yard", "Dock Crane", "machine", "bo")?;
    let yard = map.say(
        "bo",
        "yard",
        "Crane notes",
        "Dock Crane lifts the crates at the dock",
    )?;
    let refused = map.rejected(
        "tia",
        yard,
        &[
            "--cable",
            "Dock Crane | uses | Pottery Kiln | done | Dock Crane lifts the crates",
        ],
        1,
    )?;
    assert!(!refused.all().contains("yard"), "{refused:?}");
    Ok(())
}

// a personal memory is said only by who may write in the personal drawer; the others are told that it is personal, or that it does
// not exist when they are tied; a personal thing in a memory of work is not found and the answer says nothing of what is personal.
#[test]
fn what_is_personal_does_not_cross() -> TestResult {
    let (map, memory) = shop()?;
    map.hand_thing("personal", "Vault Key", "data", "ana")?;
    map.hand_thing("personal", "Ledger Box", "paper", "ana")?;
    let private = map.say(
        "ana",
        "personal",
        "Private vault",
        "Vault Key opens Ledger Box in the cellar",
    )?;
    let cable = "Vault Key | uses | Ledger Box | done | Vault Key opens Ledger Box in the cellar";
    let other = map.bad_cable("bo", private, cable, 1)?;
    assert!(other.stderr.contains("personal"), "{other:?}");
    let tied = map.bad_cable("tia", private, cable, 1)?;
    assert!(!tied.stderr.contains("personal"), "{tied:?}");
    map.cabled("ana", private, &[cable])?;
    assert_eq!(
        map.text("SELECT agent || '|' || memory FROM cable WHERE kind = 'uses'")?,
        format!("ana|{private}")
    );
    let mixed = map.say(
        "bo",
        "app",
        "Mixed notes",
        "Vault Key stands next to Pottery Kiln",
    )?;
    let line = "Vault Key | uses | Pottery Kiln | done | Vault Key stands next to Pottery Kiln";
    for agent in ["bo", "ana"] {
        let out = map.bad_cable(agent, mixed, line, 1)?;
        assert!(!out.all().contains("personal"), "{agent}: {out:?}");
    }
    assert_eq!(map.live(memory)?, "0");
    Ok(())
}
