//! What an order of `kioku wire` does does not depend on the place of its options in the line: the things with a kind come first,
//! then the aliases, and then the other things; and a thing that is named twice says what the order did to it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::{Map, at, has_line};

fn first_line(memory: i64, things: usize, aliases: usize) -> String {
    format!("wired #{memory} | things {things} | cables 0 | retired 0 | aliases {aliases}")
}

fn thing_lines(out: &harness::Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("  thing "))
        .map(str::to_owned)
        .collect()
}

fn kiln() -> Result<(Map, i64), Box<dyn std::error::Error>> {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    Ok((map, memory))
}

// a thing with a kind that has the name of an alias of the same order is that alias's thing, whichever comes first in the line,
// and it makes nothing.
#[test]
fn a_thing_with_a_kind_is_found_by_the_alias_of_the_same_order() -> TestResult {
    let (map, memory) = kiln()?;
    let before = map.wired(
        "bo",
        memory,
        &["--alias", "Bake = Pottery Kiln", "--thing", "Bake:machine"],
    )?;
    assert_eq!(
        before.stdout.lines().next(),
        Some(first_line(memory, 1, 1).as_str())
    );
    assert!(
        has_line(
            &before,
            "  thing Pottery Kiln",
            &["| used", "machine", "alias Bake"]
        ),
        "{before:?}"
    );
    let after = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Roast:machine",
            "--alias",
            "Roast = Pottery Kiln",
        ],
    )?;
    assert!(
        has_line(
            &after,
            "  thing Pottery Kiln",
            &["| used", "machine", "alias Roast"]
        ),
        "{after:?}"
    );
    assert_eq!(
        map.text("SELECT count(*) FROM thing WHERE plain IN ('bake', 'roast')")?,
        "0"
    );
    Ok(())
}

// a thing without a kind is adopted by the alias of the same order, and nothing else is made.
#[test]
fn a_thing_without_a_kind_is_adopted_by_the_alias_of_the_same_order() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("app", "Clay", "", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &["--alias", "Mud = Clay", "--thing", "Mud:data"],
    )?;
    assert!(
        has_line(&out, "  thing Clay", &["| adopted", "data"]),
        "{out:?}"
    );
    assert_eq!(map.thing("app", "mud", "data")?, "");
    assert_ne!(map.thing("app", "clay", "data")?, "");
    Ok(())
}

// a thing said with `@` and the alias that gives it its name, and a name that a thing of another drawer has, are found by the
// alias of the same order too.
#[test]
fn a_drawer_and_another_drawer_see_the_alias_of_the_same_order() -> TestResult {
    let (map, memory) = kiln()?;
    let yard = map.save("bo", "yard", "Yard notes")?;
    let named = at("Pottery Kiln", "app");
    let by_drawer = map.wired(
        "bo",
        yard,
        &[
            "--alias",
            &format!("Roaster = {named}"),
            "--thing",
            &at("Roaster", "app"),
        ],
    )?;
    assert!(
        has_line(
            &by_drawer,
            "  thing Pottery Kiln",
            &["| used", "machine", "app"]
        ),
        "{by_drawer:?}"
    );
    map.hand_thing("yard", "Smelter", "machine", "bo")?;
    let by_name = map.wired(
        "bo",
        memory,
        &["--alias", "Smelter = Pottery Kiln", "--thing", "Smelter"],
    )?;
    assert!(
        has_line(
            &by_name,
            "  thing Pottery Kiln",
            &["| used", "alias Smelter"]
        ),
        "{by_name:?}"
    );
    Ok(())
}

// two aliases that point one at the other are given in any order, however long the chain; two that point at each other have
// nothing to name and the order is refused with nothing written.
#[test]
fn chained_aliases_are_given_in_any_order() -> TestResult {
    let (map, memory) = kiln()?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--alias",
            "Chain Two = Chain One",
            "--alias",
            "Chain One = Pottery Kiln",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(first_line(memory, 0, 2).as_str())
    );
    let long = map.wired(
        "bo",
        memory,
        &[
            "--alias",
            "Link Three = Link Two",
            "--alias",
            "Link Two = Link One",
            "--alias",
            "Link One = Pottery Kiln",
        ],
    )?;
    assert_eq!(
        long.stdout.lines().next(),
        Some(first_line(memory, 0, 3).as_str())
    );
    let lines: Vec<&str> = long
        .stdout
        .lines()
        .filter(|l| l.starts_with("  alias "))
        .collect();
    assert!(lines[0].starts_with("  alias Link Three |"), "{long:?}");
    assert!(lines[2].starts_with("  alias Link One |"), "{long:?}");
    assert_eq!(
        map.text(
            "SELECT count(*) FROM thing_alias a JOIN thing t ON t.id = a.thing \
             WHERE a.plain IN ('chain one', 'chain two', 'link one', 'link two', 'link three') AND t.plain = 'pottery kiln'"
        )?,
        "5"
    );
    let cycle = map.refused(
        "bo",
        memory,
        &[
            "--alias",
            "Loop One = Loop Two",
            "--alias",
            "Loop Two = Loop One",
        ],
        1,
    )?;
    assert!(cycle.stderr.contains("Loop One"), "{cycle:?}");
    Ok(())
}

