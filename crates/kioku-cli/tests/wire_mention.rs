//! The mention that a cable makes: both sides of a cable are things that the memory talks about; a mention that was already there
//! keeps who said it; one that a cable holds and is then said by hand stays; and retiring the cable retires the mention that only it
//! held, and says so, but never one said by hand.

#[path = "support/cabling.rs"]
mod cabling;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use cabling::{first_line, has_whole_line, lines};
use harness::TestResult;
use wiring::{Map, at, has_line};

const TEXT: &str = "Alpha Unit feeds Beta Unit. Gamma Unit waits for Beta Unit. Alpha Unit checks Gamma Unit. \
                    Shared Printer serves Alpha Unit. Yard Crane lifts Alpha Unit.";
const AB: &str = "Alpha Unit | uses | Beta Unit | done | Alpha Unit feeds Beta Unit";
const CB: &str = "Gamma Unit | uses | Beta Unit | done | Gamma Unit waits for Beta Unit";
const AC: &str = "Alpha Unit | marks | Gamma Unit | done | Alpha Unit checks Gamma Unit";
const RETIRE_AB: &str = "Alpha Unit | uses | Beta Unit";

struct Shop {
    map: Map,
    memory: i64,
    home: String,
}

impl Shop {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self::with(&[])?.0)
    }

    // the shop with more memories of `app`, `(title, body)`, saved after its own; returns their numbers too.
    fn with(others: &[(&str, &str)]) -> Result<(Self, Vec<i64>), Box<dyn std::error::Error>> {
        let map = Map::new()?;
        let home = map.text("SELECT id FROM drawer WHERE class = 'home'")?;
        // saved before the things exist, so that saving wires none of them
        let memory = map.say("bo", "app", "Shop notes", TEXT)?;
        let mut numbers = Vec::new();
        for (title, body) in others {
            numbers.push(map.say("bo", "app", title, body)?);
        }
        map.hand_things(
            "machine",
            &[
                ("app", "Alpha Unit"),
                ("app", "Beta Unit"),
                ("app", "Gamma Unit"),
                (&home, "Shared Printer"),
                ("yard", "Yard Crane"),
            ],
        )?;
        Ok((Self { map, memory, home }, numbers))
    }

    fn id(&self, name: &str) -> Result<String, Box<dyn std::error::Error>> {
        let plain = name.to_lowercase();
        let drawer = if name == "Shared Printer" {
            self.home.as_str()
        } else if name == "Yard Crane" {
            "yard"
        } else {
            "app"
        };
        self.map.thing(drawer, &plain, "machine")
    }

    // who said the mention, whether a cable holds it and when it was retired: `bo|1|-`; empty when there is none.
    fn row(&self, name: &str) -> Result<String, Box<dyn std::error::Error>> {
        let id = self.id(name)?;
        let row = self.map.mention(self.memory, &id)?;
        Ok(if row.is_empty() {
            row
        } else {
            let mut parts = row.splitn(3, '|');
            let agent = parts.next().unwrap_or("");
            let cable = parts.next().unwrap_or("");
            let retired = if parts.next().unwrap_or("-") == "-" {
                "-"
            } else {
                "retired"
            };
            format!("{agent}|{cable}|{retired}")
        })
    }

    fn retired_by(&self, name: &str) -> Result<String, Box<dyn std::error::Error>> {
        let id = self.id(name)?;
        self.map.text(&format!(
            "SELECT ifnull(retired_by, '-') FROM mention WHERE memory = {} AND thing = {id}",
            self.memory
        ))
    }

    fn cable(
        &self,
        agent: &str,
        cables: &[&str],
    ) -> Result<harness::Out, Box<dyn std::error::Error>> {
        self.map.cabled(agent, self.memory, cables)
    }

    fn retire(&self, agent: &str, union: &str) -> Result<harness::Out, Box<dyn std::error::Error>> {
        self.map.wired(agent, self.memory, &["--retire", union])
    }

    fn thing(&self, agent: &str, name: &str) -> Result<harness::Out, Box<dyn std::error::Error>> {
        self.map.wired(agent, self.memory, &["--thing", name])
    }
}

// the two sides of a cable are things that the memory talks about, in the name of who says it, held by the cable; a thing that is
// on two cables is one mention.
#[test]
fn the_sides_of_a_cable_are_things_the_memory_talks_about() -> TestResult {
    let shop = Shop::new()?;
    assert_eq!(shop.row("Alpha Unit")?, "");
    shop.cable("bo", &[AB, CB])?;
    assert_eq!(shop.row("Alpha Unit")?, "bo|1|-");
    assert_eq!(shop.row("Beta Unit")?, "bo|1|-");
    assert_eq!(shop.row("Gamma Unit")?, "bo|1|-");
    assert_eq!(
        shop.map.text(&format!(
            "SELECT count(*) FROM mention WHERE memory = {}",
            shop.memory
        ))?,
        "3"
    );
    Ok(())
}

