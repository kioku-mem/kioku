//! `kioku admin thing merge` and the mark of the merge: who, when and into which; the chains of earlier merges follow the thing that
//! stays; nothing is deleted or written outside the map; the two things may be in two drawers, named with `@<drawer>` or with the alias
//! of a drawer, with a kind or without; what is personal merges inside its own drawer.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::Seeing;

// the thing that goes is marked with the owner, the hour of the database and the thing that stays, and stays in its drawer; the thing that
// stays is alive; nothing is deleted or made but the one alias; the kind, the name and the mark of fixed of each thing do not change; the
// events, the memories and the tasks are as they were; the foreign keys hold.
#[test]
fn the_thing_that_goes_is_marked_and_nothing_is_deleted_or_written_outside_the_map() -> TestResult {
    let house = Seeing::new()?;
    let gone = house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let before = house.cell("SELECT count(*) FROM thing")?;
    let outside = house.outside()?;

    house.done(&["merge", "Old Gate", "--into", "Front Gate"])?;

    assert_eq!(
        house.cell(&format!(
            "SELECT merged_by || '|' || merged_into || '|' || (merged_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z') FROM thing WHERE id = {gone}"
        ))?,
        format!("pat|{stays}|1")
    );
    house.recent(&format!("(SELECT merged_at FROM thing WHERE id = {gone})"))?;
    assert_eq!(house.merged_into(&stays)?, "-");
    assert_eq!(
        house.drawer_of(&gone)?,
        "yard",
        "the thing that goes stays in its drawer"
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM thing")?,
        before,
        "no thing is deleted or made"
    );
    assert_eq!(house.outside()?, outside);
    assert_eq!(house.cell("SELECT count(*) FROM thing_move")?, "0");
    assert_eq!(
        house.cell("SELECT count(*) FROM pragma_foreign_key_check")?,
        "0"
    );
    Ok(())
}

// a chain of earlier merges, F into D, D into C and C into A (D was made before C, so that a single recursive change would write D before
// C, and the chain is three hops long, so that one wave of changes is not enough), and a thing merged into A by hand: when A goes into B
// they all follow B, and none loses its hour or who merged it.
#[test]
fn the_things_merged_into_the_one_that_goes_follow_the_one_that_stays() -> TestResult {
    let house = Seeing::new()?;
    let top = house.thing("app", "Chain A", "chain a", "machine", "bo")?;
    let target = house.thing("app", "Chain B", "chain b", "machine", "bo")?;
    let deep = house.thing("app", "Chain D", "chain d", "machine", "bo")?;
    let middle = house.thing("app", "Chain C", "chain c", "machine", "bo")?;
    let side = house.thing("yard", "Chain E", "chain e", "machine", "bo")?;
    let tail = house.thing("app", "Chain F", "chain f", "machine", "bo")?;
    house.merge(&tail, &deep)?;
    house.merge(&deep, &middle)?;
    house.merge(&middle, &top)?;
    house.merge(&side, &top)?;
    let marks = house.cell(&format!(
        "SELECT group_concat(id || merged_at || merged_by, ';') FROM (SELECT * FROM thing WHERE id IN ({middle}, {deep}, {side}, {tail}) ORDER BY id)"
    ))?;

    house.done(&["merge", "Chain A", "--into", "Chain B"])?;

    for thing in [&top, &middle, &deep, &side, &tail] {
        assert_eq!(house.merged_into(thing)?, target, "thing {thing}");
    }
    assert_eq!(
        house.cell(&format!(
            "SELECT group_concat(id || merged_at || merged_by, ';') FROM (SELECT * FROM thing WHERE id IN ({middle}, {deep}, {side}, {tail}) ORDER BY id)"
        ))?,
        marks,
        "the ones merged before keep their hour and who merged them"
    );
    Ok(())
}

