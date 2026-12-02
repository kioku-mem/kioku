//! Which things and aliases the stop of `kioku wire` counts: the drawer of the memory, `home` for who sees it, never another project
//! or the personal drawer from another drawer, never a merged thing; an alias counts as long as who calls sees it. Nothing that the
//! caller does not see is named or counted.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;
#[path = "support/stopping.rs"]
mod stopping;

use harness::TestResult;
use seeing::Seeing;
use stopping::stop_text;

/// The house of the tests, with `hia` tied to app and home, and `pia` tied to app and the personal drawer (allowed there, without
/// `home` in its list).
fn house() -> Result<Seeing, Box<dyn std::error::Error>> {
    let house = Seeing::new()?;
    house.agent("hia", &["--drawer", "app", "--drawer", "home"])?;
    house.agent(
        "pia",
        &["--personal", "--drawer", "app", "--drawer", "personal"],
    )?;
    Ok(house)
}

// a thing of another project or of the personal drawer is not alike for a memory of a repository: the order makes the thing.
#[test]
fn another_project_and_the_personal_drawer_do_not_count() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "lab", "Lab notes")?;
    house.thing("yard", "Crane Lift", "crane lift", "machine", "bo")?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    for name in ["Crane Liftz:machine", "Savings Tins:paper"] {
        let out = house.wired("pat", memory, &["--thing", name])?;
        assert!(out.stdout.contains("| new |"), "{out:?}");
    }
    Ok(())
}

// the thing of `home` is alike for who sees `home`, and it is said with its drawer; the owner and an agent that is not tied see it.
#[test]
fn home_counts_for_whoever_sees_it() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    let memory = house.save("bo", "app", "App notes")?;
    house.thing(&home, "Dock Winch", "dock winch", "machine", "bo")?;
    for agent in ["pat", "bo", "hia"] {
        let out = house.stopped(agent, memory, &["--thing", "Dock Winches:machine"])?;
        assert!(
            out.stdout
                .contains(&format!("    like Dock Winch | machine | drawer {home}\n")),
            "{agent}: {out:?}"
        );
    }
    Ok(())
}

// an agent tied to a drawer without `home` in its list does not stop for a thing of `home` and is not told anything of `home`; the
// same for one that is tied to a drawer and to the personal drawer.
#[test]
fn a_tied_agent_without_home_does_not_count_it_or_hear_of_it() -> TestResult {
    for (agent, name) in [
        ("tia", "Dock Winchez:machine"),
        ("pia", "Dock Winchex:machine"),
    ] {
        let house = house()?;
        let home = house.home.clone();
        let memory = house.save("bo", "app", "App notes")?;
        house.thing(&home, "Dock Winch", "dock winch", "machine", "bo")?;
        let out = house.wired(agent, memory, &["--thing", name])?;
        assert!(out.stdout.contains("| new |"), "{agent}: {out:?}");
        assert!(!out.all().contains(&home), "{agent}: {out:?}");
        assert!(!out.all().contains("Dock Winch |"), "{agent}: {out:?}");
    }
    Ok(())
}

// the drawer of the memory counts for the agent that is tied to it, and nothing outside is named in the stop.
#[test]
fn the_drawer_of_the_memory_counts_and_nothing_outside_is_named() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    let memory = house.save("bo", "app", "App notes")?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    house.thing("yard", "Crane Lift", "crane lift", "machine", "bo")?;
    house.thing(&home, "Dock Winch", "dock winch", "machine", "bo")?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    let out = house.stopped("tia", memory, &["--thing", "Pottery Wheels:machine"])?;
    assert!(
        out.stdout
            .contains("    like Pottery Wheel | machine | drawer app\n"),
        "{out:?}"
    );
    for word in ["yard", "home", "personal", "Crane", "Savings", "Dock"] {
        assert!(!out.stdout.contains(word), "{word}: {out:?}");
    }
    Ok(())
}

// a personal memory looks at what is personal and, for who sees `home`, at `home`; an agent tied to the personal drawer without
// `home` in its list is told only of what is personal.
#[test]
fn a_personal_memory_sees_the_personal_drawer_and_home_when_it_may() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    let memory = house.save("ana", "personal", "Private notes")?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    house.thing(&home, "Dock Winch", "dock winch", "machine", "bo")?;
    let tin = house.stopped("ana", memory, &["--thing", "Savings Tins:paper"])?;
    assert!(
        tin.stdout
            .contains("    like Savings Tin | paper | drawer personal\n"),
        "{tin:?}"
    );
    let winch = house.stopped("ana", memory, &["--thing", "Dock Winches:paper"])?;
    assert!(
        winch
            .stdout
            .contains(&format!("    like Dock Winch | machine | drawer {home}\n")),
        "{winch:?}"
    );
    let alone = house.stopped("pia", memory, &["--thing", "Savings Tinq:paper"])?;
    assert!(
        alone
            .stdout
            .contains("    like Savings Tin | paper | drawer personal\n"),
        "{alone:?}"
    );
    assert!(!alone.stdout.contains(&home), "{alone:?}");
    let made = house.wired("pia", memory, &["--thing", "Dock Winchy:paper"])?;
    assert!(made.stdout.contains("| new | paper"), "{made:?}");
    assert!(!made.all().contains("Dock Winch |"), "{made:?}");
    Ok(())
}