// a mention that was alive keeps the agent that said it, the one of a cable and the one said by hand; a cable of another agent
// does not take it.
#[test]
fn a_mention_that_was_alive_keeps_who_said_it() -> TestResult {
    let shop = Shop::new()?;
    shop.thing("bo", "Alpha Unit")?;
    shop.cable("ana", &[AB])?;
    assert_eq!(shop.row("Alpha Unit")?, "bo|0|-");
    assert_eq!(shop.row("Beta Unit")?, "ana|1|-");
    shop.cable("bo", &[AB])?;
    assert_eq!(shop.row("Beta Unit")?, "ana|1|-");
    Ok(())
}

// a mention that a cable holds and that is then said by hand becomes said by hand, and stays with who put it, whoever says it now;
// the answer says that the thing was used; no cable retires it afterwards while the other side is still retired with its cable.
#[test]
fn a_mention_of_a_cable_that_is_said_by_hand_stays_when_the_cable_goes() -> TestResult {
    let shop = Shop::new()?;
    shop.cable("bo", &[AB])?;
    let out = shop.thing("ana", "Alpha Unit")?;
    assert!(has_line(&out, "  thing Alpha Unit", &["| used"]), "{out:?}");
    assert_eq!(shop.row("Alpha Unit")?, "bo|0|-");
    let gone = shop.retire("ana", RETIRE_AB)?;
    assert_eq!(
        lines(&gone, "  mention retired "),
        vec!["  mention retired Beta Unit"],
        "{gone:?}"
    );
    assert_eq!(shop.row("Alpha Unit")?, "bo|0|-");
    assert_eq!(shop.row("Beta Unit")?, "bo|1|retired");
    assert_eq!(shop.retired_by("Beta Unit")?, "ana");
    Ok(())
}

// a mention that was retired and is then said by hand comes back as said by hand, with who put it first, and the answer says used
// and no line of a retired mention.
#[test]
fn a_retired_mention_that_is_said_by_hand_comes_back() -> TestResult {
    let shop = Shop::new()?;
    shop.cable("bo", &[AB])?;
    let gone = shop.retire("ana", RETIRE_AB)?;
    assert_eq!(lines(&gone, "  mention retired ").len(), 2, "{gone:?}");
    assert_eq!(shop.row("Alpha Unit")?, "bo|1|retired");
    let back = shop.thing("ana", "Alpha Unit")?;
    assert!(
        has_line(&back, "  thing Alpha Unit", &["| used"]),
        "{back:?}"
    );
    assert!(lines(&back, "  mention retired ").is_empty(), "{back:?}");
    assert_eq!(shop.row("Alpha Unit")?, "bo|0|-");
    assert_eq!(shop.retired_by("Alpha Unit")?, "-");
    assert_eq!(shop.row("Beta Unit")?, "bo|1|retired");
    Ok(())
}

// a mention that was retired comes back when a cable has the thing on a side again, as a mention of a cable and with who put it.
#[test]
fn a_retired_mention_comes_back_with_a_new_cable() -> TestResult {
    let shop = Shop::new()?;
    shop.cable("bo", &[AB])?;
    shop.retire("bo", RETIRE_AB)?;
    shop.cable("ana", &[AB])?;
    assert_eq!(shop.row("Alpha Unit")?, "bo|1|-");
    assert_eq!(shop.row("Beta Unit")?, "bo|1|-");
    assert_eq!(shop.retired_by("Beta Unit")?, "-");
    Ok(())
}

// retiring the only cable that held a mention retires it, in the name of who retires, and the answer has a line for each.
#[test]
fn retiring_a_cable_retires_the_mention_that_only_it_held() -> TestResult {
    let shop = Shop::new()?;
    shop.cable("bo", &[AB])?;
    let gone = shop.retire("ana", RETIRE_AB)?;
    assert_eq!(
        first_line(&gone),
        format!(
            "wired #{} | things 0 | cables 0 | retired 1 | aliases 0",
            shop.memory
        )
    );
    assert!(
        has_whole_line(&gone, "  mention retired Alpha Unit"),
        "{gone:?}"
    );
    assert!(
        has_whole_line(&gone, "  mention retired Beta Unit"),
        "{gone:?}"
    );
    assert_eq!(shop.row("Alpha Unit")?, "bo|1|retired");
    assert_eq!(shop.retired_by("Alpha Unit")?, "ana");
    assert_eq!(shop.retired_by("Beta Unit")?, "ana");
    Ok(())
}

