//! The list of marks, taking a mark away, marking the same thing twice, and what closing and reopening an area does to
//! what is common.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, area, child, go, is_common, owner, owner_refused, snapshot, world};

// without arguments the command lists each marked area with its folders, then its drawers, and where it enters today;
// an area with no mark is not in the list.
#[test]
fn the_list_shows_each_marked_area_with_its_marks_and_where_it_enters() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let sup = area(s, None, "What every supplier gets", "Suppliers")?;
    let _unmarked = area(s, None, "What the weekend needs", "Weekend")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    owner(s, &["admin", "common", &a, "--drawer", "shop"])?;
    owner(s, &["admin", "common", &sup, "--drawer", "shop"])?;
    let list = owner(s, &["admin", "common"])?;
    let lines: Vec<&str> = list.stdout.lines().collect();
    let mut wanted = vec![
        (
            a.clone(),
            format!(
                "{a} | Clients | drawer home | folder clients, drawer shop | enters: bikes, motos, shop"
            ),
        ),
        (
            sup.clone(),
            format!("{sup} | Suppliers | drawer home | drawer shop | enters: shop"),
        ),
    ];
    wanted.sort();
    let mut expected = vec!["common areas: 2".to_owned()];
    expected.extend(wanted.into_iter().map(|(_, line)| line));
    assert_eq!(lines, expected);
    Ok(())
}

// taking a mark away leaves the others; the answer says where the area enters afterwards; an area with no mark left
// leaves the list.
#[test]
fn taking_a_mark_away_leaves_the_others() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let sup = area(s, None, "What every supplier gets", "Suppliers")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    owner(s, &["admin", "common", &a, "--drawer", "shop"])?;
    owner(s, &["admin", "common", &sup, "--drawer", "shop"])?;
    owner(s, &["admin", "drawer", "alias", "shop", "store"])?;
    let gone = owner(s, &["admin", "common", &a, "--drawer", "shop", "--remove"])?;
    assert_eq!(
        gone.stdout,
        format!("uncommon {a} | drawer shop | enters: bikes, motos\n")
    );
    is_common(s, "motos", &[&a])?;
    is_common(s, "shop", &[&sup])?;
    let by_alias = owner(
        s,
        &["admin", "common", &sup, "--drawer", "store", "--remove"],
    )?;
    assert_eq!(
        by_alias.stdout,
        format!("uncommon {sup} | drawer shop | enters: none\n")
    );
    is_common(s, "shop", &[])?;
    let list = owner(s, &["admin", "common"])?;
    assert_eq!(
        list.stdout,
        format!(
            "common areas: 1\n{a} | Clients | drawer home | folder clients | enters: bikes, motos\n"
        )
    );
    let folder = owner(
        s,
        &["admin", "common", &a, "--folder", "clients", "--remove"],
    )?;
    assert_eq!(
        folder.stdout,
        format!("uncommon {a} | folder clients | enters: none\n")
    );
    assert!(
        owner(s, &["admin", "common"])?
            .stdout
            .starts_with("common areas: none\n")
    );
    Ok(())
}

// taking away what was never put says that nothing was removed and changes nothing; marking the same thing twice says
// it is already marked, also with an alias or an absolute path.
#[test]
fn what_was_not_put_is_not_removed_and_what_was_put_is_not_put_twice() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let sup = area(s, None, "What every supplier gets", "Suppliers")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    owner(s, &["admin", "common", &sup, "--drawer", "shop"])?;
    owner(s, &["admin", "drawer", "alias", "shop", "store"])?;
    let before = snapshot(s)?;
    for args in [
        vec!["admin", "common", &a, "--drawer", "shop", "--remove"],
        vec!["admin", "common", &a, "--folder", "bikes", "--remove"],
        vec!["admin", "common", &sup, "--folder", "clients", "--remove"],
        vec!["admin", "common", &sup, "--folder", ".", "--remove"],
        vec![
            "admin",
            "common",
            &sup,
            "--folder",
            "/nowhere/else",
            "--remove",
        ],
    ] {
        owner_refused(s, 1, &args, &["nothing removed"])?;
    }
    let absolute = format!("{}/clients", s.house().display());
    for args in [
        vec!["admin", "common", &a, "--folder", "clients"],
        vec!["admin", "common", &a, "--folder", &absolute],
        vec!["admin", "common", &sup, "--drawer", "shop"],
        vec!["admin", "common", &sup, "--drawer", "store"],
    ] {
        owner_refused(s, 1, &args, &["already"])?;
    }
    assert_eq!(snapshot(s)?, before);
    Ok(())
}

// an area that is closed is common to nobody and keeps its mark, which can be taken away; reopening it makes it common
// again; the list keeps the closed area, with nowhere to enter.
#[test]
fn a_closed_area_is_common_to_nobody_and_keeps_its_mark() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let r = child(s, &a, "How a client is handled")?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &["close", &r, "--abandoned", "--reason", "Settled"],
    )?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &["close", &a, "--abandoned", "--reason", "No more clients"],
    )?;
    is_common(s, "motos", &[])?;
    is_common(s, "bikes", &[])?;
    let list = owner(s, &["admin", "common"])?;
    assert!(
        list.stdout.contains(&format!(
            "{a} | Clients | drawer home | folder clients | enters: none\n"
        )),
        "{list:?}"
    );
    go(
        s,
        Some("ana"),
        None,
        0,
        &["reopen", &a, "--reason", "More clients came"],
    )?;
    is_common(s, "motos", &[&a])?;
    is_common(s, "bikes", &[&a])?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &["close", &a, "--abandoned", "--reason", "Gone again"],
    )?;
    let gone = owner(
        s,
        &["admin", "common", &a, "--folder", "clients", "--remove"],
    )?;
    assert_eq!(
        gone.stdout,
        format!("uncommon {a} | folder clients | enters: none\n")
    );
    Ok(())
}
