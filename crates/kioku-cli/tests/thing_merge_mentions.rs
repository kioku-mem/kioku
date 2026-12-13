//! `kioku admin thing merge` and what the memories say about the things (the mentions) and the other names of a thing (the aliases):
//! what the other thing does not have passes whole, what it already has stays where it is and is reconciled, no mention is retired,
//! and the name of the thing that goes stays as an alias of the one that stays, with no memory and in the name of the owner.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::Seeing;

// nine ways in which a memory can talk about the two things: the mention of the thing that goes passes when the other thing has none
// of that memory (also a retired one); when the other has it, the one that goes stays, a retired one of the other comes back with the
// way of the one that goes, and a mention that only a cable holds becomes one said by hand when the one that goes was said by hand.
#[test]
fn a_mention_passes_whole_or_is_reconciled_with_the_one_the_other_thing_has() -> TestResult {
    let house = Seeing::new()?;
    let mut memory = Vec::new();
    for title in [
        "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
    ] {
        memory.push(house.save("bo", "app", title)?);
    }
    let gone = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let Ok([m1, m2, m3, m4, m5, m6, m7, m8, m9]) = <[i64; 9]>::try_from(memory) else {
        return Err("nine memories".into());
    };
    house.mention_row(m1, &gone, "bo", 0)?;
    house.mention_row(m2, &gone, "bo", 1)?;
    house.mention_row(m3, &gone, "bo", 0)?;
    house.mention_row(m3, &stays, "bo", 1)?;
    house.mention_row(m4, &gone, "bo", 1)?;
    house.mention_row(m4, &stays, "bo", 0)?;
    house.mention_row(m5, &gone, "bo", 0)?;
    house.mention_row(m5, &stays, "bo", 1)?;
    house.retire_mention(m5, &stays)?;
    house.mention_row(m6, &gone, "bo", 1)?;
    house.mention_row(m6, &stays, "bo", 1)?;
    house.retire_mention(m6, &stays)?;
    house.mention_row(m7, &gone, "bo", 1)?;
    house.retire_mention(m7, &gone)?;
    house.mention_row(m8, &gone, "bo", 1)?;
    house.retire_mention(m8, &gone)?;
    house.mention_row(m8, &stays, "bo", 0)?;
    house.mention_row(m9, &gone, "bo", 1)?;
    house.retire_mention(m9, &gone)?;
    house.mention_row(m9, &stays, "bo", 1)?;
    house.retire_mention(m9, &stays)?;
    let authors = house.mention_authors()?;
    let outside = house.outside()?;
    let rows = house.cell("SELECT count(*) FROM mention")?;

    let out = house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;

    assert_eq!(
        out.stdout,
        "merged Old Gate | machine | drawer yard | into Front Gate | machine | drawer app | cables 0 | retired 0 | mentions 3 | aliases 1\n  mentions left in the merged thing: 6\n"
    );
    let (g, s) = (&gone, &stays);
    let expected = [
        (m1, format!("{s}/0/1")),
        (m2, format!("{s}/1/1")),
        (m3, format!("{g}/0/1 {s}/0/1")),
        (m4, format!("{g}/1/1 {s}/0/1")),
        (m5, format!("{g}/0/1 {s}/0/1")),
        (m6, format!("{g}/1/1 {s}/1/1")),
        (m7, format!("{s}/1/0")),
        (m8, format!("{g}/1/0 {s}/0/1")),
        (m9, format!("{g}/1/0 {s}/1/0")),
    ];
    for (number, mentions) in expected {
        assert_eq!(house.mentions_of(number)?, mentions, "memory {number}");
    }
    assert_eq!(house.cell("SELECT count(*) FROM mention")?, rows);
    assert_eq!(
        house.cell("SELECT count(*) FROM mention WHERE retired_at IS NOT NULL")?,
        "4",
        "only the mentions that were retired before stay retired: no merge retires one"
    );
    assert_eq!(house.mention_authors()?, authors, "who said it and when");
    assert_eq!(house.outside()?, outside);
    Ok(())
}

// a cable of the thing that goes that would stay with itself is retired, and the mention that only it held is not retired: the memory
// still talks about the thing.
#[test]
fn no_mention_is_retired_when_the_cable_that_held_it_is_retired() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Valve note")?;
    let gone = house.thing("app", "Relief Valve", "relief valve", "machine", "bo")?;
    let stays = house.thing("app", "Pressure Tank", "pressure tank", "machine", "bo")?;
    let cable = house.memory_cable((&gone, "part_of", &stays, "done"), memory, "bo")?;
    house.mention_row(memory, &gone, "bo", 1)?;
    house.mention_row(memory, &stays, "bo", 1)?;

    let out = house.done(&["merge", "Relief Valve", "--into", "Pressure Tank"])?;

    assert_eq!(
        out.stdout,
        "merged Relief Valve | machine | drawer app | into Pressure Tank | machine | drawer app | cables 0 | retired 1 | mentions 0 | aliases 1\n  retired | to itself 1 | repeated 0\n  mentions left in the merged thing: 1\n"
    );
    assert_eq!(house.cable_ends(&cable)?, format!("{gone}>{stays}:0:pat"));
    assert_eq!(
        house.mentions_of(memory)?,
        format!("{gone}/1/1 {stays}/1/1")
    );
    Ok(())
}

