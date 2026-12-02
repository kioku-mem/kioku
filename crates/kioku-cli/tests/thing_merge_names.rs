//! `kioku admin thing merge` and the names: a name that several things answer to is refused with a list whose lines can be typed as they
//! are, and what is badly written is code 2, said before anything is looked for or any drawer is looked at.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::{Out, TestResult};
use joining::{at, listed};
use seeing::{Res, Seeing, words_of};

/// Each line that the refusal lists, typed back as one argument as a terminal reads it.
fn typed(out: &Out) -> Vec<String> {
    listed(out)
        .iter()
        .filter(|line| !line.contains(" (no kind, drawer "))
        .map(|line| {
            let words = words_of(line);
            assert_eq!(words.len(), 1, "the line {line:?} is not one argument");
            words.into_iter().next().unwrap_or_default()
        })
        .collect()
}

/// Checks that each typed line names one thing: merged into itself it says that it is the same thing.
fn each_names_one(house: &Seeing, lines: &[String]) -> TestResult {
    for line in lines {
        house.refused_with(&["merge", line, "--into", line], 1, "are the same thing")?;
    }
    Ok(())
}

// two things with one name and two kinds: the refusal says how many, lists each as `<name>:<kind>@<drawer>` and each line names a single
// thing; the kinds are not asked for when the things of one drawer are the same kind, and the name is said as it was written.
#[test]
fn two_kinds_of_one_name_are_listed_with_their_kind_and_their_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Desk Lamp", "desk lamp", "data", "bo")?;
    house.thing("app", "Desk Lamp", "desk lamp", "site", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;

    let out = house.refused(&["merge", "desk LAMP", "--into", "Rail"], 1)?;
    assert!(
        out.stderr
            .starts_with("kioku: 'desk LAMP' names 2 things; say which one you mean:\n"),
        "{out:?}"
    );
    assert_eq!(
        listed(&out),
        [
            format!("{}:data{}", quoted("Desk Lamp"), at("", "app")),
            format!("{}:site{}", quoted("Desk Lamp"), at("", "app")),
        ]
    );
    each_names_one(&house, &typed(&out))?;
    let out = house.refused(&["merge", "Rail", "--into", "Desk Lamp"], 1)?;
    assert!(out.stderr.contains("'Desk Lamp' names 2 things"), "{out:?}");
    Ok(())
}

/// A name as a terminal wants it when it is not only letters and digits.
fn quoted(name: &str) -> String {
    format!("'{name}'")
}

// the same name in two drawers: each line carries its drawer, by id, and names one thing; a name with only letters and digits is typed
// bare; the drawer of the line is the id also when the drawer was written with an alias.
#[test]
fn one_name_in_two_drawers_is_listed_with_each_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.drawer_alias("app", "workshop")?;
    house.thing("app", "Door Hinge", "door hinge", "machine", "bo")?;
    house.thing("yard", "Door Hinge", "door hinge", "machine", "bo")?;
    house.thing("app", "Hinge", "hinge", "machine", "bo")?;
    house.thing("yard", "Hinge", "hinge", "machine", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;

    let out = house.refused(&["merge", "Door Hinge", "--into", "Rail"], 1)?;
    assert_eq!(
        listed(&out),
        [
            format!("{}:machine{}", quoted("Door Hinge"), at("", "app")),
            format!("{}:machine{}", quoted("Door Hinge"), at("", "yard")),
        ]
    );
    each_names_one(&house, &typed(&out))?;
    let out = house.refused(&["merge", "Hinge", "--into", "Rail"], 1)?;
    assert_eq!(
        listed(&out),
        [at("Hinge:machine", "app"), at("Hinge:machine", "yard")]
    );
    each_names_one(&house, &typed(&out))?;
    let from = at("Hinge", "workshop");
    let out = house.done(&["merge", &from, "--into", "Rail"])?;
    assert!(
        out.stdout
            .starts_with("merged Hinge | machine | drawer app | into Rail"),
        "{out:?}"
    );
    Ok(())
}

