//! The block of what is common in a search: the current memories of the common areas that match, after the memories of
//! the drawer, with their own line, with no task and with a cap of three.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, World, area, child, go, lesson, loose, open_in, owner, world};

/// The area `Roofs` of the drawer `shop`, a task under it and a lesson that matches `slate` in the task, one in the area
/// itself and one loose lesson of the drawer `shop` that matches too; the area is common to every drawer under `clients`.
fn roofs(w: &World) -> Res<(String, String)> {
    let s = &w.sandbox;
    let a = area(s, Some(&w.shop), "What every roof needs", "Roofs")?;
    let task = child(s, &a, "Mend the tiles")?;
    lesson(
        s,
        &task,
        "Slate overlaps",
        "Each slate overlaps the one below by a hand",
    )?;
    lesson(
        s,
        &a,
        "Slate slope",
        "Slate wants a steep slope or it drinks the rain",
    )?;
    loose(
        s,
        &w.shop,
        "Slate in the shed",
        "Loose slate stays in the shed of the shop",
    )?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    Ok((a, task))
}

fn search(w: &World, who: &str, dir: &std::path::Path, args: &[&str]) -> Res<String> {
    let mut all = vec!["search"];
    all.extend_from_slice(args);
    Ok(go(&w.sandbox, Some(who), Some(dir), 0, &all)?.stdout)
}

// in a search of one drawer the block comes after the memories of the drawer, says where each memory comes from but not
// what it hangs from, and leaves out the loose lesson of the drawer of the area.
#[test]
fn the_block_has_a_head_and_marked_memories_without_their_task() -> Res<()> {
    let w = world()?;
    let (a, task) = roofs(&w)?;
    loose(
        &w.sandbox,
        &w.motos,
        "Slate of the moto yard",
        "The slate of the moto yard is grey",
    )?;
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    let lines: Vec<&str> = text.lines().collect();
    let head = format!("from the common area Roofs ({a}, drawer shop):");
    let at = lines.iter().position(|l| *l == head).unwrap_or(usize::MAX);
    assert!(at != usize::MAX, "{text}");
    let own = lines
        .iter()
        .position(|l| l.contains("Slate of the moto yard"))
        .unwrap_or(usize::MAX);
    assert!(own < at, "{text}");
    let marked: Vec<&&str> = lines
        .iter()
        .skip(at)
        .filter(|l| l.starts_with('#'))
        .collect();
    assert_eq!(marked.len(), 2, "{text}");
    for line in marked {
        assert!(line.contains("| drawer shop | common | Slate"), "{line}");
        assert!(!line.contains("task "), "{line}");
    }
    assert!(
        !text.contains(&task) && !text.contains("Slate in the shed"),
        "{text}"
    );
    Ok(())
}

// a memory of a common area that was already printed above as a hit is left out of the block, and the ones that were
// not printed still come in it.
#[test]
fn the_block_leaves_out_what_was_printed_above() -> Res<()> {
    let w = world()?;
    roofs(&w)?;
    let text = search(&w, "bo", &w.motos, &["slate"])?;
    assert!(!text.contains("from the common area"), "{text}");
    assert_eq!(text.matches("Slate slope").count(), 1, "{text}");
    let one = search(&w, "bo", &w.motos, &["--limit", "1", "slate"])?;
    let lines: Vec<&str> = one.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("from the common area"))
        .unwrap_or(usize::MAX);
    let numbers_of = |part: &[&str]| -> Vec<String> {
        part.iter()
            .filter(|l| l.starts_with('#'))
            .filter_map(|l| l.split(' ').next())
            .map(str::to_owned)
            .collect()
    };
    let above = numbers_of(lines.get(..at).unwrap_or_default());
    let block = numbers_of(lines.get(at..).unwrap_or_default());
    assert_eq!(above.len(), 1, "{one}");
    assert!(!block.is_empty(), "{one}");
    assert!(block.iter().all(|n| !above.contains(n)), "{one}");
    Ok(())
}

