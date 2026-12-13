//! The stop of saving into a task: a current memory of a common area to the drawer of the task that is alike to what is
//! saved stops it like one of the drawer, and says where it comes from.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, World, area, child, go, lesson, open_in, owner, snapshot, world};
use harness::Out;
use std::path::Path;

const TITLE: &str = "Never hand over the keys before the deposit";
const BODY: &str = "The keys of a rented bike stay in the shop until the deposit is paid in full";

/// An area of `shop` common to the drawers under `clients`, with a task and the lesson that the tests copy.
fn rule(w: &World) -> Res<(String, String, String)> {
    let s = &w.sandbox;
    let a = area(s, Some(&w.shop), "Rules for renting", "Renting")?;
    let task = child(s, &a, "How a bike is rented")?;
    let n = lesson(s, &task, TITLE, BODY)?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    Ok((a, task, n))
}

/// `who` saves the copy of the common lesson into `task`, from `dir`, with `more` options before the text.
fn copy(w: &World, who: &str, dir: &Path, task: &str, more: &[&str]) -> Res<Out> {
    let mut args = vec!["save", "--task", task, "--kind", "lesson"];
    args.extend_from_slice(more);
    args.extend_from_slice(&["--", TITLE, BODY]);
    w.sandbox.kioku(&args).agent(who).dir(dir).run()
}

// a lesson that copies a common one stops with status 4, nothing is written, the line says the area and its drawer, and
// --new with the ticket of the stop saves it.
#[test]
fn a_copy_of_a_common_memory_stops_the_save_and_names_where_it_comes_from() -> Res<()> {
    let w = world()?;
    let (a, task, n) = rule(&w)?;
    let mine = open_in(&w.sandbox, &w.motos, "Rent a bike to a client")?;
    let before = snapshot(&w.sandbox)?;
    let out = copy(&w, "ana", &w.motos, &mine, &[])?;
    assert_eq!(out.code, 4, "{out:?}");
    let all = out.all();
    let start = format!("  does it correct #{n}? | yours | ");
    let line = all
        .lines()
        .find(|l| l.starts_with(&start))
        .unwrap_or_default();
    let end = format!("| {TITLE} | in {task} | common area {a} | drawer shop");
    assert!(line.ends_with(&end), "{all}");
    assert!(all.contains("repeat the command with --new"), "{all}");
    assert_eq!(snapshot(&w.sandbox)?, before, "the stop wrote");
    let ticket = all
        .lines()
        .last()
        .and_then(|l| l.rsplit(' ').next())
        .unwrap_or_default();
    let new = copy(&w, "ana", &w.motos, &mine, &["--new", ticket])?;
    assert_eq!(new.code, 0, "{new:?}");
    Ok(())
}

// what is not alike does not stop; a drawer that the area is not common to does not stop; a memory that is loose goes
// through the same door and stops.
#[test]
fn only_what_is_alike_in_a_drawer_that_gets_the_area_stops() -> Res<()> {
    let w = world()?;
    rule(&w)?;
    let mine = open_in(&w.sandbox, &w.motos, "Rent a bike to a client")?;
    let other = go(
        &w.sandbox,
        Some("ana"),
        Some(&w.motos),
        0,
        &[
            "save",
            "--task",
            &mine,
            "--kind",
            "lesson",
            "--",
            "Wash the helmets",
            "Helmets are washed with soap on Friday afternoon",
        ],
    )?;
    assert!(other.stdout.starts_with("saved #"), "{other:?}");
    let yard = w.sandbox.root().join("house/clients-old/yard");
    let far = open_in(&w.sandbox, &yard, "Rent a bike far away")?;
    let saved = copy(&w, "ana", &yard, &far, &[])?;
    assert_eq!(saved.code, 0, "{saved:?}");
    let loose = w
        .sandbox
        .kioku(&["save", "--kind", "lesson", "--", TITLE, BODY])
        .agent("ana")
        .dir(&w.bikes)
        .run()?;
    assert_eq!(loose.code, 4, "{loose:?}");
    Ok(())
}

// taking the mark away takes the stop away: the same save that stopped goes in.
#[test]
fn taking_the_mark_away_takes_the_stop_away() -> Res<()> {
    let w = world()?;
    let (a, _, _) = rule(&w)?;
    let mine = open_in(&w.sandbox, &w.motos, "Rent a bike to a client")?;
    assert_eq!(copy(&w, "ana", &w.motos, &mine, &[])?.code, 4);
    owner(
        &w.sandbox,
        &["admin", "common", &a, "--folder", "clients", "--remove"],
    )?;
    let out = copy(&w, "ana", &w.motos, &mine, &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

// who is tied to the drawer of the task and not to the drawer of the area does not see the common memory, so it does not
// stop her either.
#[test]
fn who_is_tied_away_from_the_area_is_not_stopped_by_it() -> Res<()> {
    let w = world()?;
    rule(&w)?;
    let tim_task = open_in(&w.sandbox, &w.motos, "Rent a bike to tim")?;
    let out = copy(&w, "tim", &w.motos, &tim_task, &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(())
}

// the common memories count in the three that are shown and in the ones that are left, with the ones of the drawer.
#[test]
fn the_common_memories_count_in_the_three_and_the_rest() -> Res<()> {
    let w = world()?;
    let (_, task, _) = rule(&w)?;
    for extra in ["alpha", "bravo", "charlie"] {
        let body = format!("{BODY} {extra}");
        let kept = w
            .sandbox
            .kioku(&[
                "save", "--task", &task, "--kind", "lesson", "--", TITLE, &body,
            ])
            .agent("ana")
            .dir(&w.shop)
            .past_the_door()?;
        assert_eq!(kept.code, 0, "{kept:?}");
    }
    let mine = open_in(&w.sandbox, &w.motos, "Rent a bike to a client")?;
    let out = copy(&w, "ana", &w.motos, &mine, &[])?;
    assert_eq!(out.code, 4, "{out:?}");
    let all = out.all();
    assert_eq!(
        all.lines()
            .filter(|l| l.contains("does it correct #"))
            .count(),
        3,
        "{all}"
    );
    assert!(all.contains("... and 1 more look alike"), "{all}");
    assert!(
        all.lines()
            .filter(|l| l.contains("does it correct #"))
            .all(|l| l.contains("common area ")),
        "{all}"
    );
    Ok(())
}

// a common memory that was replaced does not stop a save that is alike to it, and the one that replaced it still does.
#[test]
fn a_replaced_common_memory_does_not_stop_the_save() -> Res<()> {
    let w = world()?;
    let (_, _, n) = rule(&w)?;
    go(
        &w.sandbox,
        Some("ana"),
        None,
        0,
        &[
            "supersede",
            &n,
            "--reason",
            "It changed",
            "--",
            "Pump the tyres each morning",
            "Each tyre in the yard is pumped by hand every morning before the shop opens",
        ],
    )?;
    let mine = open_in(&w.sandbox, &w.motos, "Rent a bike to a client")?;
    let before = snapshot(&w.sandbox)?;
    let current = go(
        &w.sandbox,
        Some("ana"),
        Some(&w.motos),
        4,
        &[
            "save",
            "--task",
            &mine,
            "--kind",
            "lesson",
            "--",
            "Pump the tyres each morning",
            "Each tyre in the yard is pumped by hand every morning before the shop opens",
        ],
    )?;
    assert!(current.all().contains("common area "), "{current:?}");
    assert_eq!(snapshot(&w.sandbox)?, before, "the stop wrote");
    let old = copy(&w, "ana", &w.motos, &mine, &[])?;
    assert_eq!(old.code, 0, "{old:?}");
    Ok(())
}