// the aliases of the thing that goes pass with the same row, its memory and who gave it; the one that the other thing already has,
// the one that is the name of the other thing and the one that is its own name stay; its name becomes an alias of the other thing,
// with no memory and in the name of the owner.
#[test]
fn the_aliases_pass_and_the_name_of_the_thing_that_goes_stays_as_an_alias() -> TestResult {
    let house = Seeing::new()?;
    let (m1, m2) = (
        house.save("bo", "yard", "Yard note")?,
        house.save("bo", "yard", "Crane note")?,
    );
    let gone = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    house.alias(&gone, "Gatekeeper", "gatekeeper", Some(m1))?;
    house.alias(&gone, "The Wicket", "the wicket", None)?;
    house.alias(&gone, "Swing Door", "swing door", Some(m2))?;
    house.alias(&gone, "Gate Door", "gate door", None)?;
    house.alias(&stays, "Gate Door", "gate door", None)?;
    house.alias(&gone, "FRONT GATE", "front gate", None)?;
    house.alias(&gone, "OLD GATE", "old gate", None)?;
    let keeper = house.cell("SELECT id FROM thing_alias WHERE plain = 'gatekeeper'")?;
    let own_door = house.cell(&format!(
        "SELECT id FROM thing_alias WHERE plain = 'gate door' AND thing = {stays}"
    ))?;
    let outside = house.outside()?;

    let out = house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;

    assert_eq!(
        out.stdout,
        "merged Old Gate | machine | drawer yard | into Front Gate | machine | drawer app | cables 0 | retired 0 | mentions 0 | aliases 4\n"
    );
    assert_eq!(
        house.aliases_of(&stays)?,
        format!(
            "gate door:-:pat gatekeeper:{m1}:bo old gate:-:pat swing door:{m2}:bo the wicket:-:pat"
        )
    );
    assert_eq!(
        house.aliases_of(&gone)?,
        "front gate:-:pat gate door:-:pat old gate:-:pat"
    );
    assert_eq!(
        house.cell("SELECT id FROM thing_alias WHERE plain = 'gatekeeper'")?,
        keeper,
        "a pass is the same row"
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT id FROM thing_alias WHERE plain = 'gate door' AND thing = {stays}"
        ))?,
        own_door
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT alias || '|' || (at GLOB '[0-9][0-9][0-9][0-9]-*') FROM thing_alias WHERE thing = {stays} AND plain = 'old gate'"
        ))?,
        "Old Gate|1",
        "the name is stored as it was written"
    );
    assert_eq!(house.cell("SELECT count(*) FROM thing_alias")?, "8");
    assert_eq!(house.outside()?, outside);
    Ok(())
}

// the name of the thing that goes is not written as an alias when the other thing is called the same (in another drawer), and it is not
// written twice when the other thing already has it; the one that has the plain form of the name of the thing that goes stays.
#[test]
fn the_name_of_the_thing_that_goes_is_written_once_and_never_for_a_thing_called_the_same()
-> TestResult {
    let house = Seeing::new()?;
    let pump_yard = house.thing("yard", "Pump", "pump", "machine", "bo")?;
    let pump_lab = house.thing("lab", "Pump", "pump", "machine", "bo")?;
    house.alias(&pump_yard, "Water Pump", "water pump", None)?;
    let rack = house.thing("app", "Rack", "rack", "data", "bo")?;
    let shelf = house.thing("app", "Shelf", "shelf", "data", "bo")?;
    house.alias(&shelf, "Rack", "rack", None)?;
    // saved before the things exist, so that saving wires none of them
    let memory = house.save("bo", "app", "Cask note")?;
    let cask = house.thing("app", "Cask", "cask", "machine", "bo")?;
    let barrel = house.thing("app", "Barrel", "barrel", "machine", "bo")?;
    house.alias(&cask, "CASK", "cask", Some(memory))?;

    let (from, into) = (at("Pump", "yard"), at("Pump", "lab"));
    let out = house.done(&["merge", &from, "--into", &into])?;
    assert_eq!(
        out.stdout,
        "merged Pump | machine | drawer yard | into Pump | machine | drawer lab | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(house.aliases_of(&pump_lab)?, "water pump:-:pat");

    let out = house.done(&["merge", "Rack", "--into", "Shelf"])?;
    assert_eq!(
        out.stdout,
        "merged Rack | data | drawer app | into Shelf | data | drawer app | cables 0 | retired 0 | mentions 0 | aliases 0\n"
    );
    assert_eq!(
        house.merged_into(&rack)?,
        shelf,
        "the name rules over the alias"
    );
    assert_eq!(house.aliases_of(&shelf)?, "rack:-:pat");

    let out = house.done(&["merge", "Cask", "--into", "Barrel"])?;
    assert_eq!(
        out.stdout,
        "merged Cask | machine | drawer app | into Barrel | machine | drawer app | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(house.aliases_of(&barrel)?, "cask:-:pat");
    assert_eq!(
        house.aliases_of(&cask)?,
        format!("cask:{memory}:bo"),
        "an alias with the plain form of its own name stays"
    );
    Ok(())
}
