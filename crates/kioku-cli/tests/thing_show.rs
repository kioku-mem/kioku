//! What `kioku thing` shows of a thing: its first line, its aliases by their plain form, and the memories that talk about it, the
//! newest first and five at most, counted after the filter, without the mentions that were retired, with what a person wrote escaped.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, after_day, head, memory_line, memory_numbers};

// the first line carries the mark of a fixed thing and only that thing.
#[test]
fn the_first_line_says_when_a_thing_is_fixed() -> TestResult {
    let house = Seeing::new()?;
    house.fixed_thing("app", "Pottery Kiln", "pottery kiln", "machine")?;
    house.thing("app", "Weld Rig", "weld rig", "machine", "bo")?;
    let fixed = house.shows("bo", "app", &["Pottery Kiln"])?;
    assert_eq!(
        head(&fixed),
        "thing Pottery Kiln | machine | drawer app | fixed"
    );
    let loose = house.shows("bo", "app", &["Weld Rig"])?;
    assert_eq!(head(&loose), "thing Weld Rig | machine | drawer app");
    Ok(())
}

// the aliases come in one line, ordered by their plain form and not by their text, and a thing without aliases has no line.
#[test]
fn the_aliases_come_in_one_line_by_their_plain_form() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Kiln schedule")?;
    let kiln = house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.thing("app", "Weld Rig", "weld rig", "machine", "bo")?;
    house.alias(&kiln, "Clay Furnace", "clay furnace", None)?;
    house.alias(&kiln, "The Big Oven", "the big oven", Some(memory))?;
    house.alias(&kiln, "Beta Zone", "beta zone", None)?;
    house.alias(&kiln, "\u{c1}rea Norte", "area norte", None)?;
    house.alias(&kiln, "Amber Kiln", "amber kiln", None)?;
    let out = house.shows("bo", "app", &["Pottery Kiln"])?;
    assert!(
        out.stdout.lines().any(|line| line
            == "aliases: Amber Kiln, \u{c1}rea Norte, Beta Zone, Clay Furnace, The Big Oven"),
        "{out:?}"
    );
    let none = house.shows("bo", "app", &["Weld Rig"])?;
    assert!(!none.stdout.contains("aliases"), "{none:?}");
    Ok(())
}

// the memories that talk about a thing come under a header with their count, one line each: number, day, drawer and title; the
// newest first; one that no longer holds says so.
#[test]
fn the_memories_come_newest_first_with_their_line() -> TestResult {
    let house = Seeing::new()?;
    let kiln = house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let first = house.save("bo", "app", "Kiln schedule")?;
    let second = house.save("bo", "app", "Glaze tests")?;
    let third = house.save("bo", "app", "Old shelf plan")?;
    let far = house.save("bo", "yard", "Dock gear")?;
    for memory in [first, second, third, far] {
        house.mention(memory, &kiln)?;
    }
    let out = house.sandbox.kioku(&[
        "supersede",
        &third.to_string(),
        "--reason",
        "the plan changed",
        "New shelf plan",
        "Shelves stand along the west wall",
    ]);
    let done = out.agent("bo").run()?;
    assert_eq!(done.code, 0, "{done:?}");
    let out = house.shows("bo", "app", &["Pottery Kiln"])?;
    assert!(out.stdout.lines().any(|l| l == "memories (4):"), "{out:?}");
    assert_eq!(memory_numbers(&out), vec![far, third, second, first]);
    for (number, drawer, title, tail) in [
        (first, "app", "Kiln schedule", ""),
        (second, "app", "Glaze tests", ""),
        (third, "app", "Old shelf plan", " | superseded"),
        (far, "yard", "Dock gear", ""),
    ] {
        let line = memory_line(&out, number).ok_or("no line for the memory")?;
        let rest = after_day(line).ok_or("no day in the line")?;
        assert_eq!(rest, format!(" | drawer {drawer} | {title}{tail}"));
    }
    assert!(!out.stdout.contains("New shelf plan"), "{out:?}");
    Ok(())
}

// more than five memories: the five newest, and the header counts all of them and says how many are shown.
#[test]
fn more_than_five_memories_show_the_newest_five_and_count_them_all() -> TestResult {
    let house = Seeing::new()?;
    let rig = house.thing("app", "Weld Rig", "weld rig", "machine", "bo")?;
    let mut numbers = Vec::new();
    for at in 1..=7 {
        let memory = house.save("bo", "app", &format!("Weld log {at}"))?;
        house.mention(memory, &rig)?;
        numbers.push(memory);
    }
    let out = house.shows("bo", "app", &["weld rig"])?;
    assert!(
        out.stdout.lines().any(|l| l == "memories (7; newest 5):"),
        "{out:?}"
    );
    let newest: Vec<i64> = numbers.iter().rev().take(5).copied().collect();
    assert_eq!(memory_numbers(&out), newest);
    Ok(())
}

// exactly five memories are all shown, with the plain header.
#[test]
fn five_memories_are_shown_with_the_plain_header() -> TestResult {
    let house = Seeing::new()?;
    let rig = house.thing("app", "Weld Rig", "weld rig", "machine", "bo")?;
    for at in 1..=5 {
        let memory = house.save("bo", "app", &format!("Weld log {at}"))?;
        house.mention(memory, &rig)?;
    }
    let out = house.shows("bo", "app", &["weld rig"])?;
    assert!(out.stdout.lines().any(|l| l == "memories (5):"), "{out:?}");
    assert_eq!(memory_numbers(&out).len(), 5);
    Ok(())
}