// the block is not there from a drawer the area is not common to, from the drawer of the area, inside a task, for who is
// tied away, and after the mark is taken away; with --all it is the same as with no option; and a drawer that finds nothing
// shows the common block alone.
#[test]
fn the_block_is_only_where_the_area_is_common() -> Res<()> {
    let w = world()?;
    let (a, task) = roofs(&w)?;
    let head = "from the common area";
    for dir in [&w.shop, &w.sandbox.house()] {
        assert!(
            !search(&w, "bo", dir, &["slate"])?.contains(head),
            "{dir:?}"
        );
    }
    let old = w.sandbox.root().join("house/clients-old/yard");
    assert!(!search(&w, "bo", &old, &["slate"])?.contains(head));
    let no_option = search(&w, "bo", &w.motos, &["slate"])?;
    assert_eq!(search(&w, "bo", &w.motos, &["--all", "slate"])?, no_option);
    assert!(!search(&w, "bo", &w.motos, &["--task", &task, "slate"])?.contains(head));
    let tied = go(
        &w.sandbox,
        Some("tim"),
        Some(&w.motos),
        0,
        &["search", "slate"],
    )?;
    assert!(!tied.stdout.contains(head), "{tied:?}");
    let alone = search(&w, "wil", &w.bikes, &["--drawer", "bikes", "slate"])?;
    assert!(alone.contains(head), "{alone}");
    assert!(!alone.contains("nothing found"), "{alone}");
    assert!(search(&w, "bo", &w.motos, &["--drawer", "bikes", "slate"])?.contains(head));
    owner(
        &w.sandbox,
        &["admin", "common", &a, "--folder", "clients", "--remove"],
    )?;
    let gone = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    assert!(gone.contains("nothing found"), "{gone}");
    assert!(!gone.contains(head), "{gone}");
    Ok(())
}

// only memories that count: a replaced one is out and the one that replaced it is in (in a search of one drawer, where
// the block is the only way they come).
#[test]
fn what_was_replaced_is_not_in_the_block() -> Res<()> {
    let w = world()?;
    let (a, _) = roofs(&w)?;
    let old = lesson(
        &w.sandbox,
        &a,
        "Tar paper",
        "Tar paper goes under every slate roof",
    )?;
    go(
        &w.sandbox,
        Some("ana"),
        None,
        0,
        &[
            "supersede",
            &old,
            "--reason",
            "It changed",
            "--",
            "Felt layer",
            "Felt goes under each tile and also under slate",
        ],
    )?;
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "felt"])?;
    assert!(text.contains("| common | Felt layer"), "{text}");
    let gone = search(&w, "bo", &w.motos, &["--drawer", "motos", "tar"])?;
    assert!(
        gone.contains("nothing found") && !gone.contains("Tar paper"),
        "{gone}"
    );
    Ok(())
}

// what is personal never enters the block, even when a mark got there with the rules of the database dropped: not the
// memory of an area of the personal drawer, and not a block in the personal drawer.
#[test]
fn what_is_personal_is_not_in_the_block() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let (a, _) = roofs(&w)?;
    owner(s, &["admin", "agent", "add", "kai", "--personal"])?;
    let out = go(
        s,
        Some("kai"),
        None,
        0,
        &[
            "open",
            "--area",
            "What is mine alone",
            "--name",
            "Mine",
            "--why",
            "x",
            "--drawer",
            "personal",
        ],
    )?;
    let mine = out.stdout.split(' ').nth(1).unwrap_or_default().to_owned();
    go(
        s,
        Some("kai"),
        None,
        0,
        &[
            "save",
            "--task",
            &mine,
            "--kind",
            "lesson",
            "--",
            "Secret slate",
            "My own slate secret stays with me",
        ],
    )?;
    let raw = s.raw()?;
    raw.execute_batch(
        "DROP TRIGGER common_area_not_of_a_personal_area; DROP TRIGGER common_area_not_to_personal",
    )?;
    raw.execute_batch(&format!(
        "INSERT INTO common_area (area, folder, agent) VALUES ('{mine}', 'clients', 'pat'); INSERT INTO common_area (area, drawer, agent) VALUES ('{a}', 'personal', 'pat')"
    ))?;
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    assert!(text.contains("| common | Slate"), "{text}");
    assert!(!text.contains("Secret") && !text.contains(&mine), "{text}");
    let own = go(
        s,
        Some("kai"),
        None,
        0,
        &["search", "--drawer", "personal", "slate"],
    )?;
    assert!(own.stdout.contains("Secret slate"), "{own:?}");
    assert!(!own.stdout.contains("from the common area"), "{own:?}");
    Ok(())
}

