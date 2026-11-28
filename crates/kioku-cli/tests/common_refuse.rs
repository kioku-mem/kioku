//! What the owner is refused when marking: each refusal has its exit status and its cause, and writes nothing.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, area, child, go, is_common, owner, owner_refused, snapshot, world};

// the things that are understood and do not hold come out with status 1 and say why; nothing is written.
#[test]
fn what_does_not_hold_is_refused_with_its_cause_and_marks_nothing() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let r = child(s, &a, "How a client is handled")?;
    let gone = area(s, None, "A subject that ended", "Gone")?;
    go(
        s,
        Some("ana"),
        None,
        0,
        &["close", &gone, "--abandoned", "--reason", "Nobody needs it"],
    )?;
    let before = snapshot(s)?;
    owner_refused(
        s,
        1,
        &["admin", "common", "home-zzzz", "--folder", "clients"],
        &["home-zzzz"],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &r, "--folder", "clients"],
        &["not an area", &r],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &gone, "--folder", "clients"],
        &["closed"],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &a, "--drawer", "personal"],
        &["personal"],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &a, "--drawer", "home"],
        &["own drawer"],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &a, "--drawer", "nowhere"],
        &["unknown drawer"],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &a, "--drawer", "system"],
        &["unknown drawer"],
    )?;
    let outside = s.outside().display().to_string();
    owner_refused(
        s,
        1,
        &["admin", "common", &a, "--folder", &outside],
        &["outside"],
    )?;
    owner_refused(
        s,
        1,
        &["admin", "common", &a, "--folder", "/tmp"],
        &["outside"],
    )?;
    let house = s.house().display().to_string();
    for root in [".", house.as_str()] {
        owner_refused(
            s,
            1,
            &["admin", "common", &a, "--folder", root],
            &["--drawer"],
        )?;
    }
    assert_eq!(snapshot(s)?, before);
    for drawer in ["motos", "bikes", "shop", "old", "home"] {
        is_common(s, drawer, &[])?;
    }
    assert!(
        owner(s, &["admin", "common"])?
            .stdout
            .starts_with("common areas: none\n")
    );
    Ok(())
}

// an area that lives in the personal drawer is never marked.
#[test]
fn an_area_of_the_personal_drawer_is_not_marked() -> Res<()> {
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
    owner_refused(
        s,
        1,
        &["admin", "common", &mine, "--folder", "clients"],
        &["personal"],
    )?;
    assert_eq!(snapshot(s)?.split(' ').next(), Some("0"));
    Ok(())
}

// a command that is badly written comes out with status 2, says what is missing and writes nothing.
#[test]
fn a_badly_written_command_is_status_2_and_writes_nothing() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let a = area(s, None, "Everything the next client needs", "Clients")?;
    let r = child(s, &a, "How a client is handled")?;
    let before = snapshot(s)?;
    owner_refused(s, 2, &["admin", "common", &a], &["--folder", "--drawer"])?;
    owner_refused(
        s,
        2,
        &["admin", "common", &a, "--remove"],
        &["--folder", "--drawer"],
    )?;
    owner_refused(
        s,
        2,
        &[
            "admin", "common", &a, "--folder", "clients", "--drawer", "shop",
        ],
        &["--folder", "--drawer"],
    )?;
    owner_refused(s, 2, &["admin", "common", "--folder", "clients"], &["area"])?;
    owner_refused(s, 2, &["admin", "common", "--drawer", "shop"], &["area"])?;
    owner_refused(s, 2, &["admin", "common", "--remove"], &["area"])?;
    owner_refused(
        s,
        2,
        &["admin", "common", &a, &r, "--folder", "clients"],
        &["one area"],
    )?;
    owner_refused(s, 2, &["admin", "common", &a, "--bogus"], &["--bogus"])?;
    for folder in [
        "clients/../shop",
        "clients/",
        "clients//x",
        "",
        "./clients",
        "a\\b",
    ] {
        owner_refused(
            s,
            2,
            &["admin", "common", &a, "--folder", folder],
            &["folder"],
        )?;
        owner_refused(
            s,
            2,
            &["admin", "common", &a, "--folder", folder, "--remove"],
            &["folder"],
        )?;
    }
    assert_eq!(snapshot(s)?, before);
    Ok(())
}