// a thing that nothing talks about says `memories: none`, and never `memories (0):`.
#[test]
fn a_thing_without_memories_says_none() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Idle Press", "idle press", "machine", "bo")?;
    let out = house.shows("bo", "app", &["Idle Press"])?;
    assert!(out.stdout.lines().any(|l| l == "memories: none"), "{out:?}");
    assert!(!out.stdout.contains("memories ("), "{out:?}");
    Ok(())
}

// a mention that was retired neither shows nor counts, and a thing whose only mention was retired says `memories: none`.
#[test]
fn a_retired_mention_neither_shows_nor_counts() -> TestResult {
    let house = Seeing::new()?;
    let kiln = house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    let live = house.save("bo", "app", "Kiln schedule")?;
    let gone = house.save("bo", "app", "Cooling racks")?;
    house.mention(live, &kiln)?;
    house.cable_mention(gone, &kiln, true)?;
    let out = house.shows("bo", "app", &["Pottery Kiln"])?;
    assert!(out.stdout.lines().any(|l| l == "memories (1):"), "{out:?}");
    assert_eq!(memory_numbers(&out), vec![live]);
    assert!(!out.stdout.contains("Cooling racks"), "{out:?}");
    let link = house.thing("app", "Dead Link", "dead link", "machine", "bo")?;
    // Its title does not hold the name of the thing: a text that holds it names the thing (rule N2).
    let only = house.save("bo", "app", "Loose wire note")?;
    house.cable_mention(only, &link, true)?;
    let none = house.shows("bo", "app", &["Dead Link"])?;
    assert!(
        none.stdout.lines().any(|l| l == "memories: none"),
        "{none:?}"
    );
    assert!(!none.stdout.contains("memories ("), "{none:?}");
    Ok(())
}

// a live mention that entered by a cable counts and shows like any other.
#[test]
fn a_live_mention_by_a_cable_counts_like_any_other() -> TestResult {
    let house = Seeing::new()?;
    let rig = house.thing("app", "Cable Rig", "cable rig", "machine", "bo")?;
    let memory = house.save("bo", "app", "Cable note")?;
    house.cable_mention(memory, &rig, false)?;
    let out = house.shows("bo", "app", &["Cable Rig"])?;
    assert!(out.stdout.lines().any(|l| l == "memories (1):"), "{out:?}");
    let line = memory_line(&out, memory).ok_or("no line for the memory")?;
    assert_eq!(after_day(line), Some(" | drawer app | Cable note"));
    Ok(())
}

// two memories saved in the same instant: the one with the greater number comes first.
#[test]
fn at_the_same_instant_the_greater_number_comes_first() -> TestResult {
    let house = Seeing::new()?;
    house.sql(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES ('app', 'lesson', 'Twin A', 'Body of the first twin', 'bo'), \
         ('app', 'lesson', 'Twin B', 'Body of the second twin', 'bo')",
    )?;
    let a = house.cell("SELECT id FROM memory WHERE title = 'Twin A'")?;
    let b = house.cell("SELECT id FROM memory WHERE title = 'Twin B'")?;
    assert_eq!(
        house.cell(&format!(
            "SELECT count(DISTINCT created_at) FROM memory WHERE id IN ({a}, {b})"
        ))?,
        "1"
    );
    let press = house.thing("app", "Twin Press", "twin press", "machine", "bo")?;
    house.sql(&format!(
        "INSERT INTO mention (memory, thing, agent) VALUES ({a}, {press}, 'bo'), ({b}, {press}, 'bo')"
    ))?;
    let out = house.shows("bo", "app", &["Twin Press"])?;
    assert_eq!(memory_numbers(&out), vec![b.parse()?, a.parse()?]);
    Ok(())
}

// a title with a line break, a tab or an escape comes escaped in one line and does not make another line.
#[test]
fn a_title_with_control_characters_comes_escaped() -> TestResult {
    let house = Seeing::new()?;
    let kiln = house.thing("app", "Ctrl Box", "ctrl box", "machine", "bo")?;
    let line = house.save("bo", "app", "Odd\nTitle")?;
    let tab = house.save("bo", "app", "Tab\there")?;
    let esc = house.save("bo", "app", "Esc\u{1b}here")?;
    for memory in [line, tab, esc] {
        house.mention(memory, &kiln)?;
    }
    let out = house.shows("bo", "app", &["Ctrl Box"])?;
    for (number, written) in [
        (line, "Odd\\nTitle"),
        (tab, "Tab\\there"),
        (esc, "Esc\\u{1b}here"),
    ] {
        let found = memory_line(&out, number).ok_or("no line for the memory")?;
        assert_eq!(
            after_day(found),
            Some(format!(" | drawer app | {written}").as_str())
        );
    }
    assert_eq!(out.stdout.lines().count(), 6, "{out:?}");
    Ok(())
}

// a backslash in a name or in an alias comes doubled, so that a person cannot write an escape of their own.
#[test]
fn a_backslash_comes_doubled() -> TestResult {
    let house = Seeing::new()?;
    let kiln = house.thing("app", "Back\\slash Box", "back\\slash box", "machine", "bo")?;
    house.alias(&kiln, "Odd\\alias", "odd\\alias", None)?;
    let out = house.shows("bo", "app", &["back\\slash box"])?;
    assert_eq!(head(&out), "thing Back\\\\slash Box | machine | drawer app");
    assert!(
        out.stdout.lines().any(|l| l == "aliases: Odd\\\\alias"),
        "{out:?}"
    );
    Ok(())
}
