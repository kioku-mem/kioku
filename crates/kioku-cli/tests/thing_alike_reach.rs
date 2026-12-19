//! What the alike things of `kioku thing` hold back: nothing of a drawer that the caller does not see, nothing personal from outside, no
//! alias that the caller may not know, no hint that a name exists where it cannot be seen, and a worker hears what an agent hears.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::Seeing;

/// The house of the tests, with `hia` tied to app and home and `pia` tied to app and the personal drawer, without `home`.
fn house() -> Result<Seeing, Box<dyn std::error::Error>> {
    let house = Seeing::new()?;
    house.agent("hia", &["--drawer", "app", "--drawer", "home"])?;
    house.agent(
        "pia",
        &["--personal", "--drawer", "app", "--drawer", "personal"],
    )?;
    Ok(house)
}

// an agent that is tied to a drawer sees what is in it, and not `home`, another project, the personal drawer or an alias that a
// memory of a drawer that it does not see gave: not even with `--all`.
#[test]
fn a_tied_agent_hears_only_of_its_drawers() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    let yard = house.save("bo", "yard", "Yard notes")?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    house.thing("yard", "Crane Lift", "crane lift", "machine", "bo")?;
    house.thing(&home, "Dock Winch", "dock winch", "machine", "bo")?;
    let crane = house.thing("app", "Harbor Crane", "harbor crane", "machine", "bo")?;
    house.alias(&crane, "Dock Lifter", "dock lifter", Some(yard))?;
    let wheel = house.refuses("tia", "house", &["Pottery Wheelzz", "--drawer", "app"], 1)?;
    assert!(
        wheel
            .stderr
            .lines()
            .any(|l| l == "  Pottery Wheel | machine | drawer app"),
        "{wheel:?}"
    );
    let winch = house.refuses("tia", "house", &["Dock Winchzz", "--drawer", "app"], 1)?;
    assert!(
        !winch.stderr.contains(&home) && !winch.stderr.contains("Dock Winch |"),
        "{winch:?}"
    );
    let all = house.refuses("tia", "house", &["Crane Lift2", "--all"], 1)?;
    assert!(
        !all.stderr.contains("yard") && !all.stderr.contains("Crane Lift |"),
        "{all:?}"
    );
    let alias = house.refuses("tia", "house", &["Dock Lifter2", "--all"], 1)?;
    assert!(
        !alias.stderr.contains("yard") && !alias.stderr.contains("Harbor Crane"),
        "{alias:?}"
    );
    let owner = house.refuses("pat", "house", &["Dock Lifter2", "--drawer", "app"], 1)?;
    assert!(
        owner
            .stderr
            .lines()
            .any(|l| l == "  Harbor Crane | machine | drawer app"),
        "{owner:?}"
    );
    let crane = house.refuses("pat", "house", &["Crane Lift2", "--all"], 1)?;
    assert!(
        crane
            .stderr
            .lines()
            .any(|l| l == "  Crane Lift | machine | drawer yard"),
        "{crane:?}"
    );
    Ok(())
}

// the agent that is tied to a drawer and to `home` hears of `home`; the one that is tied to a drawer and to the personal drawer, without
// `home` in its list, does not, not even asking for the personal drawer.
#[test]
fn home_is_heard_only_with_home_in_the_list() -> TestResult {
    let house = house()?;
    let home = house.home.clone();
    house.thing(&home, "Brass Bell", "brass bell", "machine", "bo")?;
    house.thing("personal", "Dock Winchy", "dock winchy", "paper", "ana")?;
    house.thing("app", "Brass Bellx", "brass bellx", "machine", "bo")?;
    let with = house.refuses("hia", "house", &["Brass Bellzz", "--drawer", "app"], 1)?;
    assert!(
        with.stderr
            .lines()
            .any(|l| l == format!("  Brass Bell | machine | drawer {home}")),
        "{with:?}"
    );
    let without = house.refuses("pia", "house", &["Brass Bellzz", "--drawer", "app"], 1)?;
    assert!(
        without
            .stderr
            .lines()
            .any(|l| l == "  Brass Bellx | machine | drawer app"),
        "{without:?}"
    );
    assert!(
        !without.stderr.contains("Brass Bell |") && !without.stderr.contains(&home),
        "{without:?}"
    );
    let personal = house.refuses("pia", "house", &["Dock Winchyy", "--drawer", "personal"], 1)?;
    assert!(
        personal
            .stderr
            .lines()
            .any(|l| l == "  Dock Winchy | paper | drawer personal"),
        "{personal:?}"
    );
    assert!(
        !personal.stderr.contains(&home) && !personal.stderr.contains("Dock Winch |"),
        "{personal:?}"
    );
    Ok(())
}

// who asks for the personal drawer and cannot look at it is answered as for a drawer that does not exist, with no alike things and no
// line that says none looks like it.
#[test]
fn the_personal_drawer_that_cannot_be_looked_at_is_a_drawer_that_does_not_exist() -> TestResult {
    let house = house()?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    let tied = house.refuses("tia", "house", &["Savings Tinn", "--drawer", "personal"], 1)?;
    assert!(
        !tied.stderr.contains("none looks like it") && !tied.stderr.contains("similar"),
        "{tied:?}"
    );
    assert!(!tied.stderr.contains("Savings Tin |"), "{tied:?}");
    let nowhere = house.refuses("tia", "house", &["Savings Tinn", "--drawer", "nowhere"], 1)?;
    assert_eq!(tied.stderr.replace("personal", "nowhere"), nowhere.stderr);
    Ok(())
}