// an alias waits only for the name of another alias of the order: one that names nothing is refused as always, also next to others.
#[test]
fn an_alias_that_names_nothing_is_refused_as_always() -> TestResult {
    let (map, memory) = kiln()?;
    let out = map.refused(
        "bo",
        memory,
        &[
            "--alias",
            "Lost Name = Nothing There",
            "--alias",
            "Oven = Pottery Kiln",
        ],
        1,
    )?;
    assert!(
        out.stderr.contains("there is no thing 'Nothing There'"),
        "{out:?}"
    );
    Ok(())
}

// a thing written without a kind and then with it is the same with an alias that has nothing to do with them and without it.
#[test]
fn the_same_thing_without_and_with_a_kind_is_the_same_whatever_the_aliases() -> TestResult {
    let (map, memory) = kiln()?;
    let alone = map.wired(
        "bo",
        memory,
        &["--thing", "Drill", "--thing", "Drill:machine"],
    )?;
    assert!(
        has_line(&alone, "  thing Drill", &["| new", "machine"]),
        "{alone:?}"
    );
    let with = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Auger",
            "--thing",
            "Auger:machine",
            "--alias",
            "Side Name = Pottery Kiln",
        ],
    )?;
    assert_eq!(
        with.stdout.lines().next(),
        Some(first_line(memory, 1, 1).as_str())
    );
    assert!(
        has_line(&with, "  thing Auger", &["| new", "machine"]),
        "{with:?}"
    );
    Ok(())
}

// a thing without a kind that does not exist asks for the kind also when the order has aliases, and writes nothing.
#[test]
fn a_thing_without_a_kind_that_does_not_exist_asks_for_it_next_to_an_alias() -> TestResult {
    let (map, memory) = kiln()?;
    let out = map.refused(
        "bo",
        memory,
        &[
            "--thing",
            "Nowhere Thing",
            "--alias",
            "Other Name = Pottery Kiln",
        ],
        1,
    )?;
    assert!(out.stderr.contains("needs a kind"), "{out:?}");
    Ok(())
}

// the lines come in the order of the first appearance of each thing, also when a thing was found in the last step.
#[test]
fn the_lines_keep_the_order_in_which_the_things_were_written() -> TestResult {
    let (map, memory) = kiln()?;
    map.wired("bo", memory, &["--alias", "Oven = Pottery Kiln"])?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Oven",
            "--thing",
            "Zeta Unit:machine",
            "--thing",
            "Anvil:machine",
        ],
    )?;
    let lines = thing_lines(&out);
    assert_eq!(lines.len(), 3, "{out:?}");
    assert!(lines[0].starts_with("  thing Pottery Kiln |"), "{out:?}");
    assert!(lines[1].starts_with("  thing Zeta Unit |"), "{out:?}");
    assert!(lines[2].starts_with("  thing Anvil |"), "{out:?}");
    Ok(())
}

// a thing named twice is one thing, one mention and one line, and the line says what the order did: it adopted, with the kind
// that the thing has when the order ends.
#[test]
fn a_thing_named_with_and_without_a_kind_says_it_was_adopted() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("app", "Hammer", "", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &["--thing", "Hammer", "--thing", "Hammer:machine"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(first_line(memory, 1, 0).as_str())
    );
    assert!(
        has_line(&out, "  thing Hammer", &["| adopted", "machine"]),
        "{out:?}"
    );
    assert!(!out.stdout.contains("no kind"), "{out:?}");
    let hammer = map.thing("app", "hammer", "machine")?;
    assert_eq!(map.mention(memory, &hammer)?, "bo|0|-");
    Ok(())
}

// the kind of the line is the one that the thing has at the end also when the first time it was named it had none.
#[test]
fn the_kind_of_the_line_is_the_one_the_thing_has_at_the_end() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("app", "Hammer", "", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Hammer",
            "--thing",
            "Hammer:machine",
            "--alias",
            "Hammer = Hammer",
        ],
    )?;
    assert!(
        has_line(&out, "  thing Hammer", &["| adopted", "machine"]),
        "{out:?}"
    );
    assert!(!out.stdout.contains("no kind"), "{out:?}");
    Ok(())
}

// the thing that the order made says `new`, with no alias, even when its first appearance was an alias of the order.
#[test]
fn a_thing_that_the_order_made_says_new_and_not_the_alias() -> TestResult {
    let (map, memory) = kiln()?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Spinner",
            "--thing",
            "Lathe:machine",
            "--alias",
            "Spinner = Lathe",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(first_line(memory, 1, 1).as_str())
    );
    let line = thing_lines(&out).remove(0);
    assert!(line.starts_with("  thing Lathe | new | machine"), "{out:?}");
    assert!(!line.contains("alias"), "{out:?}");
    Ok(())
}

