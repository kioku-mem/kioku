//! `kioku thing` for an agent that is tied to some drawers: it sees only those, and what is in another drawer is for it a thing
//! that does not exist, with the answer that a drawer that does not exist gets; its counts are of what it sees.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, head, memory_numbers};

// what is in a drawer that the tied agent does not see is for it a thing that does not exist: the refusal does not say that it exists
// or where.
#[test]
fn a_thing_of_a_drawer_that_is_not_seen_does_not_exist_for_the_tied_agent() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    house.thing("yard", "Hoist", "hoist", "machine", "bo")?;
    house.thing("lab", "Hoist", "hoist", "machine", "bo")?;
    let out = house.refuses("tia", "app", &["Dock Crane"], 1)?;
    assert!(out.stderr.contains("no thing 'Dock Crane'"), "{out:?}");
    for args in [
        vec!["Hoist"],
        vec!["Hoist", "--all"],
        vec!["Dock Crane", "--all"],
    ] {
        let out = house.refuses("tia", "app", &args, 1)?;
        assert!(
            !out.stderr.contains("yard") && !out.stderr.contains("lab"),
            "{args:?}: {out:?}"
        );
    }
    Ok(())
}

// `home` is not seen by an agent that does not have it in its list.
#[test]
fn home_is_not_seen_without_being_in_the_list() -> TestResult {
    let house = Seeing::new()?;
    house.thing(
        &house.home,
        "Shared Printer",
        "shared printer",
        "machine",
        "pat",
    )?;
    let out = house.refuses("tia", "app", &["Shared Printer"], 1)?;
    assert!(!out.stderr.contains(&house.home), "{out:?}");
    let chosen = house.refuses(
        "tia",
        "app",
        &["Shared Printer", "--drawer", &house.home],
        1,
    )?;
    assert!(
        chosen
            .stderr
            .contains(&format!("unknown drawer '{}'", house.home)),
        "{chosen:?}"
    );
    Ok(())
}

// a drawer that exists and is not seen gets the answer of one that does not exist, but for what was typed; so does the alias of a
// drawer, which is never answered with the id.
#[test]
fn a_drawer_that_is_not_seen_is_answered_as_one_that_does_not_exist() -> TestResult {
    let house = Seeing::with_yard_alias()?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let nowhere = house.refuses("tia", "app", &["Dock Crane", "--drawer", "nowhere"], 1)?;
    assert!(
        nowhere.stderr.contains("unknown drawer 'nowhere'"),
        "{nowhere:?}"
    );
    assert!(
        nowhere.stderr.ends_with("the drawers you see: app\n"),
        "{nowhere:?}"
    );
    for typed in ["yard", "yd", "system"] {
        let out = house.refuses("tia", "app", &["Dock Crane", "--drawer", typed], 1)?;
        assert!(
            out.stderr.contains(&format!("unknown drawer '{typed}'")),
            "{out:?}"
        );
        assert_eq!(
            out.stderr.replace(typed, "X"),
            nowhere.stderr.replace("nowhere", "X"),
            "{typed}"
        );
    }
    let alias = house.refuses("tia", "app", &["Dock Crane", "--drawer", "yd"], 1)?;
    assert!(!alias.stderr.contains("yard"), "{alias:?}");
    Ok(())
}

// from the folder of a drawer that is not its own, the agent is told that it is tied and to pass `--drawer`, without a drawer named;
// from outside of every drawer it is told to pass the option; `--drawer` wins over the folder.
#[test]
fn from_the_folder_of_another_drawer_the_tied_agent_is_told_to_pass_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    for folder in ["yard", "house"] {
        let out = house.refuses("tia", folder, &["Kiln Scale"], 1)?;
        assert!(
            out.stderr.contains(
                "agent 'tia' is tied to other drawers and cannot look here; pass --drawer <id>"
            ),
            "{folder}: {out:?}"
        );
        assert!(
            !out.stderr.contains("yard") && !out.stderr.contains(&house.home),
            "{folder}: {out:?}"
        );
    }
    let outside = house.refuses("tia", "outside", &["Kiln Scale"], 1)?;
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    for folder in ["outside", "yard"] {
        let out = house.shows("tia", folder, &["Kiln Scale", "--drawer", "app"])?;
        assert_eq!(head(&out), "thing Kiln Scale | machine | drawer app");
    }
    Ok(())
}

// with `--all` the tied agent looks only in its drawers: a name that is two things for an agent that sees everything is one for it.
#[test]
fn with_all_the_tied_agent_looks_only_in_its_drawers() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    house.thing("yard", "Kiln Scale", "kiln scale", "machine", "bo")?;
    house.refuses("bo", "app", &["Kiln Scale", "--all"], 1)?;
    let out = house.shows("tia", "app", &["Kiln Scale", "--all"])?;
    assert_eq!(head(&out), "thing Kiln Scale | machine | drawer app");
    Ok(())
}