// the two things may be in two drawers, named with the drawer or with an alias of it; the kind of each one stays as it is, also when
// one has none, and so does the mark of fixed; two things of two other kinds merge and each keeps its own.
#[test]
fn the_two_things_may_be_in_two_drawers_with_or_without_a_kind() -> TestResult {
    let house = Seeing::new()?;
    house.drawer_alias("app", "workshop")?;
    house.drawer_alias("yard", "docks")?;
    house.thing("yard", "Old Gate", "old gate", "machine", "bo")?;
    house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    let (from, into) = (
        at("Old Gate:machine", "docks"),
        at("Front Gate", "workshop"),
    );
    let out = house.done(&["merge", &from, "--into", &into])?;
    assert_eq!(
        out.stdout,
        "merged Old Gate | machine | drawer yard | into Front Gate | machine | drawer app | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );

    let loose = house.fixed_thing("app", "Loose Bolt", "loose bolt", "")?;
    let set = house.thing("app", "Bolt Set", "bolt set", "data", "bo")?;
    let out = house.done(&["merge", "Loose Bolt", "--into", "Bolt Set:data"])?;
    assert_eq!(
        out.stdout,
        "merged Loose Bolt | no kind | drawer app | into Bolt Set | data | drawer app | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT (SELECT kind IS NULL FROM thing WHERE id = {loose}) || (SELECT fixed FROM thing WHERE id = {loose}) \
             || (SELECT kind FROM thing WHERE id = {set}) || (SELECT fixed FROM thing WHERE id = {set})"
        ))?,
        "11data0",
        "each keeps its kind and its mark of fixed"
    );

    house.thing("app", "Washer", "washer", "data", "bo")?;
    house.sql("INSERT INTO thing (drawer, name, plain, agent) VALUES ('yard', 'Washer Pack', 'washer pack', 'bo')")?;
    let out = house.done(&["merge", "Washer:data", "--into", &at("Washer Pack", "yard")])?;
    assert_eq!(
        out.stdout,
        "merged Washer | data | drawer app | into Washer Pack | no kind | drawer yard | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(
        house.cell("SELECT kind IS NULL FROM thing WHERE name = 'Washer Pack'")?,
        "1",
        "the one that stays does not take the kind of the one that goes"
    );

    let siren = house.thing("app", "Siren", "siren", "site", "bo")?;
    let horn = house.thing("app", "Horn", "horn", "machine", "bo")?;
    let out = house.done(&["merge", "Siren", "--into", "Horn"])?;
    assert_eq!(
        out.stdout,
        "merged Siren | site | drawer app | into Horn | machine | drawer app | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT (SELECT kind FROM thing WHERE id = {siren}) || (SELECT kind FROM thing WHERE id = {horn})"
        ))?,
        "sitemachine"
    );
    Ok(())
}

// a thing with no kind that lives beside one with a kind of the same name has no way to be named but an alias of its own: merging it
// there into the one with a kind leaves one thing of that name.
#[test]
fn a_thing_with_no_kind_beside_one_with_a_kind_is_named_by_an_alias_and_merged() -> TestResult {
    let house = Seeing::new()?;
    let bare = house.thing("app", "Nail", "nail", "", "bo")?;
    let kinded = house.thing("app", "Nail", "nail", "data", "bo")?;
    house.alias(&bare, "Spare Nail", "spare nail", None)?;

    let out = house.done(&["merge", "Spare Nail", "--into", "Nail:data"])?;

    assert_eq!(
        out.stdout,
        "merged Nail | no kind | drawer app | into Nail | data | drawer app | cables 0 | retired 0 | mentions 0 | aliases 1\n"
    );
    assert_eq!(house.merged_into(&bare)?, kinded);
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE plain = 'nail' AND merged_into IS NULL")?,
        "1"
    );
    Ok(())
}

// what is personal merges with what is personal, named with the drawer: its cables, one repeated cable that the owner retires, its mention
// and its alias pass, and the name of the thing that goes becomes an alias with no memory.
#[test]
fn what_is_personal_merges_inside_its_own_drawer() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("ana", "personal", "Walk note")?;
    let gone = house.thing("personal", "Walk Plan", "walk plan", "data", "ana")?;
    let stays = house.thing("personal", "Daily Walk", "daily walk", "data", "ana")?;
    let budget = house.thing("personal", "Budget", "budget", "data", "ana")?;
    let passing = house.memory_cable((&gone, "uses", &budget, "done"), memory, "ana")?;
    let repeated = house.memory_cable((&gone, "done_by", &budget, "done"), memory, "ana")?;
    house.memory_cable((&stays, "done_by", &budget, "done"), memory, "ana")?;
    house.mention_row(memory, &gone, "ana", 0)?;
    house.alias(&gone, "Stroll", "stroll", Some(memory))?;

    let out = house.done(&[
        "merge",
        &at("Walk Plan", "personal"),
        "--into",
        &at("Daily Walk", "personal"),
    ])?;

    assert_eq!(
        out.stdout,
        "merged Walk Plan | data | drawer personal | into Daily Walk | data | drawer personal | cables 1 | retired 1 | mentions 1 | aliases 2\n  retired | to itself 0 | repeated 1\n"
    );
    assert_eq!(house.merged_into(&gone)?, stays);
    assert_eq!(house.cable_ends(&passing)?, format!("{stays}>{budget}:1:-"));
    assert_eq!(
        house.cable_ends(&repeated)?,
        format!("{stays}>{budget}:0:pat")
    );
    assert_eq!(house.mentions_of(memory)?, format!("{stays}/0/1"));
    assert_eq!(
        house.aliases_of(&stays)?,
        format!("stroll:{memory}:ana walk plan:-:pat")
    );
    Ok(())
}
