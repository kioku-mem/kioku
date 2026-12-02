//! Where `kioku thing` looks: the drawer of the folder, the one of `--drawer` (by id or alias) or every drawer with `--all`; the
//! things of `home` show from any drawer and the drawer wins over `home`; a thing of another drawer is refused saying where it is; a
//! drawer that does not exist and one that the caller does not see get the same answer, which lists only the drawers that are seen.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, head};

// without options the drawer of the folder is looked at; a thing of another drawer is refused, and the refusal says in which drawer
// it is and how to ask for it.
#[test]
fn a_thing_of_another_drawer_is_refused_saying_where_it_is() -> TestResult {
    let house = Seeing::with_yard_alias()?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let out = house.refuses("bo", "app", &["Dock Crane"], 1)?;
    assert!(out.stderr.contains("no thing 'Dock Crane'"), "{out:?}");
    assert!(out.stderr.contains("drawer yard"), "{out:?}");
    assert!(
        out.stderr
            .contains("kioku thing 'Dock Crane' --drawer yard"),
        "{out:?}"
    );
    let from_house = house.refuses("bo", "house", &["Dock Crane"], 1)?;
    assert!(from_house.stderr.contains("yard"), "{from_house:?}");
    Ok(())
}

// `--drawer` takes the drawer by its id or by its alias, whatever folder the caller is in, and `--all` looks in every drawer.
#[test]
fn drawer_and_all_look_where_they_are_told() -> TestResult {
    let house = Seeing::with_yard_alias()?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let expected = "thing Dock Crane | machine | drawer yard";
    for (folder, args) in [
        ("app", vec!["Dock Crane", "--drawer", "yard"]),
        ("app", vec!["Dock Crane", "--drawer", "yd"]),
        ("yard", vec!["dock crane"]),
        ("app", vec!["Dock Crane", "--all"]),
        ("outside", vec!["Dock Crane", "--all"]),
        ("outside", vec!["Dock Crane", "--drawer", "yard"]),
        ("house", vec!["--drawer", "yard", "Dock Crane"]),
    ] {
        let out = house.shows("bo", folder, &args)?;
        assert_eq!(head(&out), expected, "{folder} {args:?}");
    }
    Ok(())
}

// the thing of the drawer rules over the one of `home`; from a drawer without it the one of `home` shows; so it does with
// `--drawer home` and from the folder of the house.
#[test]
fn the_drawer_rules_over_home() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    house.thing(&house.home, "Kiln Scale", "kiln scale", "machine", "pat")?;
    let at_home = format!("thing Kiln Scale | machine | drawer {}", house.home);
    let at_app = "thing Kiln Scale | machine | drawer app";
    assert_eq!(head(&house.shows("bo", "app", &["Kiln Scale"])?), at_app);
    assert_eq!(head(&house.shows("bo", "yard", &["Kiln Scale"])?), at_home);
    assert_eq!(head(&house.shows("bo", "house", &["Kiln Scale"])?), at_home);
    let chosen = house.shows("bo", "app", &["Kiln Scale", "--drawer", &house.home])?;
    assert_eq!(head(&chosen), at_home);
    Ok(())
}

// a thing of `home` shows from any drawer, also when another drawer is chosen with `--drawer`.
#[test]
fn a_thing_of_home_shows_from_any_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.thing(
        &house.home,
        "Shared Printer",
        "shared printer",
        "machine",
        "pat",
    )?;
    let expected = format!("thing Shared Printer | machine | drawer {}", house.home);
    for (folder, args) in [
        ("yard", vec!["Shared Printer"]),
        ("app", vec!["Shared Printer", "--drawer", "lab"]),
        ("outside", vec!["Shared Printer", "--drawer", "yard"]),
    ] {
        let out = house.shows("bo", folder, &args)?;
        assert_eq!(head(&out), expected, "{folder} {args:?}");
    }
    Ok(())
}

// with `--all` the two things of one name, in the drawer and in `home`, are a question with two answers: the refusal asks for the
// drawer and names both.
#[test]
fn with_all_the_drawer_and_home_are_two_answers() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    house.thing(&house.home, "Kiln Scale", "kiln scale", "machine", "pat")?;
    let out = house.refuses("bo", "app", &["Kiln Scale", "--all"], 1)?;
    assert!(out.stderr.contains("--drawer app"), "{out:?}");
    assert!(
        out.stderr.contains(&format!("--drawer {}", house.home)),
        "{out:?}"
    );
    Ok(())
}

// a thing that is in two other drawers is refused naming both and saying how to ask for each.
#[test]
fn a_thing_in_two_other_drawers_names_both() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Hoist", "hoist", "machine", "bo")?;
    house.thing("lab", "Hoist", "hoist", "machine", "bo")?;
    let out = house.refuses("bo", "app", &["Hoist"], 1)?;
    for word in ["yard", "lab", "--drawer"] {
        assert!(out.stderr.contains(word), "{out:?}");
    }
    let chosen = house.shows("bo", "app", &["hoist", "--drawer", "lab"])?;
    assert_eq!(head(&chosen), "thing Hoist | machine | drawer lab");
    let all = house.refuses("bo", "app", &["hoist", "--all"], 1)?;
    assert!(all.stderr.contains("--drawer yard"), "{all:?}");
    assert!(all.stderr.contains("--drawer lab"), "{all:?}");
    Ok(())
}

