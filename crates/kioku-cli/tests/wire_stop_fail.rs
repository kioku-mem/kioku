//! A failure and a similar thing at once (`kioku wire`): status 1 with everything on the error output, the failures first and then the
//! block of the similar things, in any order of the things of the order, and nothing written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;
#[path = "support/stopping.rs"]
mod stopping;

use harness::TestResult;
use seeing::Seeing;
use stopping::{EXITS, blocks_of};

const ALSO: &str = "also, these new things look like others that exist:";

// a failure and a thing that looks like another, in the two orders: the failure comes first, then the line `also, ...`, the blocks and
// the three ways out, and not the line of the stop; nothing is written.
#[test]
fn a_failure_and_a_similar_thing_are_said_together_in_any_order() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Lantern Wick", "lantern wick", "machine", "bo")?;
    for args in [
        ["--thing", "Lantern Wickz:machine", "--thing", "Nameless"],
        ["--thing", "Nameless", "--thing", "Lantern Wickz:machine"],
    ] {
        let out = house.wire_refused("bo", memory, &args, 1)?;
        let mut lines = out.stderr.lines();
        let first = lines.next().unwrap_or_default();
        assert!(first.starts_with("kioku: "), "{out:?}");
        assert!(
            first.contains("Nameless") && first.contains("kind"),
            "{out:?}"
        );
        assert!(!out.stderr.contains("stopped before wiring"), "{out:?}");
        assert_eq!(
            out.stderr[first.len()..],
            format!(
                "\n{ALSO}\n  new Lantern Wickz | machine | drawer app\n    like Lantern Wick | machine | drawer app\n{EXITS}"
            ),
            "{out:?}"
        );
    }
    assert_eq!(house.things_in("app")?, "1");
    Ok(())
}

// the failure is the one that the order would say without a stop, and a failure that comes before the thing that looks alike in the
// line is told the same as one that comes after.
#[test]
fn a_failure_before_the_similar_thing_still_finds_it() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Lantern Wick", "lantern wick", "machine", "bo")?;
    let drawer = format!("Bad Thing:machine{}nowhere", '@');
    let out = house.wire_refused(
        "bo",
        memory,
        &["--thing", &drawer, "--thing", "Lantern Wickz:machine"],
        1,
    )?;
    assert!(out.stderr.contains("nowhere"), "{out:?}");
    assert_eq!(
        blocks_of(&out.stderr),
        [
            "  new Lantern Wickz | machine | drawer app",
            "    like Lantern Wick | machine | drawer app",
        ]
    );
    Ok(())
}

// a failure and nothing alike says only the failure, with no line `also`.
#[test]
fn a_failure_with_nothing_alike_is_only_the_failure() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    let out = house.wire_refused(
        "bo",
        memory,
        &["--thing", "Zebra Plank:machine", "--thing", "Nameless"],
        1,
    )?;
    assert!(!out.stderr.contains("also,"), "{out:?}");
    assert!(!out.stderr.contains("look like"), "{out:?}");
    assert_eq!(out.stderr.lines().count(), 1, "{out:?}");
    Ok(())
}

// a thing that clashes with one that was merged is refused (status 1) before the similar things are looked at: it is never a stop
// that offers `--new` for something that cannot be made.
#[test]
fn a_thing_that_clashes_with_a_merged_one_is_refused_and_does_not_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Anvils")?;
    let old = house.thing("app", "Old Anvil", "old anvil", "machine", "bo")?;
    let keeps = house.thing("app", "Fresh Rig", "fresh rig", "machine", "bo")?;
    house.thing("app", "Old Anvils", "old anvils", "machine", "bo")?;
    house.merge(&old, &keeps)?;
    let out = house.wire_refused("bo", memory, &["--thing", "Old Anvil:machine"], 1)?;
    assert!(out.stderr.contains("merged"), "{out:?}");
    assert!(!out.stderr.contains("look like"), "{out:?}");
    assert!(!out.stderr.contains("stopped"), "{out:?}");
    assert!(!out.stderr.contains("--new"), "{out:?}");
    Ok(())
}

// a failure of a cable and a similar thing at once: the failure of the cable comes first and the block after it.
#[test]
fn a_failure_of_a_cable_is_said_with_the_similar_thing() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Lantern Wick", "lantern wick", "machine", "bo")?;
    let out = house.wire_refused(
        "bo",
        memory,
        &[
            "--thing",
            "Lantern Wickz:machine",
            "--cable",
            "Lantern Wickz | uses | Lantern Wick | done | a phrase that is not in the memory",
        ],
        1,
    )?;
    assert!(out.stderr.contains(ALSO), "{out:?}");
    assert_eq!(
        blocks_of(&out.stderr),
        [
            "  new Lantern Wickz | machine | drawer app",
            "    like Lantern Wick | machine | drawer app",
        ]
    );
    Ok(())
}

// a name with an at sign never makes a thing: with a drawer that has nothing of that name it is a refusal and never a stop.
#[test]
fn a_name_with_an_at_sign_is_a_refusal_and_never_a_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let name = format!("Pottery Kilns:machine{}yard", '@');
    let out = house.wire_refused("bo", memory, &["--thing", &name], 1)?;
    assert!(!out.stderr.contains("look like"), "{out:?}");
    assert!(!out.stderr.contains("stopped"), "{out:?}");
    Ok(())
}

// an order with two failures says the first one, as it did before the stop existed: the second is not said.
#[test]
fn only_the_first_of_two_failures_is_said() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    let first = format!("Zulu Gear:machine{}nowhereone", '@');
    let second = format!("Alpha Gear:machine{}nowheretwo", '@');
    let out = house.wire_refused("bo", memory, &["--thing", &first, "--thing", &second], 1)?;
    assert!(out.stderr.contains("nowhereone"), "{out:?}");
    assert!(!out.stderr.contains("nowheretwo"), "{out:?}");
    Ok(())
}

// an alias that fails does not stop the others: the answer does not depend on the order in which the aliases are written, with or
// without `--new`, and nothing is written. The first failure is the one that is said, and the thing that is named by the alias that
// is good is not made again as new, so no block of similar things comes with the failure.
#[test]
fn a_failing_alias_does_not_change_the_answer_by_its_place() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Kiln", "kiln", "machine", "bo")?;
    let good = ["--alias", "Kilns = Kiln"];
    let bad = ["--alias", "Bad = Ghost"];
    let thing = ["--thing", "Kilns:machine"];
    let ways = [[good, bad].concat(), [bad, good].concat()];
    let mut said = Vec::new();
    for (way, first) in ways.iter().zip(["good", "bad"]) {
        let mut args: Vec<&str> = way.clone();
        args.extend(thing);
        let out = house.wire_refused("bo", memory, &args, 1)?;
        assert!(out.stderr.contains("Ghost"), "{first}: {out:?}");
        assert!(!out.stderr.contains("also,"), "{first}: {out:?}");
        assert!(!out.stderr.contains("look like"), "{first}: {out:?}");
        let mut with_new = args.clone();
        with_new.push("--new");
        let new = house.wire_refused("bo", memory, &with_new, 2)?;
        said.push((out.stderr, new.stderr));
    }
    let mut both = said.iter();
    assert_eq!(both.next(), both.next());
    assert_eq!(said.len(), 2);
    assert_eq!(house.things_in("app")?, "1");
    assert_eq!(
        house.cell("SELECT count(*) FROM thing_alias WHERE plain IN ('kilns', 'bad')")?,
        "0"
    );
    Ok(())
}
