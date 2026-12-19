//! Who marks and who reads: only the owner marks, takes away and lists the marks; any agent, the worker too, reads what
//! is common to a drawer; an agent tied to some drawers sees only what falls in them, and is told that another drawer
//! does not exist, with the words it wrote and nothing else.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, area, go, is_common, owner, snapshot, world};

// anyone but the owner is refused, marking, taking away and listing, with the word owner; the owner is welcome whether
// it runs at the terminal or by its name.
#[test]
fn only_the_owner_marks_and_lists() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    for who in ["ana", "bo", "wil", "tim"] {
        for args in [
            vec!["admin", "common"],
            vec!["admin", "common", &a, "--folder", "clients"],
            vec!["admin", "common", &a, "--folder", "clients", "--remove"],
            vec!["admin", "common", &a, "--drawer", "shop"],
        ] {
            let out = go(s, Some(who), None, 1, &args)?;
            assert!(out.all().contains("owner"), "{who} {args:?}: {out:?}");
        }
    }
    assert_eq!(snapshot(s)?.split(' ').next(), Some("0"));
    let named = go(
        s,
        Some("pat"),
        None,
        0,
        &["admin", "common", &a, "--folder", "clients"],
    )?;
    assert!(
        named
            .stdout
            .starts_with(&format!("common {a} | folder clients")),
        "{named:?}"
    );
    go(
        s,
        Some("pat"),
        None,
        0,
        &["admin", "common", &a, "--folder", "clients", "--remove"],
    )?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    assert_eq!(
        go(s, Some("pat"), None, 0, &["admin", "common"])?
            .stdout
            .lines()
            .next(),
        Some("common areas: 1")
    );
    Ok(())
}

// every agent reads what is common to a drawer: from the drawer folder or from elsewhere with --drawer; the personal
// drawer never has any.
#[test]
fn every_agent_reads_what_is_common() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let line = format!("{a} | Clients | drawer home | memories 0");
    for who in ["ana", "bo", "wil"] {
        let out = go(s, Some(who), None, 0, &["common", "--drawer", "motos"])?;
        assert_eq!(
            out.stdout,
            format!("drawer motos: common areas: 1\n{line}\n"),
            "{who}"
        );
    }
    let here = go(s, Some("bo"), Some(&w.motos), 0, &["common"])?;
    assert!(
        here.stdout.starts_with("drawer motos: common areas: 1\n"),
        "{here:?}"
    );
    let other = go(
        s,
        Some("bo"),
        Some(&w.bikes),
        0,
        &["common", "--drawer", "motos"],
    )?;
    assert!(
        other.stdout.starts_with("drawer motos: common areas: 1\n"),
        "{other:?}"
    );
    let shop = go(s, Some("bo"), Some(&w.shop), 0, &["common"])?;
    assert_eq!(shop.stdout, "drawer shop: common areas: none\n");
    let personal_refused = go(s, Some("bo"), None, 1, &["common", "--drawer", "personal"])?;
    assert!(
        personal_refused.stderr.contains("personal"),
        "{personal_refused:?}"
    );
    let personal = go(s, Some("pat"), None, 0, &["common", "--drawer", "personal"])?;
    assert_eq!(personal.stdout, "drawer personal: common areas: none\n");
    Ok(())
}

// an agent tied to a drawer sees what is common only when the area lives in a drawer it reaches; the area that lives
// elsewhere is not shown, and the mark is still there for those who reach it.
#[test]
fn a_tied_agent_sees_only_what_falls_in_its_drawers() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let own = area(s, Some(&w.bikes), "What holds for the bike folks", "Bike")?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    owner(s, &["admin", "common", &own, "--drawer", "motos"])?;
    let tim = go(s, Some("tim"), None, 0, &["common", "--drawer", "motos"])?;
    assert_eq!(tim.stdout, "drawer motos: common areas: none\n");
    owner(
        s,
        &[
            "admin", "agent", "add", "kim", "--drawer", "motos", "--drawer", "bikes",
        ],
    )?;
    let kim = go(s, Some("kim"), None, 0, &["common", "--drawer", "motos"])?;
    assert_eq!(
        kim.stdout,
        format!("drawer motos: common areas: 1\n{own} | Bike | drawer bikes | memories 0\n")
    );
    is_common(s, "motos", &[&a, &own])?;
    Ok(())
}

// a drawer the agent is tied away from is answered like a drawer that does not exist: the words it wrote, no word of
// being tied and no name of another drawer; from a folder that is not its own the answer points at --drawer.
#[test]
fn a_tied_agent_is_told_that_the_other_drawer_does_not_exist() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    owner(s, &["admin", "drawer", "alias", "bikes", "cycles"])?;
    for (who, asked, hidden) in [
        ("tim", "bikes", ["tied", "motos", "home"]),
        ("tim", "home", ["tied", "motos", "bikes"]),
        ("tim", "personal", ["tied", "motos", "home"]),
        ("tim", "cycles", ["tied", "motos", "bikes"]),
        ("tim", "nowhere", ["tied", "motos", "bikes"]),
    ] {
        let out = go(s, Some(who), None, 1, &["common", "--drawer", asked])?;
        let said = out.all();
        assert!(
            said.contains(&format!("unknown drawer '{asked}'")),
            "{said}"
        );
        for word in hidden {
            assert!(!said.contains(word), "{who} {asked}: {said} names {word}");
        }
    }
    let from_bikes = go(s, Some("tim"), Some(&w.bikes), 1, &["common"])?;
    let said = from_bikes.all();
    assert!(said.contains("--drawer"), "{said}");
    assert!(!said.contains("motos") && !said.contains("bikes"), "{said}");
    Ok(())
}