// an alias that two things were given is a name of both: the list names each by its own name, and a thing that is found by its name
// does not share the list with the ones that only have the name as an alias.
#[test]
fn an_alias_of_two_things_lists_each_by_its_own_name() -> TestResult {
    let house = Seeing::new()?;
    let one = house.thing("app", "Gate Sister", "gate sister", "machine", "bo")?;
    let two = house.thing("yard", "Gate Twin", "gate twin", "machine", "bo")?;
    let own = house.thing("lab", "Latch", "latch", "machine", "bo")?;
    let rail = house.thing("app", "Rail", "rail", "machine", "bo")?;
    for (alias, plain) in [("Bell", "bell"), ("Latch", "latch")] {
        house.alias(&one, alias, plain, None)?;
        house.alias(&two, alias, plain, None)?;
    }

    let out = house.refused(&["merge", "Bell", "--into", "Rail"], 1)?;
    assert!(out.stderr.contains("'Bell' names 2 things"), "{out:?}");
    assert_eq!(
        listed(&out),
        [
            format!("{}:machine{}", quoted("Gate Sister"), at("", "app")),
            format!("{}:machine{}", quoted("Gate Twin"), at("", "yard")),
        ]
    );
    each_names_one(&house, &typed(&out))?;

    let out = house.done(&["merge", "Rail", "--into", "Latch"])?;
    assert!(
        out.stdout.contains("into Latch | machine | drawer lab"),
        "the name rules over the aliases: {out:?}"
    );
    assert_eq!(house.merged_into(&rail)?, own);
    Ok(())
}

// a thing with no kind that shares its drawer and its plain form with one that has a kind cannot be asked for by its kind: its line is
// the one of the thing page, and never its name alone or with its drawer; the one with a kind is typed as it is read; the name of the
// thing with no kind is its own alias.
#[test]
fn a_thing_with_no_kind_beside_one_with_a_kind_has_no_typed_line() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Bolt", "bolt", "", "bo")?;
    house.thing("app", "Bolt", "bolt", "data", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;

    let out = house.refused(&["merge", "Bolt", "--into", "Rail"], 1)?;
    assert!(out.stderr.contains("'Bolt' names 2 things"), "{out:?}");
    assert_eq!(
        listed(&out),
        [
            "Bolt (no kind, drawer app): cannot be asked for by its name while another thing of that name has a kind in this drawer".to_owned(),
            at("Bolt:data", "app"),
        ]
    );
    assert!(
        !out.stderr
            .lines()
            .any(|line| line == "  Bolt" || line == format!("  {}", at("Bolt", "app"))),
        "{out:?}"
    );
    each_names_one(&house, &typed(&out))?;
    let out = house.refused(&["merge", &at("Bolt", "app"), "--into", "Rail"], 1)?;
    assert!(out.stderr.contains("names 2 things"), "{out:?}");
    Ok(())
}

// a name that is badly written is code 2 and is said before anything is looked for: the second name before the first is looked for, and
// before a drawer is looked at; the cause is the one of the reader of names.
#[test]
fn what_is_badly_written_is_code_2_before_anything_is_looked_for() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;
    let long = "a".repeat(201);
    let check = |from: &str, into: &str, piece: &str| -> Res<Out> {
        house.refused_with(&["merge", from, "--into", into], 2, piece)
    };
    check(
        "No Such",
        "Rail:wrong",
        "'wrong' is not a kind of thing; the kinds are: ",
    )?;
    check(
        &at("No Such", "nowhere"),
        "Rail:wrong",
        "is not a kind of thing",
    )?;
    check("Desk Lamp:wrong", "Rail", "is not a kind of thing")?;
    check("No Such", "", "needs a name")?;
    check("", "Rail", "needs a name")?;
    check("Desk Lamp:", "Rail", "a kind is missing after ':'")?;
    check("Rail", "Desk Lamp:", "a kind is missing after ':'")?;
    check("\"\"", "Rail", "needs something besides quotes and spaces")?;
    check("Rail", "\"\"", "needs something besides quotes and spaces")?;
    check(&long, "Rail", "has at most 200 letters")?;
    check("Front\nGate", "Rail", "Front\\nGate")?;
    check(&at("No Such", "nowhere"), "", "needs a name")?;
    Ok(())
}
