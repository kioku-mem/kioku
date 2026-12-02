//! `kioku admin thing merge` refuses, and writes nothing, what is not there, what is the same thing, a drawer that cannot be named, what
//! is personal outside its drawer and what was already merged, each with its code and its cause.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::{Res, Seeing};

/// A house with a chain of merges, a merged thing that is the alias of the one that stays, two merged things with one name, and a
/// personal thing.
fn house() -> Res<Seeing> {
    let house = Seeing::new()?;
    house.drawer_alias("app", "workshop")?;
    let front = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;
    let old = house.thing("app", "Old Name", "old name", "machine", "bo")?;
    let oldest = house.thing("yard", "Oldest", "oldest", "machine", "bo")?;
    house.merge(&oldest, &old)?;
    house.merge(&old, &front)?;
    let cart = house.thing(&house.home, "Old Cart", "old cart", "machine", "bo")?;
    let new_cart = house.thing(&house.home, "New Cart", "new cart", "machine", "bo")?;
    house.merge(&cart, &new_cart)?;
    house.alias(&front, "Old Name", "old name", None)?;
    house.thing("personal", "Budget", "budget", "data", "ana")?;
    let (sconce_data, sconce_site) = (
        house.thing("app", "Sconce", "sconce", "data", "bo")?,
        house.thing("app", "Sconce", "sconce", "site", "bo")?,
    );
    let (wall, ceiling) = (
        house.thing("app", "Wall Light", "wall light", "data", "bo")?,
        house.thing("app", "Ceiling Light", "ceiling light", "site", "bo")?,
    );
    house.merge(&sconce_data, &wall)?;
    house.merge(&sconce_site, &ceiling)?;
    let (pole_low, pole_high) = (
        house.thing("yard", "Twin Pole", "twin pole", "machine", "bo")?,
        house.thing("app", "Twin Pole", "twin pole", "machine", "bo")?,
    );
    let (stay_low, stay_high) = (
        house.thing("yard", "Pole Yard", "pole yard", "machine", "bo")?,
        house.thing("app", "Pole App", "pole app", "machine", "bo")?,
    );
    house.merge(&pole_low, &stay_low)?;
    house.merge(&pole_high, &stay_high)?;
    Ok(house)
}

// a name that no thing has is `no thing`: with the drawer when one was written, and with every drawer but personal and system when not;
// what is personal is not looked for without the drawer; the text is what was written, in one line.
#[test]
fn a_name_that_no_thing_has_is_refused_saying_where_it_looked() -> TestResult {
    let house = house()?;
    let out = house.refused(&["merge", "No Such", "--into", "Front Gate"], 1)?;
    assert_eq!(
        out.stderr,
        "kioku: no thing 'No Such' in any drawer except personal and system\n"
    );
    let out = house.refused(&["merge", "Front Gate", "--into", "No Such"], 1)?;
    assert!(
        out.stderr.contains("no thing 'No Such' in any drawer"),
        "{out:?}"
    );
    house.refused_with(
        &["merge", "Front Gate:site", "--into", "Rail"],
        1,
        "no thing 'Front Gate:site' in any drawer",
    )?;
    house.refused_with(
        &["merge", "Rail", "--into", "Front Gate:person"],
        1,
        "no thing 'Front Gate:person' in any drawer",
    )?;
    let from = at("Front Gate", "yard");
    let out = house.refused(&["merge", &from, "--into", "Rail"], 1)?;
    assert_eq!(
        out.stderr,
        format!("kioku: no thing '{from}' in drawer yard\n")
    );
    let from = at("Front Gate", "workshop");
    let out = house.refused(&["merge", &from, "--into", "Rail:site"], 1)?;
    assert!(
        out.stderr.contains("no thing 'Rail:site' in any drawer"),
        "{out:?}"
    );
    house.refused_with(
        &["merge", "Budget", "--into", "Front Gate"],
        1,
        "no thing 'Budget' in any drawer except personal and system",
    )?;
    house.refused_with(
        &["merge", "Front Gate", "--into", "Budget"],
        1,
        "no thing 'Budget' in any drawer",
    )?;
    let out = house.refused(&["merge", "Back\\Door", "--into", "Rail"], 1)?;
    assert_eq!(
        out.stderr, "kioku: no thing 'Back\\\\Door' in any drawer except personal and system\n",
        "the text is escaped in one line"
    );
    Ok(())
}

