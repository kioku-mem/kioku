//! What `kioku thing` says under the refusal of a name that is not there: the things that look like it, from a fifth of the trigrams,
//! the nearest first, or that none does. It only reads.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::Seeing;

const SIMILAR: &str = "similar things, the nearest first:";

// a name that is not there shows the things that look like it, though they look little (the thing is far from stopping a creation,
// which asks for 9 of 20): after the first line, which says the name and the drawer, come the line and one line for each thing.
#[test]
fn a_missing_name_shows_what_looks_like_it() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    let out = house.refuses("bo", "house", &["Pottery Kiln", "--drawer", "app"], 1)?;
    let first = out.stderr.lines().next().unwrap_or_default();
    assert!(first.starts_with("kioku: "), "{out:?}");
    assert!(
        first.contains("no thing") && first.contains("Pottery Kiln") && first.contains("app"),
        "{out:?}"
    );
    assert!(out.stderr.lines().any(|l| l == SIMILAR), "{out:?}");
    assert!(
        out.stderr
            .lines()
            .any(|l| l == "  Pottery Wheel | machine | drawer app"),
        "{out:?}"
    );
    assert!(!out.stderr.contains("none looks like it"), "{out:?}");
    Ok(())
}

// when nothing looks like it the line says so and where else to look, and with `--all` it only says so.
#[test]
fn nothing_alike_says_none_and_where_to_look() -> TestResult {
    let house = Seeing::new()?;
    let one = house.refuses("bo", "house", &["Zzzz Qqqq", "--drawer", "app"], 1)?;
    assert!(
        one.stderr
            .lines()
            .any(|l| l == "none looks like it; look in every drawer with --all"),
        "{one:?}"
    );
    assert!(!one.stderr.contains("similar things"), "{one:?}");
    let all = house.refuses("bo", "house", &["Zzzz Qqqq", "--all"], 1)?;
    assert!(
        all.stderr.lines().any(|l| l == "none looks like it"),
        "{all:?}"
    );
    assert!(!all.stderr.contains("similar things"), "{all:?}");
    assert!(!all.stderr.contains("--all"), "{all:?}");
    Ok(())
}

// the nearest first, five at most and `and <k> more`; with the kind of each or `no kind`; ties by plain form and then by number.
#[test]
fn the_nearest_come_first_five_at_most_and_the_rest_is_counted() -> TestResult {
    let house = Seeing::new()?;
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
    let out = house.refuses("bo", "house", &["Anchor Chain", "--drawer", "app"], 1)?;
    let tail: Vec<&str> = out
        .stderr
        .lines()
        .rev()
        .take(7)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    assert_eq!(
        tail,
        [
            SIMILAR,
            "  Anchor Chain A | machine | drawer app",
            "  Anchor Chain B | no kind | drawer app",
            "  Anchor Chain Pin | program | drawer app",
            "  Anchor Chains | machine | drawer app",
            "  Anchor Chainz | machine | drawer app",
            "  and 2 more",
        ],
        "{out:?}"
    );
    Ok(())
}

// at the same likeness two things with one plain form come the older first, and with other plain forms the plain form decides, not
// the name as it was written.
#[test]
fn ties_go_by_plain_form_and_then_by_age() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Hull Plank", "hull plank", "program", "bo")?;
    house.thing("app", "Hull Plank", "hull plank", "machine", "bo")?;
    let kinds = house.refuses("bo", "house", &["Hull Plankz", "--drawer", "app"], 1)?;
    let lines: Vec<&str> = kinds.stderr.lines().rev().take(2).collect();
    assert_eq!(
        lines,
        [
            "  Hull Plank | machine | drawer app",
            "  Hull Plank | program | drawer app"
        ],
        "{kinds:?}"
    );
    house.thing("app", "Zine Coil", "zine coil", "machine", "bo")?;
    house.thing("app", "bine Coil", "bine coil", "machine", "bo")?;
    let names = house.refuses("bo", "house", &["Pine Coil", "--drawer", "app"], 1)?;
    let lines: Vec<&str> = names.stderr.lines().rev().take(2).collect();
    assert_eq!(
        lines,
        [
            "  Zine Coil | machine | drawer app",
            "  bine Coil | machine | drawer app"
        ],
        "{names:?}"
    );
    Ok(())
}

