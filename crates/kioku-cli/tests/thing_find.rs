//! `kioku thing` finding a thing: by its name or by an alias, read without capitals, accents, quotes or spare spaces; the kind
//! narrows; the name rules over the alias; a thing without a kind is shown like the rest; a merged thing does not count; and what is
//! badly written is refused before anything is looked at.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, head};

// a thing declared with `kioku wire` is found by its name and by an alias, and the first line says the stored name, the kind
// and the drawer, never what was typed or the alias.
#[test]
fn a_thing_that_wire_declared_is_found_by_its_name_and_by_an_alias() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln schedule")?;
    house.wire(
        "bo",
        memory,
        &[
            "--thing",
            "Pottery Kiln:machine",
            "--alias",
            "The Big Oven = Pottery Kiln",
        ],
    )?;
    let by_name = house.shows("bo", "app", &["Pottery Kiln"])?;
    assert_eq!(head(&by_name), "thing Pottery Kiln | machine | drawer app");
    let by_alias = house.shows("bo", "app", &["the big oven"])?;
    assert_eq!(head(&by_alias), "thing Pottery Kiln | machine | drawer app");
    Ok(())
}

// the name is read without the spaces at the edges of the whole text and of each of its parts, the name and the kind: a space
// beside the colon or at either end does not make a kind that is not on the list.
#[test]
fn a_name_is_read_without_the_spaces_at_its_edges() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    for typed in [
        " Pottery Kiln:machine",
        "Pottery Kiln:machine ",
        "  Pottery Kiln : machine  ",
        "Pottery Kiln: machine",
        "Pottery Kiln :machine",
    ] {
        let out = house.shows("bo", "app", &[typed])?;
        assert_eq!(
            head(&out),
            "thing Pottery Kiln | machine | drawer app",
            "{typed:?}"
        );
    }
    Ok(())
}

// capitals, spare spaces and quotes do not count, and a quote counts as a space.
#[test]
fn capitals_spaces_and_quotes_do_not_count() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.thing("app", "Rivet Gun", "rivet gun", "", "bo")?;
    for typed in [
        "pottery kiln",
        "POTTERY KILN",
        "pottery    kiln",
        "  pottery kiln  ",
        "\u{ab}Pottery\u{bb} Kiln",
        "\"Pottery\" Kiln",
        "pottery kiln:machine",
        "POTTERY KILN:machine",
    ] {
        let out = house.shows("bo", "app", &[typed])?;
        assert_eq!(
            head(&out),
            "thing Pottery Kiln | machine | drawer app",
            "{typed}"
        );
    }
    let quote = house.shows("bo", "app", &["rivet\"gun"])?;
    assert_eq!(head(&quote), "thing Rivet Gun | no kind | drawer app");
    Ok(())
}

// an accent does not count in either direction: the name or the alias with a mark is found by the letter alone and the other way
// round.
#[test]
fn accents_do_not_count_in_either_direction() -> TestResult {
    let house = Seeing::new()?;
    let oven = house.thing("app", "Caf\u{e9} Oven", "cafe oven", "machine", "bo")?;
    house.thing("app", "Plain Lamp", "plain lamp", "machine", "bo")?;
    house.alias(&oven, "Fourneau \u{c0} Gaz", "fourneau a gaz", None)?;
    for typed in [
        "Caf\u{e9} Oven",
        "CAFE oven",
        "caf\u{e9} OVEN",
        "Caf\u{e8} Oven",
        "fourneau \u{e0} gaz",
        "FOURNEAU A GAZ",
    ] {
        let out = house.shows("bo", "app", &[typed])?;
        assert_eq!(
            head(&out),
            "thing Caf\u{e9} Oven | machine | drawer app",
            "{typed}"
        );
    }
    let lamp = house.shows("bo", "app", &["Pl\u{e1}in Lamp"])?;
    assert_eq!(head(&lamp), "thing Plain Lamp | machine | drawer app");
    Ok(())
}

// an alias found by a memory and one that the owner wrote with no memory both find the thing, with the line of the thing.
#[test]
fn an_alias_with_a_memory_and_one_without_both_find_the_thing() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln schedule")?;
    let kiln = house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.alias(&kiln, "The Big Oven", "the big oven", Some(memory))?;
    house.alias(&kiln, "Clay Furnace", "clay furnace", None)?;
    for typed in [
        "the big oven",
        "THE BIG OVEN",
        "Clay Furnace",
        "clay   furnace",
        "the big oven:machine",
    ] {
        let out = house.shows("bo", "app", &[typed])?;
        assert_eq!(
            head(&out),
            "thing Pottery Kiln | machine | drawer app",
            "{typed}"
        );
    }
    Ok(())
}