// a thing is not merged into itself, however it is named: by its name, by an alias, with other capitals, with its kind or with its drawer
// (an id or an alias of it); the text says both as they were written and the stored name.
#[test]
fn a_thing_is_not_merged_into_itself_however_it_is_named() -> TestResult {
    let house = house()?;
    let front = house.cell("SELECT id FROM thing WHERE name = 'Front Gate'")?;
    house.alias(&front, "Gatekeeper", "gatekeeper", None)?;
    let out = house.refused(&["merge", "Front Gate", "--into", "Front Gate"], 1)?;
    assert_eq!(
        out.stderr,
        "kioku: 'Front Gate' and 'Front Gate' are the same thing (Front Gate, drawer app): a thing is not merged into itself\n"
    );
    house.refused_with(
        &["merge", "Gatekeeper", "--into", "Front Gate"],
        1,
        "'Gatekeeper' and 'Front Gate' are the same thing (Front Gate, drawer app)",
    )?;
    let from = at("Front Gate:machine", "app");
    house.refused_with(
        &["merge", &from, "--into", "front gate"],
        1,
        "are the same thing (Front Gate, drawer app)",
    )?;
    let from = at("FRONT GATE", "workshop");
    house.refused_with(
        &["merge", &from, "--into", "Gatekeeper:machine"],
        1,
        "are the same thing (Front Gate, drawer app)",
    )?;
    Ok(())
}

// a drawer that does not exist, an alias that is nobody's, `system` and an empty drawer after the at sign are the same refusal as the
// one of the other commands of the map, with the drawers that can be named (the house first, then by id) and never personal or system;
// each name is checked in its order and the text is what was written.
#[test]
fn a_drawer_that_cannot_be_named_is_refused_with_the_drawers_that_can() -> TestResult {
    let house = house()?;
    let list = format!("the drawers you see: {}, app, lab, yard\n", house.home);
    for (from, into, typed) in [
        (at("Front Gate", "nowhere"), "Rail".to_owned(), "nowhere"),
        ("Front Gate".to_owned(), at("Rail", "nowhere"), "nowhere"),
        (at("Front Gate", "system"), "Rail".to_owned(), "system"),
        ("Front Gate".to_owned(), at("Rail", "system"), "system"),
        (at("Rail", ""), "Front Gate".to_owned(), ""),
        ("Rail".to_owned(), at("Front Gate", ""), ""),
    ] {
        let out = house.refused(&["merge", &from, "--into", &into], 1)?;
        assert!(
            out.stderr.starts_with(&format!(
                "kioku: unknown drawer '{typed}': there is no drawer with that name or alias;"
            )),
            "{out:?}"
        );
        assert!(out.stderr.ends_with(&list), "{out:?}");
    }
    let from = at("No Such", "nowhere");
    house.refused_with(
        &["merge", &from, "--into", "Rail"],
        1,
        "unknown drawer 'nowhere'",
    )?;
    Ok(())
}

// what is personal merges only with what is personal in its own drawer: outside it, in either direction and with a thing of home, the
// refusal names the personal thing.
#[test]
fn what_is_personal_does_not_cross() -> TestResult {
    let house = house()?;
    let text = "kioku: what is personal does not cross: 'Budget' is in drawer personal and is merged only with another thing of that drawer\n";
    for (from, into) in [
        (at("Budget", "personal"), "Front Gate".to_owned()),
        ("Front Gate".to_owned(), at("Budget", "personal")),
        (at("Budget", "personal"), at("New Cart", &house.home)),
    ] {
        let out = house.refused(&["merge", &from, "--into", &into], 1)?;
        assert_eq!(out.stderr, text);
    }
    Ok(())
}