// the floor is a fifth: 1 of 5 shows and 1 of 6 does not.
#[test]
fn a_fifth_shows_and_less_does_not() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "abc", "abc", "machine", "bo")?;
    let fifth = house.refuses("bo", "house", &["a", "--drawer", "app"], 1)?;
    assert!(
        fifth
            .stderr
            .lines()
            .any(|l| l == "  abc | machine | drawer app"),
        "{fifth:?}"
    );
    house.thing("yard", "abcd", "abcd", "machine", "bo")?;
    let less = house.refuses("bo", "house", &["a", "--drawer", "yard"], 1)?;
    assert!(!less.stderr.contains("similar things"), "{less:?}");
    assert!(
        less.stderr
            .lines()
            .any(|l| l == "none looks like it; look in every drawer with --all"),
        "{less:?}"
    );
    Ok(())
}

// the drawer that is looked at and `home` are looked at; another project only with `--all`; the personal drawer never from outside, and
// with `--drawer personal` it is looked at.
#[test]
fn the_drawer_home_and_with_all_the_other_projects_are_looked_at() -> TestResult {
    let house = Seeing::new()?;
    let home = house.home.clone();
    house.thing("yard", "Crane Lift", "crane lift", "machine", "bo")?;
    house.thing(&home, "Dock Winch", "dock winch", "machine", "bo")?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    let here = house.refuses("bo", "house", &["Crane Lifts", "--drawer", "app"], 1)?;
    assert!(
        !here
            .stderr
            .lines()
            .any(|l| l == "  Crane Lift | machine | drawer yard"),
        "{here:?}"
    );
    assert!(
        here.stderr
            .lines()
            .any(|l| l == "none looks like it; look in every drawer with --all"),
        "{here:?}"
    );
    let all = house.refuses("bo", "house", &["Crane Lifts", "--all"], 1)?;
    assert!(
        all.stderr
            .lines()
            .any(|l| l == "  Crane Lift | machine | drawer yard"),
        "{all:?}"
    );
    let winch = house.refuses("bo", "house", &["Dock Winches", "--drawer", "app"], 1)?;
    assert!(
        winch
            .stderr
            .lines()
            .any(|l| l == format!("  Dock Winch | machine | drawer {home}")),
        "{winch:?}"
    );
    for words in [
        ["Savings Tins", "--all", ""],
        ["Savings Tins", "--drawer", "app"],
    ] {
        let used: Vec<&str> = words.iter().copied().filter(|w| !w.is_empty()).collect();
        let out = house.refuses("bo", "house", &used, 1)?;
        assert!(!out.stderr.contains("Savings Tin |"), "{out:?}");
        assert!(!out.stderr.contains("personal"), "{out:?}");
    }
    let personal = house.refuses("ana", "house", &["Savings Tins", "--drawer", "personal"], 1)?;
    assert!(
        personal
            .stderr
            .lines()
            .any(|l| l == "  Savings Tin | paper | drawer personal"),
        "{personal:?}"
    );
    Ok(())
}

// the folder decides the drawer when none is asked for, as for the thing that is there.
#[test]
fn the_folder_is_the_drawer_when_none_is_asked_for() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    let out = house.refuses("bo", "app", &["Pottery Wheelz"], 1)?;
    assert!(
        out.stderr
            .lines()
            .any(|l| l == "  Pottery Wheel | machine | drawer app"),
        "{out:?}"
    );
    Ok(())
}

// an alias counts for the likeness and the name of the thing is what comes out; a thing that was merged into another does not come
// out.
#[test]
fn an_alias_counts_and_a_merged_thing_does_not_come_out() -> TestResult {
    let house = Seeing::new()?;
    let crane = house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    house.alias(&crane, "Dock Lifter", "dock lifter", None)?;
    let out = house.refuses("bo", "house", &["Dock Lifters", "--drawer", "app"], 1)?;
    assert!(
        out.stderr
            .lines()
            .any(|l| l == "  Harbor Crane | machine | drawer app"),
        "{out:?}"
    );
    assert!(!out.stderr.contains("Dock Lifter |"), "{out:?}");
    let old = house.thing("app", "Old Anvil", "old anvil", "machine", "bo")?;
    let keeps = house.thing("yard", "Fresh Rig", "fresh rig", "machine", "bo")?;
    house.merge(&old, &keeps)?;
    let merged = house.refuses("bo", "house", &["Old Anvils", "--drawer", "app"], 1)?;
    assert!(!merged.stderr.contains("Old Anvil |"), "{merged:?}");
    Ok(())
}

