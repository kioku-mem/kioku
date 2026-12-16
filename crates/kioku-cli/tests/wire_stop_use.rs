//! What does not stop `kioku wire`: a thing that exists (by its name or by an alias), a thing that is only given its kind, an alias, a
//! side of a cable, a thing without a kind, `save --thing`, and what the same order makes. And what `--here` leaves out and what it
//! does not.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;
#[path = "support/stopping.rs"]
mod stopping;

use harness::TestResult;
use seeing::Seeing;

// to use a thing that exists does not stop, though another one looks like it, and neither does to use it by an alias.
#[test]
fn using_what_exists_does_not_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.thing("app", "Pottery Kilns", "pottery kilns", "machine", "bo")?;
    let out = house.wired("bo", memory, &["--thing", "Pottery Kiln:machine"])?;
    assert!(
        out.stdout
            .contains("  thing Pottery Kiln | used | machine\n"),
        "{out:?}"
    );
    assert_eq!(house.things_in("app")?, "2");
    let crane = house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    house.alias(&crane, "Dock Lifter", "dock lifter", None)?;
    house.thing("app", "Harbor Cranes", "harbor cranes", "machine", "bo")?;
    let by_alias = house.wired("bo", memory, &["--thing", "Dock Lifter:machine"])?;
    assert!(
        by_alias
            .stdout
            .contains("  thing Harbor Crane | used | machine | alias Dock Lifter\n"),
        "{by_alias:?}"
    );
    Ok(())
}

// giving a kind to a thing that has none is not making one: it does not stop though another thing looks like it.
#[test]
fn giving_a_kind_to_a_thing_without_one_does_not_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Loose Gear", "loose gear", "", "bo")?;
    house.thing("app", "Loose Gears", "loose gears", "machine", "bo")?;
    let out = house.wired("bo", memory, &["--thing", "Loose Gear:machine"])?;
    assert!(
        out.stdout
            .contains("  thing Loose Gear | adopted | machine\n"),
        "{out:?}"
    );
    assert_eq!(
        house.cell("SELECT kind FROM thing WHERE plain = 'loose gear'")?,
        "machine"
    );
    Ok(())
}

// an alias never makes a thing, so it never stops; and a side of a cable and a retirement never make one either.
#[test]
fn an_alias_and_the_side_of_a_cable_do_not_stop() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Press runs the kiln")?;
    house.thing("app", "Press", "press", "machine", "bo")?;
    house.thing("app", "Presses", "presses", "machine", "bo")?;
    house.thing("app", "Kiln", "kiln", "machine", "bo")?;
    let alias = house.wired("bo", memory, &["--alias", "Presss = Press:machine"])?;
    assert!(
        alias.stdout.contains("  alias Presss | Press\n"),
        "{alias:?}"
    );
    let cable = house.wired(
        "bo",
        memory,
        &[
            "--cable",
            "Press | uses | Kiln | done | Press runs the kiln",
        ],
    )?;
    assert!(cable.stdout.contains("cables 1"), "{cable:?}");
    assert_eq!(house.things_in("app")?, "3");
    Ok(())
}

// a thing with no kind that does not exist is a failure before anything alike is looked at: it never stops.
#[test]
fn a_thing_without_a_kind_never_stops() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Lantern Wick", "lantern wick", "machine", "bo")?;
    let out = house.wire_refused("bo", memory, &["--thing", "Lantern Wickz"], 1)?;
    assert!(out.stderr.contains("needs a kind"), "{out:?}");
    assert!(!out.stderr.contains("look like"), "{out:?}");
    Ok(())
}

// `save --thing` makes the thing though one looks like it: the memory is saved and the thing is born.
#[test]
fn save_with_a_thing_never_stops() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Quill Pen", "quill pen", "machine", "bo")?;
    let out = house
        .sandbox
        .kioku(&[
            "save",
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--thing",
            "Quill Pens:machine",
            "--",
            "Quill talk",
            "The quills are cut every morning before the ink is mixed",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.starts_with("saved #"), "{out:?}");
    assert!(!out.stdout.contains("stopped"), "{out:?}");
    assert_eq!(house.things_in("app")?, "2");
    Ok(())
}