// at most three memories in the block, the rest counted, apart from the line of the drawer and from the limit.
#[test]
fn the_block_has_a_cap_of_three_and_the_limit_is_for_the_drawer() -> Res<()> {
    let w = world()?;
    let (a, task) = roofs(&w)?;
    for (title, body) in [
        ("Slate saw", "A wet saw cuts slate best"),
        ("Slate nails", "Copper nails hold slate for a century"),
    ] {
        lesson(&w.sandbox, &task, title, body)?;
    }
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    let head = text
        .lines()
        .position(|l| l.starts_with("from the common area"))
        .unwrap_or(usize::MAX);
    let block: Vec<&str> = text.lines().skip(head).collect();
    assert_eq!(
        block.iter().filter(|l| l.starts_with('#')).count(),
        3,
        "{text}"
    );
    assert!(
        block.contains(&format!("1 more in the common area | kioku show {a}").as_str()),
        "{text}"
    );
    for n in 1..=6 {
        loose(
            &w.sandbox,
            &w.motos,
            &format!("Slate number {n}"),
            &format!("Slate of the moto yard number {n} is grey"),
        )?;
    }
    let capped = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    assert_eq!(
        capped
            .lines()
            .filter(|l| l.starts_with('#') && !l.contains("| common |"))
            .count(),
        5,
        "{capped}"
    );
    let own_more = capped
        .lines()
        .position(|l| l.contains(" more; see them with"))
        .unwrap_or(usize::MAX);
    let block_at = capped
        .lines()
        .position(|l| l.starts_with("from the common area"))
        .unwrap_or(usize::MAX);
    assert!(own_more < block_at, "{capped}");
    let wide = search(
        &w,
        "bo",
        &w.motos,
        &["--drawer", "motos", "--limit", "6", "slate"],
    )?;
    assert_eq!(
        wide.lines().filter(|l| l.contains("| common |")).count(),
        3,
        "{wide}"
    );
    Ok(())
}

// the block goes before the jots and the tasks that match, and a task that matches is still listed after it.
#[test]
fn the_block_goes_before_the_jots_and_the_tasks() -> Res<()> {
    let w = world()?;
    roofs(&w)?;
    open_in(&w.sandbox, &w.motos, "Order slate for the moto yard")?;
    go(
        &w.sandbox,
        Some("wil"),
        Some(&w.motos),
        0,
        &["jot", "A jot about slate on the moto yard"],
    )?;
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    let at = |needle: &str| {
        text.lines()
            .position(|l| l.starts_with(needle))
            .unwrap_or(usize::MAX)
    };
    assert!(at("from the common area") < at("tasks:"), "{text}");
    assert!(at("from the common area") < at("unverified jots"), "{text}");
    assert!(at("unverified jots") < at("tasks:"), "{text}");
    Ok(())
}

// when the memories that match come from more than one area, the line that counts the rest sends to the list of the
// common areas of the drawer that was searched, and not to the first area.
#[test]
fn the_more_line_points_to_the_areas_when_the_memories_come_from_several() -> Res<()> {
    let w = world()?;
    let (a, _) = roofs(&w)?;
    let b = area(&w.sandbox, Some(&w.shop), "Bricks and mortar", "Walls")?;
    lesson(
        &w.sandbox,
        &b,
        "Slate walls",
        "Slate on a wall needs a membrane behind it",
    )?;
    lesson(
        &w.sandbox,
        &b,
        "Slate corners",
        "Slate corners are cut with a diamond blade",
    )?;
    owner(&w.sandbox, &["admin", "common", &b, "--folder", "clients"])?;
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    assert_eq!(
        text.lines().filter(|l| l.contains("| common |")).count(),
        3,
        "{text}"
    );
    assert!(
        text.contains("\n1 more in the common areas | kioku common --drawer motos\n"),
        "{text}"
    );
    assert!(!text.contains("more in the common area |"), "{text}");
    let tied_to_one = search(&w, "bo", &w.bikes, &["--drawer", "bikes", "slate"])?;
    assert!(
        tied_to_one.contains("| kioku common --drawer bikes\n"),
        "{tied_to_one}"
    );
    assert!(text.contains(&a) && text.contains(&b), "{text}");
    Ok(())
}

// the memory that matches best goes first even when it is the oldest, and of two that match the same the newest goes
// first.
#[test]
fn the_block_has_the_best_match_first_and_the_newest_among_equals() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, Some(&w.shop), "Metal on a roof", "Metals")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    lesson(
        s,
        &a,
        "Slate roofing basics",
        "Slate roofs last longer than tile when slate is laid well",
    )?;
    lesson(
        s,
        &a,
        "Copper gutters",
        "Gutters of copper outlast every other metal beside slate",
    )?;
    lesson(
        s,
        &a,
        "Lead flashing",
        "Strips made from lead flex round chimney bases slate",
    )?;
    let text = search(&w, "bo", &w.motos, &["--drawer", "motos", "slate"])?;
    let titles: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split_once("| common | ").map(|(_, title)| title))
        .collect();
    assert_eq!(
        titles,
        ["Slate roofing basics", "Lead flashing", "Copper gutters"],
        "{text}"
    );
    Ok(())
}