// a name that is there does not show alike things; one that is only in another drawer that the caller sees says so and does not say
// that none looks like it.
#[test]
fn a_name_that_is_there_shows_no_alike_things() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    house.thing("app", "Pottery Wheels", "pottery wheels", "machine", "bo")?;
    let there = house.shows("bo", "house", &["Pottery Wheel", "--drawer", "app"])?;
    assert!(!there.stdout.contains("similar things"), "{there:?}");
    let crane = house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    house.alias(&crane, "Dock Lifter", "dock lifter", None)?;
    let alias = house.shows("bo", "house", &["Dock Lifter", "--drawer", "app"])?;
    assert!(!alias.stdout.contains("similar things"), "{alias:?}");
    house.thing("yard", "Rudder Post", "rudder post", "machine", "bo")?;
    let other = house.refuses("bo", "house", &["Rudder Post", "--drawer", "app"], 1)?;
    assert!(
        other.stderr.contains("yard") && other.stderr.contains("--drawer yard"),
        "{other:?}"
    );
    assert!(!other.stderr.contains("none looks like it"), "{other:?}");
    Ok(())
}

// the kind that is written in the name does not filter and is not counted among the trigrams.
#[test]
fn the_kind_in_the_name_does_not_filter_or_count() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let same = house.refuses(
        "bo",
        "house",
        &["Pottery Kil:machine", "--drawer", "app"],
        1,
    )?;
    assert!(
        same.stderr
            .lines()
            .any(|l| l == "  Pottery Wheel | machine | drawer app"),
        "{same:?}"
    );
    assert!(
        same.stderr
            .lines()
            .any(|l| l == "  Pottery Kiln | machine | drawer app"),
        "{same:?}"
    );
    let other = house.refuses(
        "bo",
        "house",
        &["Pottery Kil:program", "--drawer", "app"],
        1,
    )?;
    assert!(
        other
            .stderr
            .lines()
            .any(|l| l == "  Pottery Wheel | machine | drawer app"),
        "{other:?}"
    );
    assert!(
        other
            .stderr
            .lines()
            .any(|l| l == "  Pottery Kiln | machine | drawer app"),
        "{other:?}"
    );
    house.thing("yard", "Kiln", "kiln", "machine", "bo")?;
    let long = house.refuses(
        "bo",
        "house",
        &["Kilnzzz:publication", "--drawer", "yard"],
        1,
    )?;
    assert!(
        long.stderr
            .lines()
            .any(|l| l == "  Kiln | machine | drawer yard"),
        "{long:?}"
    );
    Ok(())
}

// the likeness is of the plain form: a name with capitals or accents is counted as its plain form.
#[test]
fn the_plain_form_of_the_name_is_what_is_counted() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Caf\u{e9} Bar", "cafe bar", "site", "bo")?;
    let out = house.refuses("bo", "house", &["CAF\u{c9} BAR CREW", "--drawer", "app"], 1)?;
    assert!(
        out.stderr
            .lines()
            .any(|l| l == "  Caf\u{e9} Bar | site | drawer app"),
        "{out:?}"
    );
    Ok(())
}

// a thing whose name has no letter or digit shows for a name that looks like one of its aliases.
#[test]
fn a_thing_with_no_letters_shows_by_its_alias() -> TestResult {
    let house = Seeing::new()?;
    let signs = house.thing("app", "+++", "+++", "machine", "bo")?;
    house.alias(&signs, "Router", "router", None)?;
    let out = house.refuses("bo", "house", &["Route", "--drawer", "app"], 1)?;
    assert!(out.stderr.lines().any(|l| l == SIMILAR), "{out:?}");
    assert!(
        out.stderr
            .lines()
            .any(|l| l == "  +++ | machine | drawer app"),
        "{out:?}"
    );
    assert!(!out.stderr.contains("none looks like it"), "{out:?}");
    Ok(())
}
