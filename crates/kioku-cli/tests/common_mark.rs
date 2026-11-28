//! The owner marks an area as common to the drawers under a folder or to one drawer, and the mark says where the area
//! enters: a drawer under the folder enters by itself, even a new one, the drawer of the area never enters, an area
//! that is not marked is common to nobody, and what hangs from the area counts at any level.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, area, child, go, is_common, lesson, owner, seen, world};

// by folder: the drawers under it enter, the folder goes whole, a new drawer enters alone, and the drawer of the area
// does not enter itself. By drawer: one drawer outside the folder, and no other. Several areas for several groups.
#[test]
fn an_area_is_common_to_a_folder_of_drawers_or_to_one_drawer() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let off = owner(s, &["admin", "common"])?;
    assert!(off.stdout.starts_with("common areas: none\n"), "{off:?}");
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let l = area(
        s,
        Some(&w.motos),
        "What holds only for the moto folks",
        "Moto",
    )?;
    let sup = area(s, None, "What every supplier gets", "Suppliers")?;
    for drawer in ["motos", "bikes", "shop", "old", "home"] {
        is_common(s, drawer, &[])?;
    }
    let marked = owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    assert_eq!(
        marked.stdout,
        format!("common {a} | folder clients | enters: bikes, motos\n")
    );
    for (drawer, wanted) in [
        ("motos", &[a.as_str()][..]),
        ("bikes", &[a.as_str()]),
        ("shop", &[]),
        ("old", &[]),
        ("home", &[]),
    ] {
        is_common(s, drawer, wanted)?;
    }
    let kites = s.add_drawer("kites", "clients/kites")?;
    assert!(kites.is_dir());
    is_common(s, "kites", &[&a])?;
    let moto = owner(s, &["admin", "common", &l, "--folder", "clients"])?;
    assert_eq!(
        moto.stdout,
        format!("common {l} | folder clients | enters: bikes, kites\n")
    );
    is_common(s, "motos", &[&a])?;
    is_common(s, "bikes", &[&a, &l])?;
    let shop = owner(s, &["admin", "common", &sup, "--drawer", "shop"])?;
    assert_eq!(
        shop.stdout,
        format!("common {sup} | drawer shop | enters: shop\n")
    );
    is_common(s, "shop", &[&sup])?;
    is_common(s, "old", &[])?;
    let both = owner(s, &["admin", "common", &sup, "--drawer", "motos"])?;
    assert_eq!(
        both.stdout,
        format!("common {sup} | drawer motos | enters: motos, shop\n")
    );
    is_common(s, "motos", &[&a, &sup])?;
    is_common(s, "shop", &[&sup])?;
    is_common(s, "bikes", &[&a, &l])?;
    Ok(())
}

// the folder is given relative to the house or absolute inside it and is kept relative and clean; the drawer is
// told by its id even when an alias was given.
#[test]
fn the_folder_is_kept_clean_and_the_drawer_by_its_id() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    owner(s, &["admin", "drawer", "alias", "shop", "store"])?;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let absolute = format!("{}/clients", s.house().display());
    let marked = owner(s, &["admin", "common", &a, "--folder", &absolute])?;
    assert_eq!(
        marked.stdout,
        format!("common {a} | folder clients | enters: bikes, motos\n")
    );
    let aliased = owner(s, &["admin", "common", &a, "--drawer", "store"])?;
    assert_eq!(
        aliased.stdout,
        format!("common {a} | drawer shop | enters: bikes, motos, shop\n")
    );
    Ok(())
}

// what hangs from the area is common at any level, in the drawer of the area, closed or not; what was replaced, what is
// loose in the drawer of the area and what hangs from another task are not.
#[test]
fn what_hangs_from_the_area_is_common_at_any_level() -> Res<()> {
    let house = world()?;
    let s = &house.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let sup = area(s, None, "What every supplier gets", "Suppliers")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    owner(s, &["admin", "common", &sup, "--drawer", "shop"])?;
    let handled = child(s, &a, "How a client is handled")?;
    let call = child(s, &handled, "A rule for the first call")?;
    let yard = go(
        s,
        Some("ana"),
        None,
        0,
        &["open", "--why", "x", "--", "Sweep the yard"],
    )?;
    let yard = yard.stdout.split(' ').nth(1).unwrap_or_default().to_owned();
    lesson(
        s,
        &a,
        "Never judge by papers",
        "A client is never judged by the papers he brings",
    )?;
    lesson(
        s,
        &handled,
        "No early referrals",
        "Nobody gets a referral before the first job",
    )?;
    lesson(
        s,
        &call,
        "Call script",
        "Open the first call with the budget",
    )?;
    let old = lesson(s, &call, "Three offers", "Make three offers to each client")?;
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
            "Three offers unless asked",
            "Make three offers unless the client asks for just one",
        ],
    )?;
    lesson(s, &yard, "Yard broom", "The broom lives behind the door")?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &[
            "save",
            "--kind",
            "lesson",
            "--",
            "Chimney sweeping",
            "The chimney is swept in autumn",
        ],
    )?;
    let weekend = child(s, &handled, "Weekend hours")?;
    lesson(
        s,
        &weekend,
        "Sundays",
        "The family keeps Sundays free of visits",
    )?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &["close", &weekend, "--abandoned", "--reason", "Settled"],
    )?;
    let motos = go(s, Some("ana"), None, 0, &["common", "--drawer", "motos"])?;
    assert!(
        motos
            .stdout
            .contains(&format!("{a} | Clients | drawer home | memories 5\n")),
        "{motos:?}"
    );
    let shop = go(s, Some("ana"), None, 0, &["common", "--drawer", "shop"])?;
    assert!(
        shop.stdout
            .contains(&format!("{sup} | Suppliers | drawer home | memories 0\n")),
        "{shop:?}"
    );
    let areas = go(s, Some("ana"), None, 0, &["list", "--areas"])?;
    assert!(
        areas.stdout.contains(&format!("{a} ")) && areas.stdout.contains("memories 5"),
        "{areas:?}"
    );
    assert_eq!(seen(s, "ana", "old")?.1.len(), 0);
    Ok(())
}