// what was merged is refused whatever way it is named, with the one that stayed at the end of the chain: the text names that one by the
// name stored and its drawer; the name of a merged thing that is also an alias of the one that stayed does not lead to it; the merged
// thing of the lowest number rules when several have the name, and the kind chooses among them.
#[test]
fn what_was_merged_is_refused_saying_which_one_stayed() -> TestResult {
    let house = house()?;
    let refused = |from: &str, into: &str| house.refused(&["merge", from, "--into", into], 1);
    let out = refused("Old Name", "Rail")?;
    assert_eq!(
        out.stderr,
        "kioku: thing 'Old Name' was merged into 'Front Gate' (drawer app): use that one\n"
    );
    for (from, into) in [
        ("Rail".to_owned(), "Old Name".to_owned()),
        (at("Old Name", "app"), "Rail".to_owned()),
        ("Old Name:machine".to_owned(), "Rail".to_owned()),
        (at("OLD NAME", "workshop"), "Rail".to_owned()),
        ("Oldest".to_owned(), "Rail".to_owned()),
        (at("Oldest", "yard"), "Rail".to_owned()),
    ] {
        let out = refused(&from, &into)?;
        assert!(
            out.stderr
                .contains("was merged into 'Front Gate' (drawer app): use that one"),
            "{from} {into}: {out:?}"
        );
    }
    let out = refused("Old Cart", "Rail")?;
    assert_eq!(
        out.stderr,
        format!(
            "kioku: thing 'Old Cart' was merged into 'New Cart' (drawer {}): use that one\n",
            house.home
        )
    );
    let into = at("Old Cart", &house.home);
    let out = refused("Rail", &into)?;
    assert!(out.stderr.contains("was merged into 'New Cart'"), "{out:?}");
    let out = refused("Sconce", "Rail")?;
    assert!(
        out.stderr
            .contains("thing 'Sconce' was merged into 'Wall Light'"),
        "{out:?}"
    );
    let out = refused("Sconce:site", "Rail")?;
    assert!(
        out.stderr.contains("was merged into 'Ceiling Light'"),
        "{out:?}"
    );
    let into = at("Sconce", "app");
    let out = refused("Rail", &into)?;
    assert!(
        out.stderr.contains("was merged into 'Wall Light'"),
        "{out:?}"
    );
    let out = refused("Twin Pole", "Rail")?;
    assert_eq!(
        out.stderr,
        "kioku: thing 'Twin Pole' was merged into 'Pole Yard' (drawer yard): use that one\n",
        "the merged thing of the lowest number rules across drawers"
    );
    Ok(())
}

// a merged thing does not stop the name of a live thing: a name that a live thing has is found, even when a merged thing was called
// the same, and the one that stayed is found by the alias that the merge left.
#[test]
fn a_live_name_is_found_and_the_alias_that_a_merge_left_leads_to_the_one_that_stayed() -> TestResult
{
    let house = house()?;
    let live = house.thing("yard", "Old Name", "old name", "machine", "bo")?;
    let rail = house.cell("SELECT id FROM thing WHERE name = 'Rail'")?;
    let out = house.done(&["merge", "Old Name", "--into", "Rail"])?;
    assert_eq!(
        out.stdout,
        "merged Old Name | machine | drawer yard | into Rail | machine | drawer app | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(house.merged_into(&live)?, rail);
    let front = house.cell("SELECT id FROM thing WHERE name = 'Front Gate'")?;
    assert_eq!(
        house.merged_into(&front)?,
        "-",
        "the one that stayed is not touched"
    );
    Ok(())
}