// the personal drawer is not looked at from outside, with `--all` or with another drawer, whoever asks; with `--drawer personal` it
// is.
#[test]
fn the_personal_drawer_is_looked_at_only_when_it_is_asked_for() -> TestResult {
    let house = house()?;
    house.thing("personal", "Savings Tin", "savings tin", "paper", "ana")?;
    for agent in ["ana", "pat", "bo"] {
        for words in [["Savings Tinn", "--all"], ["Savings Tinn", "--drawer"]] {
            let mut used = words.to_vec();
            if used.last() == Some(&"--drawer") {
                used.push("yard");
            }
            let out = house.refuses(agent, "house", &used, 1)?;
            assert!(!out.stderr.contains("Savings Tin |"), "{agent}: {out:?}");
            assert!(!out.stderr.contains("drawer personal"), "{agent}: {out:?}");
        }
    }
    for agent in ["ana", "pat"] {
        let out = house.refuses(agent, "house", &["Savings Tinn", "--drawer", "personal"], 1)?;
        assert!(
            out.stderr
                .lines()
                .any(|l| l == "  Savings Tin | paper | drawer personal"),
            "{agent}: {out:?}"
        );
    }
    let denied = house.refuses("bo", "house", &["Savings Tinn", "--drawer", "personal"], 1)?;
    assert!(
        denied.stderr.contains("personal") && !denied.stderr.contains("Savings Tin |"),
        "{denied:?}"
    );
    Ok(())
}

// a name that exists only in a drawer that the caller does not see, or only in the personal drawer, is answered as if it did not
// exist anywhere: with the line that none looks like it, and no hint in the answer.
#[test]
fn a_name_that_exists_where_it_cannot_be_seen_is_not_given_away() -> TestResult {
    let house = house()?;
    house.thing("yard", "Zinc Qwerty", "zinc qwerty", "machine", "bo")?;
    house.thing("personal", "Quartz Zephyr", "quartz zephyr", "paper", "ana")?;
    let tied = house.refuses("tia", "house", &["Zinc Qwerty", "--drawer", "app"], 1)?;
    assert!(
        tied.stderr
            .lines()
            .any(|l| l == "none looks like it; look in every drawer with --all"),
        "{tied:?}"
    );
    assert!(
        !tied.stderr.contains("yard") && !tied.stderr.contains("Zinc |"),
        "{tied:?}"
    );
    for agent in ["bo", "ana"] {
        let out = house.refuses(agent, "house", &["Quartz Zephyr", "--drawer", "yard"], 1)?;
        assert!(
            out.stderr
                .lines()
                .any(|l| l == "none looks like it; look in every drawer with --all"),
            "{agent}: {out:?}"
        );
        assert!(
            !out.stderr.contains("personal") && !out.stderr.contains("Quartz |"),
            "{agent}: {out:?}"
        );
    }
    Ok(())
}

// `and <k> more` counts what the caller sees: the agent tied to a drawer hears five alike things and no rest, and who sees the alias of
// the other drawer hears the alias thing first, and one more.
#[test]
fn the_count_of_the_rest_is_of_what_the_caller_sees() -> TestResult {
    let house = house()?;
    let yard = house.save("bo", "yard", "Yard notes")?;
    for letter in ["A", "B", "C", "D", "E"] {
        let name = format!("Fender Pad {letter}");
        house.thing("app", &name, &name.to_lowercase(), "machine", "bo")?;
    }
    let buoy = house.thing("app", "Buoy", "buoy", "machine", "bo")?;
    house.alias(&buoy, "Fender Pad", "fender pad", Some(yard))?;
    let tied = house.refuses("tia", "house", &["Fender Pads", "--drawer", "app"], 1)?;
    assert_eq!(
        tied.stderr.matches("\n  Fender Pad ").count(),
        5,
        "{tied:?}"
    );
    assert!(
        !tied.stderr.contains(" more") && !tied.stderr.contains("Buoy"),
        "{tied:?}"
    );
    let owner = house.refuses("bo", "house", &["Fender Pads", "--drawer", "app"], 1)?;
    assert!(
        owner
            .stderr
            .lines()
            .any(|l| l == "  Buoy | machine | drawer app"),
        "{owner:?}"
    );
    assert!(
        owner.stderr.lines().any(|l| l == "  and 1 more"),
        "{owner:?}"
    );
    assert_eq!(
        owner.stderr.matches("\n  Fender Pad ").count(),
        4,
        "{owner:?}"
    );
    Ok(())
}

// a worker hears, byte by byte, what an agent hears when it looks at a name that is not there.
#[test]
fn a_worker_hears_what_an_agent_hears() -> TestResult {
    let house = house()?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    for words in [
        ["Pottery Wheelzz", "--drawer", "app"],
        ["Zzzz Qqqq", "--drawer", "app"],
        ["Pottery Wheelzz", "--all", ""],
    ] {
        let used: Vec<&str> = words.iter().copied().filter(|w| !w.is_empty()).collect();
        let agent = house.run("bo", "house", &used)?;
        let worker = house.run("wil", "house", &used)?;
        assert_eq!(
            (agent.code, &agent.stdout, &agent.stderr),
            (worker.code, &worker.stdout, &worker.stderr)
        );
        assert_eq!(agent.code, 1, "{agent:?}");
    }
    Ok(())
}

// reading does not write: neither the alike things nor the line that says none leave a trace, and the same order says the same.
#[test]
fn reading_the_alike_things_writes_nothing() -> TestResult {
    let house = house()?;
    house.thing("app", "Pottery Wheel", "pottery wheel", "machine", "bo")?;
    let first = house.refuses("bo", "house", &["Pottery Kiln", "--drawer", "app"], 1)?;
    let second = house.refuses("bo", "house", &["Pottery Kiln", "--drawer", "app"], 1)?;
    assert_eq!(first.stderr, second.stderr);
    house.refuses("bo", "house", &["Zzzz Qqqq", "--all"], 1)?;
    Ok(())
}