// the kind narrows: with another kind the thing is not that one, and the answer says what was asked for.
#[test]
fn the_kind_narrows_the_search() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let out = house.refuses("bo", "app", &["pottery kiln:program"], 1)?;
    assert!(
        out.stderr.contains("no thing 'pottery kiln'") && out.stderr.contains("program"),
        "{out:?}"
    );
    Ok(())
}

// the name rules over the alias: a word that is the name of one thing and the alias of another gives the one that is called so.
#[test]
fn the_name_rules_over_the_alias() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Ficha", "ficha", "program", "bo")?;
    let other = house.thing("app", "Ficha de Google", "ficha de google", "channel", "bo")?;
    house.alias(&other, "Ficha", "ficha", None)?;
    let out = house.shows("bo", "app", &["ficha"])?;
    assert_eq!(head(&out), "thing Ficha | program | drawer app");
    let long = house.shows("bo", "app", &["ficha de google"])?;
    assert_eq!(head(&long), "thing Ficha de Google | channel | drawer app");
    Ok(())
}

// a thing without a kind is shown like the others, also one of the house.
#[test]
fn a_thing_without_a_kind_is_shown_like_the_others() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Rivet Gun", "rivet gun", "", "bo")?;
    house.thing(&house.home, "Shared Printer", "shared printer", "", "bo")?;
    let own = house.shows("bo", "app", &["rivet gun"])?;
    assert_eq!(head(&own), "thing Rivet Gun | no kind | drawer app");
    assert!(own.stdout.contains("\nmemories: none\n"), "{own:?}");
    let shared = format!("thing Shared Printer | no kind | drawer {}", house.home);
    for folder in ["app", "house", "outside"] {
        let args: &[&str] = if folder == "outside" {
            &["shared printer", "--drawer", "yard"]
        } else {
            &["shared printer"]
        };
        let out = house.shows("bo", folder, args)?;
        assert_eq!(head(&out), shared, "{folder}");
    }
    Ok(())
}

// a thing that was merged into another is as if it did not exist, with its name and with its aliases; the one that stays is found.
#[test]
fn a_merged_thing_does_not_count() -> TestResult {
    let house = Seeing::new()?;
    let old = house.thing("app", "Old Press", "old press", "machine", "bo")?;
    let new = house.thing("app", "New Press", "new press", "machine", "bo")?;
    house.alias(&old, "Ancient Press", "ancient press", None)?;
    house.merge(&old, &new)?;
    let out = house.refuses("bo", "app", &["old press"], 1)?;
    assert!(out.stderr.contains("old press"), "{out:?}");
    house.refuses("bo", "app", &["ancient press"], 1)?;
    let stays = house.shows("bo", "app", &["new press"])?;
    assert_eq!(head(&stays), "thing New Press | machine | drawer app");
    Ok(())
}

// a thing that is not there is refused with status 1 and the name as it was written.
#[test]
fn a_thing_that_is_not_there_is_refused_with_its_name() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let out = house.refuses("bo", "app", &["Missing Gear"], 1)?;
    assert!(out.stderr.contains("no thing 'Missing Gear'"), "{out:?}");
    let odd = house.refuses("bo", "app", &["--", "--odd name"], 1)?;
    assert!(odd.stderr.contains("'--odd name'"), "{odd:?}");
    Ok(())
}

// a name with an at sign is a name: it is not split into a drawer, and the drawer is chosen with `--drawer`.
#[test]
fn a_name_with_an_at_sign_is_a_name() -> TestResult {
    let house = Seeing::new()?;
    let mailbox = format!("ops{}acme.test", '@');
    house.thing("app", &mailbox, &mailbox, "program", "bo")?;
    let out = house.shows("bo", "app", &[&mailbox])?;
    assert_eq!(
        head(&out),
        format!("thing {mailbox} | program | drawer app")
    );
    let shouted = format!("{}:program", mailbox.to_uppercase());
    let kind = house.shows("bo", "app", &[&shouted])?;
    assert_eq!(
        head(&kind),
        format!("thing {mailbox} | program | drawer app")
    );
    let cut = format!("ops{}acme", '@');
    house.refuses("bo", "app", &[&cut], 1)?;
    Ok(())
}

