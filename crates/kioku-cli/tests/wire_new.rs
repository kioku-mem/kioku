//! `--new` of `kioku wire`: it only follows a stop. An order that would not have stopped is badly used with it (status 2, nothing
//! written), and what is refused before the similar things are looked at (the caller and the memory) is refused the same with it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;
#[path = "support/stopping.rs"]
mod stopping;

use harness::TestResult;
use seeing::Seeing;

// without anything alike, with a thing that exists, with one that is only given its kind, with an alias alone and with `--here` that
// left the thing of `home` out, `--new` is bad use: status 2, it names `--new`, and nothing is written.
#[test]
fn new_after_no_stop_is_bad_use() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    let out = house.wire_refused(
        "bo",
        memory,
        &["--thing", "Zebra Plank:machine", "--new"],
        2,
    )?;
    assert!(out.stderr.contains("--new"), "{out:?}");
    assert!(out.stderr.contains("stopped"), "{out:?}");
    assert_eq!(house.things_in("app")?, "0");
    house.thing("app", "Lantern Wick", "lantern wick", "machine", "bo")?;
    house.wire_refused(
        "bo",
        memory,
        &["--thing", "Lantern Wick:machine", "--new"],
        2,
    )?;
    house.thing("app", "Loose Rope", "loose rope", "", "bo")?;
    house.thing("app", "Loose Ropes", "loose ropes", "machine", "bo")?;
    house.wire_refused("bo", memory, &["--thing", "Loose Rope:machine", "--new"], 2)?;
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE kind IS NULL")?,
        "1"
    );
    house.thing("app", "Forge Hammer", "forge hammer", "machine", "bo")?;
    house.wire_refused(
        "bo",
        memory,
        &["--alias", "Forge Mallet = Forge Hammer:machine", "--new"],
        2,
    )?;
    assert_eq!(house.cell("SELECT count(*) FROM thing_alias")?, "0");
    Ok(())
}

// the same order that was done, repeated with `--new`, is bad use too: it would not stop.
#[test]
fn repeating_a_done_order_with_new_is_bad_use() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.stopped("bo", memory, &["--thing", "Pottery Kilns:machine"])?;
    house.wired("bo", memory, &["--thing", "Pottery Kilns:machine", "--new"])?;
    house.wire_refused(
        "bo",
        memory,
        &["--thing", "Pottery Kilns:machine", "--new"],
        2,
    )?;
    Ok(())
}

// `--here` that leaves out the thing of `home` with the same name leaves nothing alike: the order does not stop and `--new` is bad use.
#[test]
fn new_after_here_left_nothing_alike_is_bad_use() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    let home = house.home.clone();
    house.thing(&home, "Plotter", "plotter", "machine", "bo")?;
    house.wire_refused(
        "bo",
        memory,
        &["--thing", "Plotter:machine", "--here", "--new"],
        2,
    )?;
    assert_eq!(house.things_in("app")?, "0");
    let made = house.wired("bo", memory, &["--thing", "Plotter:machine", "--here"])?;
    assert!(
        made.stdout.contains("  thing Plotter | new | machine\n"),
        "{made:?}"
    );
    Ok(())
}

// a refusal that comes before `--new` is looked at is the same with and without it: an agent that is not registered, a worker, a
// memory that does not exist, a memory that the caller does not see, and the personal drawer without permission. None of them
// speaks of similar things or names a drawer.
#[test]
fn the_refusals_of_the_caller_and_the_memory_are_the_same_with_new() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "yard", "Yard notes")?;
    let personal = house.save("ana", "personal", "Private notes")?;
    house.thing("yard", "Crane Lift", "crane lift", "machine", "bo")?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    let cases: [(&str, i64, &str, &str); 6] = [
        ("bo", 999_999, "Crane Lifts:machine", "no memory #999999"),
        ("tia", memory, "Crane Lifts:machine", "no memory #"),
        ("wil", memory, "Crane Lifts:machine", "jot"),
        ("ghost", memory, "Crane Lifts:machine", "not registered"),
        ("bo", personal, "Savings Tins:paper", "personal"),
        ("tia", memory, "Crane Lift:machine", "no memory #"),
    ];
    for (agent, number, thing, word) in cases {
        let plain = house.wire_refused(agent, number, &["--thing", thing], 1)?;
        let with_new = house.wire_refused(agent, number, &["--thing", thing, "--new"], 1)?;
        let normal = |text: &str| text.replace(&number.to_string(), "N");
        assert_eq!(normal(&plain.stderr), normal(&with_new.stderr), "{agent}");
        assert!(plain.stderr.contains(word), "{agent}: {plain:?}");
        for text in [&plain.stderr, &with_new.stderr] {
            assert!(!text.contains("look like"), "{agent}: {text:?}");
            assert!(!text.contains("Crane"), "{agent}: {text:?}");
            assert!(!text.contains("Savings"), "{agent}: {text:?}");
        }
    }
    Ok(())
}

// `--new` does not let a failure pass: with a failure and something alike it says only the failure (status 1), and with a failure and
// nothing alike it is bad use (status 2), because the order would not have stopped.
#[test]
fn new_does_not_let_a_failure_pass() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Lantern Wick", "lantern wick", "machine", "bo")?;
    let both = house.wire_refused(
        "bo",
        memory,
        &[
            "--thing",
            "Lantern Wickz:machine",
            "--thing",
            "Nameless",
            "--new",
        ],
        1,
    )?;
    assert!(both.stderr.contains("Nameless"), "{both:?}");
    assert!(!both.stderr.contains("look like"), "{both:?}");
    assert_eq!(house.things_in("app")?, "1");
    house.wire_refused("bo", memory, &["--thing", "Nameless", "--new"], 2)?;
    Ok(())
}