// what is personal does not come out to a memory of a drawer, even for who may write in the personal drawer.
#[test]
fn what_is_personal_does_not_come_out_to_another_drawer() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "yard", "Yard notes")?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    let out = house.wired("ana", memory, &["--thing", "Savings Tinz:paper"])?;
    assert!(out.stdout.contains("| new | paper"), "{out:?}");
    Ok(())
}

// a thing that was merged into another does not count; the one that lives does.
#[test]
fn a_merged_thing_does_not_count() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "app", "Anvils")?;
    let old = house.thing("app", "Old Anvil", "old anvil", "machine", "bo")?;
    let keeps = house.thing("app", "Fresh Rig", "fresh rig", "machine", "bo")?;
    house.merge(&old, &keeps)?;
    let out = house.wired("bo", memory, &["--thing", "Old Anvils:machine"])?;
    assert!(
        out.stdout.contains("  thing Old Anvils | new | machine\n"),
        "{out:?}"
    );
    Ok(())
}

// an alias counts for how alike a thing is, and what is said is the name of the thing, never the alias.
#[test]
fn an_alias_counts_and_the_name_of_the_thing_is_said() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "app", "Cranes")?;
    let crane = house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    house.alias(&crane, "Dock Lifter", "dock lifter", None)?;
    let out = house.stopped("bo", memory, &["--thing", "Dock Lifters:machine"])?;
    assert_eq!(
        out.stdout,
        stop_text(
            memory,
            &[
                "  new Dock Lifters | machine | drawer app",
                "    like Harbor Crane | machine | drawer app"
            ]
        )
    );
    assert!(!out.stdout.contains("like Dock Lifter"), "{out:?}");
    Ok(())
}

// an alias that a memory of a drawer gave counts for whoever sees that drawer, and not for an agent that is tied elsewhere; the agent
// that does not see it is not told of it.
#[test]
fn an_alias_of_a_drawer_that_is_not_seen_does_not_count() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "app", "App notes")?;
    let yard = house.save("bo", "yard", "Yard notes")?;
    let crane = house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    house.alias(&crane, "Dock Lifter", "dock lifter", Some(yard))?;
    let tied = house.wired("tia", memory, &["--thing", "Dock Lifters:machine"])?;
    assert!(tied.stdout.contains("| new |"), "{tied:?}");
    let other = house.save("bo", "lab", "Lab notes")?;
    let seen = house.thing("lab", "Harbor Lift", "harbor lift", "machine", "bo")?;
    house.alias(&seen, "Dock Lifts", "dock lifts", Some(yard))?;
    let out = house.stopped("bo", other, &["--thing", "Dock Liftz:machine"])?;
    assert!(
        out.stdout
            .contains("    like Harbor Lift | machine | drawer lab\n"),
        "{out:?}"
    );
    Ok(())
}

// an alias that a personal memory gave counts only from a personal memory.
#[test]
fn an_alias_of_a_personal_memory_counts_only_from_a_personal_memory() -> TestResult {
    let house = house()?;
    let personal = house.save("ana", "personal", "Private notes")?;
    let other = house.save("ana", "yard", "Yard notes")?;
    let tin = house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    house.alias(&tin, "Piggy Box", "piggy box", Some(personal))?;
    let from_personal = house.stopped("ana", personal, &["--thing", "Piggy Boxes:paper"])?;
    assert!(
        from_personal
            .stdout
            .contains("    like Savings Tin | paper | drawer personal\n"),
        "{from_personal:?}"
    );
    let from_yard = house.wired("ana", other, &["--thing", "Piggy Boxes:paper"])?;
    assert!(from_yard.stdout.contains("| new | paper"), "{from_yard:?}");
    Ok(())
}

// `and <k> more` counts what the caller sees: six alike things, one of them only by an alias of a memory of a drawer that the tied
// agent does not see, make five for the tied agent and no rest; whoever sees the drawer is told of one more.
#[test]
fn the_count_of_the_rest_is_of_what_the_caller_sees() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "app", "App notes")?;
    let yard = house.save("bo", "yard", "Yard notes")?;
    for letter in ["A", "B", "C", "D", "E"] {
        let name = format!("Winch Drum {letter}");
        house.thing("app", &name, &name.to_lowercase(), "machine", "bo")?;
    }
    let capstan = house.thing("app", "Capstan", "capstan", "machine", "bo")?;
    house.alias(&capstan, "Winch Drum", "winch drum", Some(yard))?;
    let tied = house.stopped("tia", memory, &["--thing", "Winch Drums:machine"])?;
    assert_eq!(tied.stdout.matches("\n    like ").count(), 5, "{tied:?}");
    assert!(!tied.stdout.contains(" more\n"), "{tied:?}");
    assert!(!tied.stdout.contains("Capstan"), "{tied:?}");
    let owner = house.stopped("bo", memory, &["--thing", "Winch Drums:machine"])?;
    assert!(owner.stdout.contains("\n    and 1 more\n"), "{owner:?}");
    Ok(())
}

