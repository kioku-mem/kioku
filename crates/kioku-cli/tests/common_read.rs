//! Reading what is common to a drawer when the command is badly used, and the order of what it says.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, area, go, owner, world};

// without an agent the command is not understood and names the variable; the options that do not exist and a loose
// argument are not understood either.
#[test]
fn a_badly_written_read_is_status_2() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let out = go(s, None, None, 2, &["common", "--drawer", "motos"])?;
    assert!(out.all().contains("KIOKU_AGENT"), "{out:?}");
    for args in [
        vec!["common", "--bogus"],
        vec!["common", "extra"],
        vec!["common", "--all"],
        vec!["common", "--drawer", "motos", "--drawer", "shop"],
    ] {
        go(s, Some("bo"), None, 2, &args)?;
    }
    Ok(())
}

// outside every drawer the command points at --drawer, a drawer that does not exist is said so with the words that were
// written, and a folder that is in the house but in no drawer is outside every drawer too.
#[test]
fn outside_a_drawer_the_read_asks_for_the_drawer() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let out = go(s, Some("bo"), Some(&s.outside()), 1, &["common"])?;
    assert!(out.all().contains("--drawer"), "{out:?}");
    let nowhere = go(s, Some("bo"), None, 1, &["common", "--drawer", "nowhere"])?;
    assert!(
        nowhere.all().contains("unknown drawer 'nowhere'"),
        "{nowhere:?}"
    );
    std::fs::create_dir_all(s.house().join("loose"))?;
    let loose = go(
        s,
        Some("bo"),
        Some(&s.house().join("loose")),
        1,
        &["common"],
    )?;
    assert!(loose.all().contains("--drawer"), "{loose:?}");
    Ok(())
}

// the areas come by short name without looking at capitals, and then by id; each says its drawer and its memories.
#[test]
fn the_areas_come_by_name_and_then_by_id() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let beta = area(s, None, "What the second group needs", "Beta")?;
    let alpha = area(s, Some(&w.shop), "What the first group needs", "alpha")?;
    let gamma = area(s, Some(&w.bikes), "What the third group needs", "Gamma")?;
    for (id, to) in [(&beta, "clients"), (&alpha, "clients"), (&gamma, "clients")] {
        owner(s, &["admin", "common", id, "--folder", to])?;
    }
    let out = go(s, Some("bo"), Some(&w.motos), 0, &["common"])?;
    let names: Vec<&str> = out
        .stdout
        .lines()
        .skip(1)
        .filter_map(|line| line.split(" | ").nth(1))
        .collect();
    assert_eq!(names, ["alpha", "Beta", "Gamma"], "{out:?}");
    assert!(
        out.stdout.starts_with("drawer motos: common areas: 3\n"),
        "{out:?}"
    );
    Ok(())
}

// what is personal is left out when it is read even if a mark got there with the rules of the database dropped: an area
// that lives in the personal drawer is common to nobody, and nothing is common to the personal drawer.
#[test]
fn what_is_personal_stays_out_even_when_the_rules_are_dropped() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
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
    let common = area(s, None, "Everything the next client needs", "Clients")?;
    let raw = s.raw()?;
    raw.execute_batch(
        "DROP TRIGGER common_area_not_of_a_personal_area; DROP TRIGGER common_area_not_to_personal",
    )?;
    for (id, mark) in [
        (&mine, "folder, agent) VALUES ('{}', 'clients'"),
        (&common, "drawer, agent) VALUES ('{}', 'personal'"),
    ] {
        let columns = mark.replace("{}", id);
        raw.execute_batch(&format!("INSERT INTO common_area (area, {columns}, 'pat')"))?;
    }
    assert_eq!(
        go(s, Some("bo"), None, 0, &["common", "--drawer", "motos"])?.stdout,
        "drawer motos: common areas: none\n"
    );
    assert_eq!(
        go(s, Some("kai"), None, 0, &["common", "--drawer", "personal"])?.stdout,
        "drawer personal: common areas: none\n"
    );
    Ok(())
}