// a badly written order is status 2 and says why: no name, two names, an option that does not exist (also the one of the cables),
// `--drawer` without its value, and a name that does not read.
#[test]
fn a_badly_written_order_is_refused_with_status_2() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.refuses("bo", "app", &[], 2)?;
    house.refuses("bo", "app", &["Pottery Kiln", "Rivet Gun"], 2)?;
    house.refuses("bo", "app", &["--nonsense", "Pottery Kiln"], 2)?;
    let cables = house.refuses("bo", "app", &["--all-cables", "Pottery Kiln"], 2)?;
    assert!(cables.stderr.contains("all-cables"), "{cables:?}");
    house.refuses("bo", "app", &["Pottery Kiln", "--drawer"], 2)?;
    house.refuses(
        "bo",
        "app",
        &["Pottery Kiln", "--drawer", "app", "--all"],
        2,
    )?;
    house.refuses(
        "bo",
        "app",
        &["Pottery Kiln", "--drawer", "app", "--drawer", "yard"],
        2,
    )?;
    Ok(())
}

// a kind that is empty or not in the list is refused with the kind that was written and the kinds that are good.
#[test]
fn a_kind_that_is_empty_or_not_listed_is_refused_with_the_good_ones() -> TestResult {
    let house = Seeing::new()?;
    let bad = house.refuses("bo", "app", &["Pottery Kiln:machin"], 2)?;
    for word in ["machin", "machine", "program"] {
        assert!(bad.stderr.contains(word), "{bad:?}");
    }
    let empty = house.refuses("bo", "app", &["Pottery Kiln:"], 2)?;
    assert!(empty.stderr.contains("machine"), "{empty:?}");
    Ok(())
}

// a control character in the name is refused in one line, written as an escape.
#[test]
fn a_control_character_in_the_name_is_refused_in_one_line() -> TestResult {
    let house = Seeing::new()?;
    let line = house.refuses("bo", "app", &["Bad\nName"], 2)?;
    assert_eq!(line.stderr.lines().count(), 1, "{line:?}");
    assert!(line.stderr.contains("Bad\\nName"), "{line:?}");
    house.refuses("bo", "app", &["Esc\u{1b}Name"], 2)?;
    house.refuses("bo", "app", &["Tab\tName"], 2)?;
    Ok(())
}

// a name without letters or with more than 200 is refused with status 2; one of exactly 200 is good and, when it is not there, 1.
#[test]
fn a_name_without_letters_or_too_long_is_refused() -> TestResult {
    let house = Seeing::new()?;
    house.refuses("bo", "app", &["\"\""], 2)?;
    house.refuses("bo", "app", &["   "], 2)?;
    house.refuses("bo", "app", &[""], 2)?;
    let long = "a".repeat(201);
    house.refuses("bo", "app", &[&long], 2)?;
    let limit = "a".repeat(200);
    house.refuses("bo", "app", &[&limit], 1)?;
    house.thing("app", &limit, &limit, "machine", "bo")?;
    let found = house.shows("bo", "app", &[&limit])?;
    assert!(head(&found).starts_with("thing aaaa"), "{found:?}");
    Ok(())
}

// the caller is needed, and has to be registered: without `KIOKU_AGENT` the order is badly written, with an agent that does not
// exist it is refused as the rest of the program does.
#[test]
fn the_caller_is_needed_and_has_to_be_registered() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let dir = house.folder("app");
    let none = house
        .sandbox
        .kioku(&["thing", "Pottery Kiln"])
        .dir(&dir)
        .run()?;
    assert_eq!(none.code, 2, "{none:?}");
    assert!(none.stderr.contains("KIOKU_AGENT"), "{none:?}");
    assert!(none.stdout.is_empty(), "{none:?}");
    let ghost = house.refuses("ghost", "app", &["Pottery Kiln"], 1)?;
    assert!(
        ghost
            .stderr
            .contains("agent 'ghost' is not registered; ask the owner to add it"),
        "{ghost:?}"
    );
    Ok(())
}

// the answer does not depend on who runs it twice: the same order gives the same answer and writes nothing.
#[test]
fn reading_writes_nothing_and_repeats() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln schedule")?;
    house.wire("bo", memory, &["--thing", "Pottery Kiln:machine"])?;
    let before = house.fingerprint()?;
    let first = house.shows("bo", "app", &["Pottery Kiln"])?;
    let second = house.shows("bo", "app", &["Pottery Kiln"])?;
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(house.fingerprint()?, before);
    Ok(())
}