// a failure and a similar thing together tell the tied agent only what it sees: nothing of `home` and nothing of the alias of a
// drawer that it does not see; whoever sees them is told.
#[test]
fn a_failure_with_a_similar_thing_says_only_what_the_caller_sees() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    let memory = house.save("bo", "app", "App notes")?;
    let yard = house.save("bo", "yard", "Yard notes")?;
    house.thing(&home, "Brass Bell", "brass bell", "machine", "bo")?;
    let hoist = house.thing("app", "Gantry Hoist", "gantry hoist", "machine", "bo")?;
    house.alias(&hoist, "Brine Cart", "brine cart", Some(yard))?;
    let bells = house.wire_refused(
        "tia",
        memory,
        &["--thing", "Brass Bells:machine", "--thing", "Nameless"],
        1,
    )?;
    assert!(bells.stderr.contains("Nameless"), "{bells:?}");
    for word in ["also,", "Brass", "Bell", &home] {
        assert!(!bells.stderr.contains(word), "{word}: {bells:?}");
    }
    let carts = house.wire_refused(
        "tia",
        memory,
        &["--thing", "Brine Carts:machine", "--thing", "Nameless"],
        1,
    )?;
    for word in ["also,", "Gantry", "Hoist", "Brine", "yard"] {
        assert!(!carts.stderr.contains(word), "{word}: {carts:?}");
    }
    house.wire_refused(
        "tia",
        memory,
        &[
            "--thing",
            "Brass Bells:machine",
            "--thing",
            "Nameless",
            "--new",
        ],
        2,
    )?;
    let owner = house.wire_refused(
        "pat",
        memory,
        &["--thing", "Brass Bells:machine", "--thing", "Nameless"],
        1,
    )?;
    assert!(
        owner
            .stderr
            .contains("also, these new things look like others that exist:\n"),
        "{owner:?}"
    );
    assert!(
        owner
            .stderr
            .contains(&format!("    like Brass Bell | machine | drawer {home}\n")),
        "{owner:?}"
    );
    let untied = house.wire_refused(
        "bo",
        memory,
        &["--thing", "Brine Carts:machine", "--thing", "Nameless"],
        1,
    )?;
    assert!(
        untied
            .stderr
            .contains("    like Gantry Hoist | machine | drawer app\n"),
        "{untied:?}"
    );
    house.wire_refused(
        "pat",
        memory,
        &[
            "--thing",
            "Brass Bells:machine",
            "--thing",
            "Nameless",
            "--new",
        ],
        1,
    )?;
    Ok(())
}

// a worker does not declare: wire is refused with the way to leave a note, with or without `--new`, and the stop is not in it.
#[test]
fn a_worker_does_not_declare_and_hears_nothing_of_similar_things() -> TestResult {
    let house = house()?;
    let memory = house.save("bo", "app", "App notes")?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    let plain = house.wire_refused("wil", memory, &["--thing", "Pottery Wheelz:machine"], 1)?;
    assert!(plain.stderr.contains("jot"), "{plain:?}");
    assert!(!plain.stderr.contains("look like"), "{plain:?}");
    let with_new = house.wire_refused(
        "wil",
        memory,
        &["--thing", "Pottery Wheelz:machine", "--new"],
        1,
    )?;
    assert_eq!(plain.stderr, with_new.stderr);
    Ok(())
}

// from a memory of `home` the drawer of the memory and `home` are the same drawer: the thing of `home` that looks like the new one is
// said once, in the whole text of the stop, and the drawer is not looked at twice.
#[test]
fn from_a_memory_of_home_the_alike_thing_is_said_once() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    let memory = house.save("bo", &home, "House notes")?;
    house.thing(&home, "Plotter", "plotter", "machine", "bo")?;
    let new = format!("  new Plotters | machine | drawer {home}");
    let like = format!("    like Plotter | machine | drawer {home}");
    for agent in ["bo", "pat", "hia"] {
        let out = house.stopped(agent, memory, &["--thing", "Plotters:machine"])?;
        assert_eq!(
            out.stdout,
            stop_text(memory, &[new.as_str(), like.as_str()]),
            "{agent}"
        );
        let here = house.stopped(agent, memory, &["--thing", "Plotters:machine", "--here"])?;
        assert_eq!(
            here.stdout,
            stop_text(memory, &[new.as_str(), like.as_str()]),
            "{agent} --here"
        );
    }
    Ok(())
}
