//! The stop of `kioku wire`: a thing with a kind that the order would make, when the drawer of the memory holds one that looks like it,
//! stops the order with status 4, says the similar things and three ways out, and writes nothing. `--new` makes it anyway.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;
#[path = "support/stopping.rs"]
mod stopping;

use harness::TestResult;
use seeing::Seeing;
use stopping::stop_text;

// the stop is status 4, the whole text is on the normal output, the error output is empty, nothing is written, and the text is
// this one, byte by byte; the thing that was named is neither made nor mentioned.
#[test]
fn a_similar_thing_stops_the_order_and_writes_nothing() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln notes")?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let out = house.stopped("bo", memory, &["--thing", "Pottery Kilns:machine"])?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Pottery Kilns | machine | drawer app",
                "    like Pottery Kiln | machine | drawer app",
            ]
        )
    );
    assert_eq!(house.things_in("app")?, "1");
    assert_eq!(house.cell("SELECT count(*) FROM mention")?, "0");
    Ok(())
}

// `--new` makes the thing that stopped, with the first line and the thing line that `wire` always says, and the mention.
#[test]
fn new_makes_the_thing_after_the_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln notes")?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let args = ["--thing", "Pottery Kilns:machine"];
    house.stopped("bo", memory, &args)?;
    let out = house.wired("bo", memory, &["--thing", "Pottery Kilns:machine", "--new"])?;
    let first = out.stdout.lines().next().unwrap_or_default();
    assert_eq!(
        first,
        format!("wired #{memory} | things 1 | cables 0 | retired 0 | aliases 0")
    );
    assert!(
        out.stdout
            .contains("  thing Pottery Kilns | new | machine\n"),
        "{out:?}"
    );
    assert!(!out.stdout.contains("stopped"), "{out:?}");
    assert_eq!(house.things_in("app")?, "2");
    assert_eq!(
        house.cell(
            "SELECT drawer || '|' || name || '|' || plain || '|' || kind || '|' || agent FROM thing WHERE plain = 'pottery kilns'"
        )?,
        "app|Pottery Kilns|pottery kilns|machine|bo"
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory} AND thing = (SELECT id FROM thing WHERE plain = 'pottery kilns')"
        ))?,
        "1"
    );
    Ok(())
}

// several new things stop together, a block for each one that looks like something, in the order they were written; the one that
// looks like nothing is not in the text and is not made either.
#[test]
fn several_new_things_stop_in_the_order_they_were_written() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Workshop")?;
    house.thing("app", "Glaze Mixer", "glaze mixer", "machine", "bo")?;
    house.thing("app", "Hoist Crane", "hoist crane", "machine", "bo")?;
    let args = [
        "--thing",
        "Fresh Idea:machine",
        "--thing",
        "Hoist Cranes:machine",
        "--thing",
        "Glaze Mixers:machine",
    ];
    let out = house.stopped("bo", memory, &args)?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Hoist Cranes | machine | drawer app",
                "    like Hoist Crane | machine | drawer app",
                "  new Glaze Mixers | machine | drawer app",
                "    like Glaze Mixer | machine | drawer app",
            ]
        )
    );
    assert_eq!(house.things_in("app")?, "2");
    let mut again = args.to_vec();
    again.push("--new");
    let made = house.wired("bo", memory, &again)?;
    assert!(
        made.stdout
            .starts_with(&format!("wired #{memory} | things 3 "))
    );
    assert_eq!(house.things_in("app")?, "5");
    Ok(())
}

// the most alike first, at the same likeness by plain form and then by age, at most five, and `and <k> more` for the rest, with
// the kind of each one or `no kind` and its drawer.
#[test]
fn the_alike_things_come_most_alike_first_and_five_at_most() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Chains")?;
    for (name, kind) in [
        ("Anchor Chain Link", "machine"),
        ("Anchor Chain Hook", "machine"),
        ("Anchor Chainz", "machine"),
        ("Anchor Chains", "machine"),
        ("Anchor Chain Pin", "program"),
        ("Anchor Chain B", ""),
        ("Anchor Chain A", "machine"),
    ] {
        house.thing("app", name, &name.to_lowercase(), kind, "bo")?;
    }
    let out = house.stopped("bo", memory, &["--thing", "Anchor Chain:machine"])?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Anchor Chain | machine | drawer app",
                "    like Anchor Chain A | machine | drawer app",
                "    like Anchor Chain B | no kind | drawer app",
                "    like Anchor Chain Pin | program | drawer app",
                "    like Anchor Chains | machine | drawer app",
                "    like Anchor Chainz | machine | drawer app",
                "    and 2 more",
            ]
        )
    );
    Ok(())
}