// the thing that the order adopted says `adopted`, whether it was found by its name or by an alias of the order.
#[test]
fn a_thing_that_the_order_adopted_says_adopted_and_not_the_alias() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("app", "Saw", "", "bo")?;
    let by_alias = map.wired(
        "bo",
        memory,
        &[
            "--thing",
            "Blade",
            "--thing",
            "Saw:machine",
            "--alias",
            "Blade = Saw",
        ],
    )?;
    assert!(
        has_line(&by_alias, "  thing Saw", &["| adopted", "machine"]),
        "{by_alias:?}"
    );
    map.hand_thing("app", "Wrench", "", "bo")?;
    map.wired("bo", memory, &["--alias", "Spanner = Wrench"])?;
    let line = map.wired(
        "bo",
        memory,
        &["--thing", "Spanner", "--thing", "Wrench:machine"],
    )?;
    let wrench = thing_lines(&line).remove(0);
    assert!(
        wrench.starts_with("  thing Wrench | adopted | machine"),
        "{line:?}"
    );
    assert!(!wrench.contains("alias"), "{line:?}");
    Ok(())
}

// the thing that the order only used says the alias by which its first appearance found it.
#[test]
fn a_thing_that_the_order_only_used_says_the_alias_of_its_first_appearance() -> TestResult {
    let (map, memory) = kiln()?;
    map.wired("bo", memory, &["--alias", "Oven = Pottery Kiln"])?;
    let out = map.wired(
        "bo",
        memory,
        &["--thing", "Oven", "--thing", "Pottery Kiln:machine"],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(first_line(memory, 1, 0).as_str())
    );
    assert!(
        has_line(
            &out,
            "  thing Pottery Kiln",
            &["| used", "machine", "alias Oven"]
        ),
        "{out:?}"
    );
    Ok(())
}

// two aliases chained with the middle one named with a drawer are given in any order: the one that waits is not looked for before
// the alias it waits for is given.
#[test]
fn chained_aliases_with_a_drawer_are_given_in_any_order() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("yard", "Crane", "machine", "bo")?;
    let behind = at("Chain Three", "yard");
    let crane = at("Crane", "yard");
    let first = map.wired(
        "bo",
        memory,
        &[
            "--alias",
            &format!("Chain Four = {behind}"),
            "--alias",
            &format!("Chain Three = {crane}"),
        ],
    )?;
    assert_eq!(
        first.stdout.lines().next(),
        Some(first_line(memory, 0, 2).as_str())
    );
    assert_eq!(
        map.text(
            "SELECT count(*) FROM thing_alias a JOIN thing t ON t.id = a.thing \
             WHERE a.plain IN ('chain four', 'chain three') AND t.plain = 'crane' AND t.drawer = 'yard'"
        )?,
        "2"
    );
    Ok(())
}

// two aliases chained through a name that is also the name of a thing of another drawer that the caller sees are given in any
// order: the first waits for the second, and finds the thing of its own drawer.
#[test]
fn chained_aliases_through_a_name_of_another_drawer_are_given_in_any_order() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("yard", "Crane", "machine", "bo")?;
    let out = map.wired(
        "bo",
        memory,
        &[
            "--alias",
            "Hoist = Crane",
            "--alias",
            "Crane = Pottery Kiln",
        ],
    )?;
    assert_eq!(
        out.stdout.lines().next(),
        Some(first_line(memory, 0, 2).as_str())
    );
    assert_eq!(
        map.text(
            "SELECT count(*) FROM thing_alias a JOIN thing t ON t.id = a.thing \
             WHERE a.plain IN ('hoist', 'crane') AND t.plain = 'pottery kiln' AND t.drawer = 'app'"
        )?,
        "2"
    );
    Ok(())
}

// waiting does not hide a broken chain or a loop: an alias whose chain ends in nothing, and two that name each other, are refused
// as always, in any order, and nothing is written.
#[test]
fn a_broken_chain_and_a_loop_are_still_refused_in_any_order() -> TestResult {
    let (map, memory) = kiln()?;
    map.hand_thing("yard", "Crane", "machine", "bo")?;
    let behind = at("Hoist", "yard");
    for args in [
        ["--alias", "Hop = Hoist", "--alias", "Hoist = Nowhere"],
        ["--alias", "Hoist = Nowhere", "--alias", "Hop = Hoist"],
    ] {
        let broken = map.refused("bo", memory, &args, 1)?;
        assert!(
            broken.stderr.contains("there is no thing 'Nowhere'"),
            "{broken:?}"
        );
    }
    let looped = map.refused(
        "bo",
        memory,
        &[
            "--alias",
            &format!("Hop = {behind}"),
            "--alias",
            "Hoist = Hop",
        ],
        1,
    )?;
    assert!(looped.stderr.contains("name each other"), "{looped:?}");
    Ok(())
}