// what an order makes does not count as alike to what the same order makes, and an alias that the same order gives does not count
// as alike either: neither stops.
#[test]
fn what_the_same_order_makes_or_gives_does_not_stop_it() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    let two = house.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Anchor Chain:machine",
            "--thing",
            "Anchor Chains:machine",
        ],
    )?;
    assert!(
        two.stdout
            .starts_with(&format!("wired #{memory} | things 2 ")),
        "{two:?}"
    );
    assert_eq!(house.things_in("app")?, "2");
    house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    let aliased = house.wired(
        "bo",
        memory,
        &[
            "--alias",
            "Dock Lifter = Harbor Crane:machine",
            "--thing",
            "Dock Lifters:machine",
        ],
    )?;
    assert!(
        aliased
            .stdout
            .contains("  thing Dock Lifters | new | machine\n"),
        "{aliased:?}"
    );
    assert_eq!(house.things_in("app")?, "4");
    Ok(())
}

// with `--here` the thing of `home` with the same name does not count and the order makes the thing here; another thing of `home`
// does count; and a thing of the drawer of the memory with the same name and another kind counts.
#[test]
fn here_leaves_out_only_the_thing_of_home_with_the_same_name() -> TestResult {
    let house = Seeing::new()?;
    let home = house.home.clone();
    let memory = house.save("bo", "app", "Notes")?;
    house.thing(&home, "Plotter", "plotter", "machine", "bo")?;
    let made = house.wired("bo", memory, &["--thing", "Plotter:machine", "--here"])?;
    assert!(
        made.stdout.contains("  thing Plotter | new | machine\n"),
        "{made:?}"
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE drawer = 'app' AND plain = 'plotter'")?,
        "1"
    );
    let other = house.save("bo", "yard", "Yard notes")?;
    house.thing(&home, "Plotters", "plotters", "machine", "bo")?;
    let out = house.stopped("bo", other, &["--thing", "Plotter:machine", "--here"])?;
    assert!(
        out.stdout
            .contains(&format!("    like Plotters | machine | drawer {home}\n")),
        "{out:?}"
    );
    assert!(
        !out.stdout
            .contains(&format!("    like Plotter | machine | drawer {home}\n")),
        "{out:?}"
    );
    house.wired(
        "bo",
        other,
        &["--thing", "Plotter:machine", "--here", "--new"],
    )?;
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE drawer = 'yard' AND plain = 'plotter'")?,
        "1"
    );
    Ok(())
}

// without `--here` the thing of `home` with the same name is used, and nothing is made or stopped.
#[test]
fn without_here_the_thing_of_home_is_used() -> TestResult {
    let house = Seeing::new()?;
    let home = house.home.clone();
    let memory = house.save("bo", "app", "Notes")?;
    house.thing(&home, "Plotter", "plotter", "machine", "bo")?;
    let out = house.wired("bo", memory, &["--thing", "Plotter:machine"])?;
    assert!(
        out.stdout.contains(&format!(
            "  thing Plotter | used | machine | drawer {home}\n"
        )),
        "{out:?}"
    );
    assert_eq!(house.things_in("app")?, "0");
    Ok(())
}

// from a memory of `home` `--here` leaves nothing out: the thing of `home` with the same name and another kind is of the drawer of the
// memory, and it counts.
#[test]
fn from_a_memory_of_home_here_leaves_nothing_out() -> TestResult {
    let house = Seeing::new()?;
    let home = house.home.clone();
    let memory = house.save("bo", &home, "House notes")?;
    house.thing(&home, "Plotter", "plotter", "machine", "bo")?;
    let out = house.stopped("bo", memory, &["--thing", "Plotter:program", "--here"])?;
    assert!(
        out.stdout
            .contains(&format!("  new Plotter | program | drawer {home}\n")),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains(&format!("    like Plotter | machine | drawer {home}\n")),
        "{out:?}"
    );
    Ok(())
}

// the same name with another kind in the drawer of the memory looks alike: it stops, with or without `--here`, and `--new` makes
// the second one.
#[test]
fn the_same_name_with_another_kind_stops() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Notes")?;
    house.thing("app", "Twin Lamp", "twin lamp", "machine", "bo")?;
    let out = house.stopped("bo", memory, &["--thing", "Twin Lamp:program"])?;
    assert!(
        out.stdout
            .contains("  new Twin Lamp | program | drawer app\n"),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("    like Twin Lamp | machine | drawer app\n"),
        "{out:?}"
    );
    house.stopped("bo", memory, &["--thing", "Twin Lamp:program", "--here"])?;
    house.wired("bo", memory, &["--thing", "Twin Lamp:program", "--new"])?;
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE plain = 'twin lamp'")?,
        "2"
    );
    Ok(())
}
