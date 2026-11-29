//! The line of what is common in the opening of a drawer: one line in the areas, in the place of one of the own areas,
//! only with memories that count, and only where the area is common.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, World, area, brief, child, go, lesson, open_in, owner, section, world};

/// The area `Clients` of the house with a task, two lessons that count and one that was replaced.
fn clients(w: &World) -> Res<String> {
    let s = &w.sandbox;
    let clients = area(s, None, "Everything the next client needs", "Clients")?;
    let task = child(s, &clients, "How a client is handled")?;
    lesson(
        s,
        &task,
        "Papers",
        "A client is never judged by the papers he brings",
    )?;
    lesson(
        s,
        &task,
        "Referrals",
        "Nobody gets a referral before the first job",
    )?;
    let old = lesson(s, &task, "Offers", "Make three offers to each client")?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &[
            "supersede",
            &old,
            "--reason",
            "It changed",
            "--",
            "Offers unless asked",
            "Make three offers unless the client asks for just one",
        ],
    )?;
    Ok(clients)
}

fn common_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("  common | "))
        .map(str::to_owned)
        .collect()
}

// a marked area is named once, in the section of the areas, with the memories that count (the replaced one does not), and
// where it is read; the worker reads the same; nothing changes for who is tied away from the drawer of the area.
#[test]
fn the_common_area_is_one_line_in_the_areas_of_the_drawers_it_reaches() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = clients(&w)?;
    assert!(common_lines(&brief(s, "bo", &w.motos)?).is_empty());
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let want = format!(
        "  common | Clients | {a} | drawer home | 3 memories | kioku show {a} | kioku search looks in it"
    );
    for who in ["bo", "wil"] {
        let text = brief(s, who, &w.motos)?;
        assert_eq!(
            common_lines(&text),
            std::slice::from_ref(&want),
            "{who}: {text}"
        );
        assert!(section(&text, "areas").contains(&want), "{text}");
    }
    assert_eq!(common_lines(&brief(s, "bo", &w.bikes)?), [want]);
    for (who, dir) in [("bo", &w.shop), ("bo", &s.house()), ("tim", &w.motos)] {
        let text = brief(s, who, dir)?;
        assert!(common_lines(&text).is_empty(), "{who} {dir:?}: {text}");
    }
    let all = go(s, Some("bo"), Some(&w.motos), 0, &["brief", "--all"])?;
    assert!(common_lines(&all.stdout).is_empty(), "{all:?}");
    owner(
        s,
        &["admin", "common", &a, "--folder", "clients", "--remove"],
    )?;
    assert!(common_lines(&brief(s, "bo", &w.motos)?).is_empty());
    Ok(())
}

// an area with no memory that counts is not named, and one memory is said in the singular.
#[test]
fn an_area_without_memories_is_not_named_and_one_memory_is_singular() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let barren = area(s, None, "Barren ground to start with", "Barren")?;
    owner(s, &["admin", "common", &barren, "--folder", "clients"])?;
    assert!(common_lines(&brief(s, "bo", &w.motos)?).is_empty());
    let tools = area(s, Some(&w.shop), "The tools of the trade", "Tools")?;
    lesson(s, &tools, "Hammer", "The hammer hangs by the window")?;
    owner(s, &["admin", "common", &tools, "--drawer", "motos"])?;
    let text = brief(s, "bo", &w.motos)?;
    let want = format!(
        "  common | Tools | {tools} | drawer shop | 1 memory | kioku show {tools} | kioku search looks in it"
    );
    assert_eq!(common_lines(&text), [want]);
    assert!(!text.contains(&barren), "{text}");
    Ok(())
}

// the line takes the place of one own area: with four own areas two are named and two are counted, the section and the
// opening do not grow, and many common areas are still one line.
#[test]
fn the_common_line_takes_the_place_of_an_own_area() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    for (title, name) in [
        ("Gravel for the paths", "Own 1"),
        ("Hinges and locks", "Own 2"),
        ("Paint of the fences", "Own 3"),
        ("Tiles on the floor", "Own 4"),
    ] {
        area(s, Some(&w.motos), title, name)?;
    }
    open_in(s, &w.motos, "Loose job in the moto drawer")?;
    let before = brief(s, "bo", &w.motos)?;
    let a = clients(&w)?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let after = brief(s, "bo", &w.motos)?;
    assert_eq!(after.lines().count(), before.lines().count(), "{after}");
    let lines = section(&after, "areas");
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("  Own ")).count(),
        2,
        "{after}"
    );
    assert!(
        lines.contains(&"  and 2 more | kioku list --areas".to_owned()),
        "{after}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("  without an area: 1 alive")),
        "{after}"
    );
    assert!(lines.len() <= 6, "{after}");
    let b = area(s, None, "Billing rules for everybody", "Billing")?;
    lesson(
        s,
        &b,
        "Invoice day",
        "Invoices go out on the first of the month",
    )?;
    owner(s, &["admin", "common", &b, "--drawer", "motos"])?;
    let two = brief(s, "bo", &w.motos)?;
    let line = common_lines(&two);
    assert_eq!(line.len(), 1, "{two}");
    let want = format!(
        "  common | Billing {b} (1 memory), Clients {a} (3 memories) | kioku show <area> | kioku search looks in them"
    );
    assert_eq!(line, [want]);
    assert!(section(&two, "areas").len() <= 6, "{two}");
    assert_eq!(two.lines().count(), before.lines().count(), "{two}");
    Ok(())
}