// the memories of a thing that the tied agent does not see neither show nor count, and the limit of five is put after they go: a
// thing with an old memory of its drawer and five new of another shows the old one; one with only a memory of the other drawer says
// `memories: none`.
#[test]
fn the_counts_of_a_tied_agent_are_of_what_it_sees() -> TestResult {
    let house = Seeing::new()?;
    // saved before the things exist, so that saving wires none of them
    let old = house.save("bo", "app", "Tool log old")?;
    let log = house.thing("app", "Tool Log", "tool log", "machine", "bo")?;
    let only = house.thing("app", "Yard Only", "yard only", "machine", "bo")?;
    house.mention(old, &log)?;
    let mut far = Vec::new();
    for at in 1..=5 {
        let memory = house.save("bo", "yard", &format!("Yard tool log {at}"))?;
        house.mention(memory, &log)?;
        far.push(memory);
    }
    let first = far.first().copied().ok_or("no memory")?;
    house.mention(first, &only)?;
    let all = house.shows("bo", "app", &["Tool Log"])?;
    assert!(
        all.stdout.lines().any(|l| l == "memories (6; newest 5):"),
        "{all:?}"
    );
    let tied = house.shows("tia", "app", &["Tool Log"])?;
    assert!(
        tied.stdout.lines().any(|l| l == "memories (1):"),
        "{tied:?}"
    );
    assert_eq!(memory_numbers(&tied), vec![old]);
    assert!(!tied.stdout.contains("yard"), "{tied:?}");
    let seen = house.shows("bo", "app", &["Yard Only"])?;
    assert!(
        seen.stdout.lines().any(|l| l == "memories (1):"),
        "{seen:?}"
    );
    let hidden = house.shows("tia", "app", &["Yard Only"])?;
    assert!(
        hidden.stdout.lines().any(|l| l == "memories: none"),
        "{hidden:?}"
    );
    assert!(!hidden.stdout.contains("memories ("), "{hidden:?}");
    Ok(())
}

// an alias that a memory of a drawer gave is not seen by an agent that does not see that drawer, and the thing is not found by it; the
// agent that sees it finds the thing by it.
#[test]
fn an_alias_given_by_a_memory_that_is_not_seen_neither_shows_nor_finds() -> TestResult {
    let house = Seeing::new()?;
    let scale = house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    let far = house.save("bo", "yard", "Dock gear")?;
    house.alias(&scale, "Yard Nick", "yard nick", Some(far))?;
    let seen = house.shows("bo", "app", &["Yard Nick"])?;
    assert_eq!(head(&seen), "thing Kiln Scale | machine | drawer app");
    assert!(
        seen.stdout.lines().any(|l| l == "aliases: Yard Nick"),
        "{seen:?}"
    );
    let tied = house.shows("tia", "app", &["Kiln Scale"])?;
    assert!(!tied.stdout.contains("Yard Nick"), "{tied:?}");
    assert!(!tied.stdout.contains("aliases"), "{tied:?}");
    let by_alias = house.refuses("tia", "app", &["Yard Nick"], 1)?;
    assert!(by_alias.stderr.contains("no thing"), "{by_alias:?}");
    assert!(!by_alias.stderr.contains("yard"), "{by_alias:?}");
    Ok(())
}

// an agent tied to a drawer and to `home` sees `home` and not the other drawers.
#[test]
fn an_agent_tied_to_a_drawer_and_to_home_sees_home_and_not_the_rest() -> TestResult {
    let house = Seeing::new()?;
    house.agent("hia", &["--drawer", "app", "--drawer", "home"])?;
    house.thing(
        &house.home,
        "Shared Printer",
        "shared printer",
        "machine",
        "pat",
    )?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let expected = format!("thing Shared Printer | machine | drawer {}", house.home);
    for args in [vec!["Shared Printer"], vec!["Shared Printer", "--all"]] {
        let out = house.shows("hia", "app", &args)?;
        assert_eq!(head(&out), expected, "{args:?}");
    }
    let crane = house.refuses("hia", "app", &["Dock Crane"], 1)?;
    assert!(!crane.stderr.contains("yard"), "{crane:?}");
    let chosen = house.refuses("hia", "app", &["Dock Crane", "--drawer", "yard"], 1)?;
    assert!(
        chosen.stderr.contains("unknown drawer 'yard'"),
        "{chosen:?}"
    );
    assert!(
        chosen
            .stderr
            .ends_with(&format!("the drawers you see: {}, app\n", house.home)),
        "{chosen:?}"
    );
    let yard = house.refuses("hia", "yard", &["Shared Printer"], 1)?;
    assert!(yard.stderr.contains("is tied"), "{yard:?}");
    Ok(())
}