// with six alike things the sixth is counted in `and 1 more` and the first five are listed; with exactly five nothing is counted.
#[test]
fn the_count_of_the_rest_is_there_only_when_there_is_a_rest() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Ropes")?;
    for letter in ["A", "B", "C", "D", "E", "F"] {
        let name = format!("Rope Coil {letter}");
        house.thing("app", &name, &name.to_lowercase(), "machine", "bo")?;
    }
    let six = house.stopped("bo", memory, &["--thing", "Rope Coil:machine"])?;
    assert!(six.stdout.contains("\n    and 1 more\n"), "{six:?}");
    assert!(
        six.stdout
            .contains("    like Rope Coil E | machine | drawer app\n")
    );
    assert!(!six.stdout.contains("Rope Coil F"), "{six:?}");
    assert_eq!(six.stdout.matches("\n    like ").count(), 5);
    for letter in ["A", "B", "C", "D", "E"] {
        let name = format!("Mast Step {letter}");
        house.thing("app", &name, &name.to_lowercase(), "machine", "bo")?;
    }
    let five = house.stopped("bo", memory, &["--thing", "Mast Step:machine"])?;
    assert!(!five.stdout.contains(" more\n"), "{five:?}");
    assert_eq!(five.stdout.matches("\n    like ").count(), 5);
    Ok(())
}

// at the same likeness two things with one plain form (two kinds) come the older first; and with other plain forms the plain
// form decides, not the name as it was written (a lower case letter after a capital one).
#[test]
fn ties_go_by_plain_form_and_then_by_age() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Planks")?;
    house.thing("app", "Hull Plank", "hull plank", "program", "bo")?;
    house.thing("app", "Hull Plank", "hull plank", "machine", "bo")?;
    let kinds = house.stopped("bo", memory, &["--thing", "Hull Plankz:machine"])?;
    assert_eq!(
        kinds.stdout,
        stop_text(
            memory,
            &[
                "  new Hull Plankz | machine | drawer app",
                "    like Hull Plank | program | drawer app",
                "    like Hull Plank | machine | drawer app",
            ]
        )
    );
    house.thing("app", "Zine Coil", "zine coil", "machine", "bo")?;
    house.thing("app", "bine Coil", "bine coil", "machine", "bo")?;
    let names = house.stopped("bo", memory, &["--thing", "Pine Coil:machine"])?;
    assert_eq!(
        names.stdout,
        stop_text(
            memory,
            &[
                "  new Pine Coil | machine | drawer app",
                "    like bine Coil | machine | drawer app",
                "    like Zine Coil | machine | drawer app",
            ]
        )
    );
    Ok(())
}

// the likeness decides before the plain form: a closer name comes before one that sorts earlier.
#[test]
fn the_most_alike_comes_before_one_that_sorts_earlier() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Lamps")?;
    house.thing(
        "app",
        "Aaa Brass Lampshade",
        "aaa brass lampshade",
        "machine",
        "bo",
    )?;
    house.thing("app", "Brass Lamps", "brass lamps", "machine", "bo")?;
    let out = house.stopped("bo", memory, &["--thing", "Brass Lamp:machine"])?;
    let like: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("    like "))
        .collect();
    assert_eq!(
        like.first().copied(),
        Some("    like Brass Lamps | machine | drawer app"),
        "{out:?}"
    );
    Ok(())
}

// the same new thing written twice is one block, and with `--new` one thing and one mention.
#[test]
fn the_same_new_thing_twice_is_one_block_and_one_thing() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Pumps")?;
    house.thing("app", "Bilge Pump", "bilge pump", "machine", "bo")?;
    let args = [
        "--thing",
        "Bilge Pumps:machine",
        "--thing",
        "Bilge Pumps:machine",
    ];
    let out = house.stopped("bo", memory, &args)?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Bilge Pumps | machine | drawer app",
                "    like Bilge Pump | machine | drawer app",
            ]
        )
    );
    let mut again = args.to_vec();
    again.push("--new");
    let made = house.wired("bo", memory, &again)?;
    assert!(
        made.stdout
            .starts_with(&format!("wired #{memory} | things 1 "))
    );
    assert_eq!(house.things_in("app")?, "2");
    assert_eq!(
        house.cell(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory}"
        ))?,
        "1"
    );
    Ok(())
}