// a drawer with no own area has the section with only the line, and not the line about tasks that hang from no area.
#[test]
fn a_drawer_without_own_areas_has_the_section_with_only_the_common_line() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = clients(&w)?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    open_in(s, &w.bikes, "Loose job in the bike drawer")?;
    let text = brief(s, "bo", &w.bikes)?;
    let lines = section(&text, "areas");
    assert_eq!(lines.len(), 1, "{text}");
    assert!(lines[0].starts_with("  common | Clients | "), "{text}");
    assert!(!text.contains("without an area"), "{text}");
    Ok(())
}

// outside every drawer the opening has no common line and still ends well.
#[test]
fn outside_a_drawer_the_opening_has_no_common_line() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = clients(&w)?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let text = brief(s, "bo", &s.outside())?;
    assert!(common_lines(&text).is_empty(), "{text}");
    Ok(())
}

const ORDERS: &str = " | kioku show <area> | kioku search looks in them";

/// Common areas of the house with long names, each with a lesson of its own words, common to the drawers under `clients`.
fn many_areas(w: &World, count: usize) -> Res<Vec<String>> {
    let s = &w.sandbox;
    let names = [
        "Aardvark",
        "Badger",
        "Cormorant",
        "Dormouse",
        "Egret",
        "Ferret",
    ];
    let words = [
        "rivers", "lanterns", "carpets", "orchards", "bridges", "kettles",
    ];
    let mut ids = Vec::new();
    for at in 0..count {
        let name = format!("{} of the long hall", names.get(at).unwrap_or(&"Gull"));
        let id = area(
            s,
            None,
            &format!("{} matters", words.get(at).unwrap_or(&"x")),
            &name,
        )?;
        let word = words.get(at).unwrap_or(&"x");
        lesson(
            s,
            &id,
            &format!("Rule of {word}"),
            &format!("Zebra{at} {word} wombat{at} quokka{at} ocelot{at} mongoose{at}"),
        )?;
        owner(s, &["admin", "common", &id, "--folder", "clients"])?;
        ids.push(id);
    }
    Ok(ids)
}

// three areas that fit are all named whole; more than three name as many as leave room for the orders and for eight
// letters of each name, count the others with the way to read them, and never cut the orders.
#[test]
fn several_common_areas_name_what_fits_and_count_the_rest() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let ids = many_areas(&w, 6)?;
    let text = brief(s, "bo", &w.motos)?;
    let lines = common_lines(&text);
    assert_eq!(lines.len(), 1, "{text}");
    let line = &lines[0];
    assert!(line.encode_utf16().count() <= 160, "{line}");
    assert!(line.ends_with(ORDERS), "{line}");
    let named: Vec<&String> = ids.iter().filter(|id| line.contains(id.as_str())).collect();
    assert!((1..=3).contains(&named.len()), "{line}");
    assert_eq!(
        named,
        ids.iter().take(named.len()).collect::<Vec<_>>(),
        "by name: {line}"
    );
    let rest = format!(
        ", and {} more: kioku common --drawer motos{ORDERS}",
        6 - named.len()
    );
    assert!(line.ends_with(&rest), "{line}");
    assert!(
        line.contains("Aardvark"),
        "eight letters of the first name stay: {line}"
    );
    let four = brief(s, "bo", &w.bikes)?;
    assert_eq!(
        common_lines(&four).first().map(String::as_str),
        Some(line.replace("--drawer motos", "--drawer bikes").as_str())
    );
    Ok(())
}

// the line for three areas whose names are short is the line for two and one more, with no count.
#[test]
fn three_short_areas_are_named_whole() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let mut ids = Vec::new();
    for (at, (name, word)) in [("Ant", "rivers"), ("Bee", "lanterns"), ("Cat", "carpets")]
        .into_iter()
        .enumerate()
    {
        let id = area(s, None, &format!("{word} matters"), name)?;
        lesson(
            s,
            &id,
            &format!("Rule of {word}"),
            &format!("Zebra{at} {word} wombat{at} quokka{at} ocelot{at} mongoose{at}"),
        )?;
        owner(s, &["admin", "common", &id, "--folder", "clients"])?;
        ids.push(id);
    }
    let text = brief(s, "bo", &w.motos)?;
    let want = format!(
        "  common | Ant {} (1 memory), Bee {} (1 memory), Cat {} (1 memory){ORDERS}",
        ids[0], ids[1], ids[2]
    );
    assert_eq!(common_lines(&text), [want], "{text}");
    Ok(())
}