// a thing that another live cable of the memory has on either of its sides keeps its mention.
#[test]
fn a_thing_that_another_cable_holds_keeps_its_mention() -> TestResult {
    let shop = Shop::new()?;
    shop.cable("bo", &[AB, CB, AC])?;
    let gone = shop.retire("bo", RETIRE_AB)?;
    assert!(lines(&gone, "  mention retired ").is_empty(), "{gone:?}");
    let middle = shop.retire("bo", "Gamma Unit | uses | Beta Unit")?;
    assert_eq!(
        lines(&middle, "  mention retired "),
        vec!["  mention retired Beta Unit"],
        "{middle:?}"
    );
    let last = shop.retire("bo", "Alpha Unit | marks | Gamma Unit")?;
    assert_eq!(lines(&last, "  mention retired ").len(), 2, "{last:?}");
    let shop = Shop::new()?;
    shop.cable("bo", &[AB, CB])?;
    let held_as_to = shop.retire("bo", RETIRE_AB)?;
    assert_eq!(
        lines(&held_as_to, "  mention retired "),
        vec!["  mention retired Alpha Unit"],
        "{held_as_to:?}"
    );
    assert_eq!(shop.row("Beta Unit")?, "bo|1|-");
    Ok(())
}

// the order itself holds a mention: a cable that it writes, or a thing that it says, keeps the mention and no line says it was
// retired.
#[test]
fn the_same_order_may_hold_the_mention() -> TestResult {
    let shop = Shop::new()?;
    shop.cable("bo", &[AB])?;
    let out = shop
        .map
        .wired("bo", shop.memory, &["--retire", RETIRE_AB, "--cable", AC])?;
    assert_eq!(
        lines(&out, "  mention retired "),
        vec!["  mention retired Beta Unit"],
        "{out:?}"
    );
    assert_eq!(shop.row("Alpha Unit")?, "bo|1|-");
    let by_hand = shop.map.wired(
        "bo",
        shop.memory,
        &[
            "--retire",
            "Alpha Unit | marks | Gamma Unit",
            "--thing",
            "Alpha Unit",
        ],
    )?;
    assert_eq!(
        lines(&by_hand, "  mention retired "),
        vec!["  mention retired Gamma Unit"],
        "{by_hand:?}"
    );
    assert_eq!(shop.row("Alpha Unit")?, "bo|0|-");
    assert!(
        !by_hand.stdout.contains("  mention retired Alpha Unit"),
        "{by_hand:?}"
    );
    Ok(())
}

// a mention said by hand is not retired with a cable.
#[test]
fn a_mention_said_by_hand_is_never_retired_with_a_cable() -> TestResult {
    let shop = Shop::new()?;
    shop.thing("bo", "Alpha Unit")?;
    shop.cable("bo", &[AB])?;
    let gone = shop.retire("bo", RETIRE_AB)?;
    assert_eq!(
        lines(&gone, "  mention retired "),
        vec!["  mention retired Beta Unit"],
        "{gone:?}"
    );
    assert_eq!(shop.row("Alpha Unit")?, "bo|0|-");
    Ok(())
}

// a thing of another drawer comes out with its drawer in the line of a retired mention.
#[test]
fn a_thing_of_another_drawer_is_said_with_its_drawer() -> TestResult {
    let shop = Shop::new()?;
    let printer = "Alpha Unit | uses | Shared Printer | done | Shared Printer serves Alpha Unit";
    let crane = format!(
        "Alpha Unit | uses | {} | done | Yard Crane lifts Alpha Unit",
        at("Yard Crane", "yard")
    );
    shop.cable("bo", &[printer, &crane])?;
    assert_eq!(shop.row("Shared Printer")?, "bo|1|-");
    let gone = shop.retire("bo", "Alpha Unit | uses | Shared Printer")?;
    assert!(
        has_whole_line(
            &gone,
            &format!("  mention retired Shared Printer@{}", shop.home)
        ),
        "{gone:?}"
    );
    assert!(
        !gone.stdout.contains("  mention retired Alpha Unit"),
        "{gone:?}"
    );
    let yard = shop.retire(
        "bo",
        &format!("Alpha Unit | uses | {}", at("Yard Crane", "yard")),
    )?;
    assert!(
        has_whole_line(
            &yard,
            &format!("  mention retired {}", at("Yard Crane", "yard"))
        ),
        "{yard:?}"
    );
    assert!(
        has_whole_line(&yard, "  mention retired Alpha Unit"),
        "{yard:?}"
    );
    Ok(())
}

// the mentions and the cables of another memory are not touched, and the same union there holds the mention of its own memory.
#[test]
fn another_memory_keeps_its_mentions() -> TestResult {
    let (shop, others) = Shop::with(&[(
        "Other notes",
        "Alpha Unit feeds Beta Unit, says the other note",
    )])?;
    let other = *others.first().ok_or("no other memory")?;
    shop.map.cabled(
        "bo",
        other,
        &["Alpha Unit | uses | Beta Unit | done | Alpha Unit feeds Beta Unit"],
    )?;
    shop.cable("bo", &[AB])?;
    shop.retire("bo", RETIRE_AB)?;
    let alpha = shop.id("Alpha Unit")?;
    assert_eq!(shop.map.mention(other, &alpha)?, "bo|1|-");
    assert_eq!(shop.map.live(other)?, "1");
    Ok(())
}