// all or nothing: next to the thing that stops there are one that already exists, one that would be given its kind and an alias,
// and none of them is written (the mention, the kind and the alias stay as they were).
#[test]
fn the_stop_leaves_the_things_that_were_fine_unwritten() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Hulls")?;
    house.thing("app", "Hull Plank", "hull plank", "machine", "bo")?;
    house.thing("app", "Loose Cleat", "loose cleat", "", "bo")?;
    house.thing("app", "Bow Winch", "bow winch", "machine", "bo")?;
    let args = [
        "--thing",
        "Hull Plank:machine",
        "--thing",
        "Loose Cleat:machine",
        "--alias",
        "Strake = Bow Winch:machine",
        "--thing",
        "Hull Planks:machine",
    ];
    let out = house.stopped("bo", memory, &args)?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Hull Planks | machine | drawer app",
                "    like Hull Plank | machine | drawer app",
            ]
        )
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE kind IS NULL")?,
        "1"
    );
    assert_eq!(house.cell("SELECT count(*) FROM thing_alias")?, "0");
    assert_eq!(house.cell("SELECT count(*) FROM mention")?, "0");
    let mut again = args.to_vec();
    again.push("--new");
    let made = house.wired("bo", memory, &again)?;
    assert!(
        made.stdout
            .contains("  thing Loose Cleat | adopted | machine\n")
    );
    assert!(
        made.stdout
            .contains("  thing Hull Plank | used | machine\n")
    );
    assert!(
        made.stdout
            .contains("  thing Hull Planks | new | machine\n")
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM thing_alias WHERE plain = 'strake'")?,
        "1"
    );
    assert_eq!(
        house.cell(&format!(
            "SELECT count(*) FROM mention WHERE memory = {memory}"
        ))?,
        "3"
    );
    Ok(())
}

// the ways out that the stop says work: naming the thing with its kind uses it, giving the name as an alias points it to the thing
// and the next order uses it by that alias.
#[test]
fn the_ways_out_that_the_stop_says_work() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Hammers")?;
    house.thing("app", "Forge Hammer", "forge hammer", "machine", "bo")?;
    house.stopped("bo", memory, &["--thing", "Forge Hammers:machine"])?;
    let by_kind = house.wired("bo", memory, &["--thing", "Forge Hammer:machine"])?;
    assert!(
        by_kind
            .stdout
            .contains("  thing Forge Hammer | used | machine\n")
    );
    house.wired(
        "bo",
        memory,
        &["--alias", "Forge Hammers = Forge Hammer:machine"],
    )?;
    assert_eq!(
        house.cell("SELECT count(*) FROM thing_alias WHERE plain = 'forge hammers'")?,
        "1"
    );
    let by_alias = house.wired("bo", memory, &["--thing", "Forge Hammers:machine"])?;
    assert!(
        by_alias
            .stdout
            .contains("  thing Forge Hammer | used | machine | alias Forge Hammers\n"),
        "{by_alias:?}"
    );
    assert_eq!(house.things_in("app")?, "1");
    Ok(())
}

// the likeness is of the plain form: capitals and accents do not count, in the name that is written or in the name that is stored.
#[test]
fn the_plain_form_decides_not_the_written_name() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Cafes")?;
    house.thing("app", "Caf\u{e9} Bar", "cafe bar", "site", "bo")?;
    let out = house.stopped("bo", memory, &["--thing", "CAFE BAR CREW:site"])?;
    assert!(
        out.stdout
            .contains("    like Caf\u{e9} Bar | site | drawer app\n"),
        "{out:?}"
    );
    house.thing(
        "app",
        "Cr\u{e8}me Br\u{fb}l\u{e9}e",
        "creme brulee",
        "site",
        "bo",
    )?;
    let second = house.stopped("bo", memory, &["--thing", "Creme Brulee Bar:site"])?;
    assert!(
        second
            .stdout
            .contains("    like Cr\u{e8}me Br\u{fb}l\u{e9}e | site | drawer app\n"),
        "{second:?}"
    );
    house.thing(
        "app",
        "\u{d1}and\u{fa} El\u{e9}ctrico",
        "nandu electrico",
        "site",
        "bo",
    )?;
    let third = house.stopped(
        "bo",
        memory,
        &["--thing", "\u{d1}andu El\u{e9}ctrico Kit:site"],
    )?;
    assert!(
        third
            .stdout
            .contains("like \u{d1}and\u{fa} El\u{e9}ctrico | site | drawer app\n"),
        "{third:?}"
    );
    Ok(())
}