// a drawer of others that holds two things with the name (of two kinds) is named once in the refusal, not once for each thing.
#[test]
fn a_drawer_with_two_things_of_the_name_is_named_once() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Hoist", "hoist", "machine", "bo")?;
    house.thing("yard", "Hoist", "hoist", "data", "bo")?;
    let out = house.refuses("bo", "app", &["Hoist"], 1)?;
    assert!(
        out.stderr
            .contains("; it is in drawer yard: ask for it with --drawer"),
        "{out:?}"
    );
    assert_eq!(out.stderr.matches("yard").count(), 2, "{out:?}");
    Ok(())
}

// one drawer of others is told with `drawer`, several with `drawers`.
#[test]
fn one_other_drawer_is_said_in_the_singular_and_two_in_the_plural() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Hoist", "hoist", "machine", "bo")?;
    let one = house.refuses("bo", "app", &["Hoist"], 1)?;
    assert!(one.stderr.contains("; it is in drawer yard:"), "{one:?}");
    house.thing("lab", "Hoist", "hoist", "machine", "bo")?;
    let two = house.refuses("bo", "app", &["Hoist"], 1)?;
    let line = two.stderr.lines().next().unwrap_or_default();
    assert!(line.contains("; it is in drawers "), "{two:?}");
    assert!(
        line.contains("yard") && line.contains("lab") && !line.contains("it is in drawer "),
        "{two:?}"
    );
    Ok(())
}

// the refusal of a thing that is not there says where it looked: the drawer, and `home` when it looked there too.
#[test]
fn the_refusal_says_where_it_looked() -> TestResult {
    let house = Seeing::new()?;
    let app = house.refuses("bo", "app", &["Nothing Here"], 1)?;
    assert!(
        app.stderr.contains(&format!(
            "no thing 'Nothing Here' in drawer app or {}",
            house.home
        )),
        "{app:?}"
    );
    let at_home = house.refuses("bo", "house", &["Nothing Here"], 1)?;
    assert!(
        at_home
            .stderr
            .contains(&format!("in drawer {}", house.home))
            && !at_home.stderr.contains(" or "),
        "{at_home:?}"
    );
    let all = house.refuses("bo", "app", &["Nothing Here", "--all"], 1)?;
    assert!(all.stderr.contains("in every drawer you see"), "{all:?}");
    Ok(())
}

// a drawer that does not exist and the internal one get the same answer, with what was typed and the drawers that can be named,
// which are not the personal one or the internal one.
#[test]
fn a_drawer_that_does_not_exist_and_the_internal_one_get_the_same_answer() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let nowhere = house.refuses("bo", "app", &["Dock Crane", "--drawer", "nowhere"], 1)?;
    assert!(
        nowhere.stderr.contains("unknown drawer 'nowhere'"),
        "{nowhere:?}"
    );
    let listed = nowhere.stderr.rsplit("the drawers you see: ").next();
    assert_eq!(
        listed.map(str::trim),
        Some(format!("{}, app, lab, yard", house.home).as_str())
    );
    let system = house.refuses("bo", "app", &["Dock Crane", "--drawer", "system"], 1)?;
    assert_eq!(
        system.stderr.replace("system", "X"),
        nowhere.stderr.replace("nowhere", "X")
    );
    let escaped = house.refuses("bo", "app", &["Dock Crane", "--drawer", "no\u{1b}where"], 1)?;
    assert!(escaped.stderr.contains("unknown drawer 'no"), "{escaped:?}");
    Ok(())
}

// without a drawer and outside of every drawer the refusal names both ways to say it; `--drawer` with `--all` is badly written.
#[test]
fn outside_every_drawer_the_refusal_names_the_two_options() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let out = house.refuses("bo", "outside", &["Dock Crane"], 1)?;
    assert!(out.stderr.contains("--drawer"), "{out:?}");
    assert!(out.stderr.contains("--all"), "{out:?}");
    house.refuses("bo", "app", &["Dock Crane", "--drawer", "yard", "--all"], 2)?;
    Ok(())
}

// the memories of a thing are counted and shown for the drawers that the caller sees: the memory of another drawer says its
// drawer.
#[test]
fn a_memory_of_another_drawer_says_its_drawer() -> TestResult {
    let house = Seeing::new()?;
    let scale = house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    let own = house.save("bo", "app", "Scale checks")?;
    let far = house.save("bo", "yard", "Dock gear")?;
    house.mention(own, &scale)?;
    house.mention(far, &scale)?;
    let out = house.shows("bo", "app", &["Kiln Scale"])?;
    assert!(out.stdout.lines().any(|l| l == "memories (2):"), "{out:?}");
    let line = seeing::memory_line(&out, far).ok_or("no line")?;
    assert_eq!(seeing::after_day(line), Some(" | drawer yard | Dock gear"));
    Ok(())
}

// the name rules over the alias in the whole set of drawers: with `--all` the thing that is called so in yard wins over the one that
// has the alias in app, and from app alone the alias is found.
#[test]
fn the_name_rules_over_the_alias_in_the_whole_set() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Anvil", "anvil", "machine", "bo")?;
    let rack = house.thing("app", "Hammer Rack", "hammer rack", "machine", "bo")?;
    house.alias(&rack, "Anvil", "anvil", None)?;
    let all = house.shows("bo", "app", &["Anvil", "--all"])?;
    assert_eq!(head(&all), "thing Anvil | machine | drawer yard");
    let here = house.shows("bo", "app", &["Anvil"])?;
    assert_eq!(head(&here), "thing Hammer Rack | machine | drawer app");
    Ok(())
}