// a name between a fifth and nine twentieths alike to a thing of the drawer does not stop the order, and `kioku thing` shows that
// same thing for that name: the pair `glaze tank` and `glaze kiln` has 6 trigrams in common and 16 in the union (0.375), so it is
// over 1/5 and under 9/20, and the same pair fixes the two floors from the terminal.
#[test]
fn a_pair_between_the_two_floors_is_shown_and_does_not_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln notes")?;
    house.thing("app", "Glaze Kiln", "glaze kiln", "machine", "bo")?;
    let seen = house.refuses("bo", "house", &["Glaze Tank", "--drawer", "app"], 1)?;
    assert!(
        seen.stderr
            .lines()
            .any(|line| line == "  Glaze Kiln | machine | drawer app"),
        "{seen:?}"
    );
    let made = house.wired("bo", memory, &["--thing", "Glaze Tank:machine"])?;
    assert!(
        made.stdout.contains("  thing Glaze Tank | new | machine\n"),
        "{made:?}"
    );
    assert_eq!(house.things_in("app")?, "2");
    Ok(())
}

// a thing whose name has no letter or digit is still alike by its alias: the more alike of the name and the aliases counts, and a name
// with nothing in it is worth less than any alias that has something in common.
#[test]
fn a_thing_with_no_letters_is_alike_by_its_alias() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Router notes")?;
    let signs = house.thing("app", "+++", "+++", "machine", "bo")?;
    house.alias(&signs, "Router", "router", None)?;
    let out = house.stopped("bo", memory, &["--thing", "Routers:machine"])?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Routers | machine | drawer app",
                "    like +++ | machine | drawer app",
            ]
        )
    );
    Ok(())
}

// a thing without a kind that the order adopts is shown as it was before the order, with no kind, and never with the kind that the
// order does not get to write; the thing keeps no kind in the database.
#[test]
fn an_adopted_thing_is_shown_with_no_kind() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Hammer notes")?;
    house.thing("app", "Hammer", "hammer", "", "bo")?;
    let kind = "SELECT ifnull(kind, 'none') FROM thing WHERE plain = 'hammer'";
    let two_names = house.stopped(
        "bo",
        memory,
        &["--thing", "Hammer:machine", "--thing", "Hammers:machine"],
    )?;
    assert_eq!(
        two_names.stdout,
        stop_text(
            memory,
            &[
                "  new Hammers | machine | drawer app",
                "    like Hammer | no kind | drawer app",
            ]
        )
    );
    assert_eq!(house.cell(kind)?, "none");
    let two_kinds = house.stopped(
        "bo",
        memory,
        &["--thing", "Hammer:machine", "--thing", "Hammer:program"],
    )?;
    assert_eq!(
        two_kinds.stdout,
        stop_text(
            memory,
            &[
                "  new Hammer | program | drawer app",
                "    like Hammer | no kind | drawer app",
            ]
        )
    );
    assert_eq!(house.cell(kind)?, "none");
    Ok(())
}

// the block that goes with a failure says the adopted thing the same way.
#[test]
fn an_adopted_thing_is_shown_with_no_kind_next_to_a_failure() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Hammer notes")?;
    house.thing("app", "Hammer", "hammer", "", "bo")?;
    let out = house.wire_refused(
        "bo",
        memory,
        &[
            "--thing",
            "Hammer:machine",
            "--thing",
            "Hammers:machine",
            "--thing",
            "Nameless",
        ],
        1,
    )?;
    assert!(
        out.stderr
            .lines()
            .any(|line| line == "    like Hammer | no kind | drawer app"),
        "{out:?}"
    );
    assert!(!out.stderr.contains("like Hammer | machine"), "{out:?}");
    assert_eq!(
        house.cell("SELECT ifnull(kind, 'none') FROM thing WHERE plain = 'hammer'")?,
        "none"
    );
    Ok(())
}

// the blocks come in the order in which each thing was first written, also when a new thing is written first with no kind and then
// with one: that is the order of the lines `thing` of the same order made with `--new`.
#[test]
fn the_blocks_follow_the_first_time_each_thing_was_written() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln notes")?;
    house.thing("app", "Kiln", "kiln", "machine", "bo")?;
    house.thing("app", "Oven", "oven", "machine", "bo")?;
    let order = [
        "--thing",
        "Kilns",
        "--thing",
        "Ovens:machine",
        "--thing",
        "Kilns:machine",
    ];
    let stopped = house.stopped("bo", memory, &order)?;
    assert_eq!(
        stopped.stdout,
        stop_text(
            memory,
            &[
                "  new Kilns | machine | drawer app",
                "    like Kiln | machine | drawer app",
                "  new Ovens | machine | drawer app",
                "    like Oven | machine | drawer app",
            ]
        )
    );
    let mut again = order.to_vec();
    again.push("--new");
    let made = house.wired("bo", memory, &again)?;
    let kilns = made.stdout.find("  thing Kilns | new");
    let ovens = made.stdout.find("  thing Ovens | new");
    assert!(
        kilns.is_some() && ovens.is_some() && kilns < ovens,
        "{made:?}"
    );
    Ok(())
}
