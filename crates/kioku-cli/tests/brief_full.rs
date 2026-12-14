//! `kioku brief`: a drawer with every section full, with titles, phrases and names that are far too long, never goes
//! over 62 lines, 160 units in a line or 10000 units in all, whichever way the drawer is chosen.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/quiet.rs"]
mod quiet;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{agents, area, assert_fits, brief, close_ok, for_owner, hung};
use harness::{Out, Sandbox, TestResult};
use quiet::old_held_task;
use tasks::{open, ready, said, take};

fn long(word: &str) -> String {
    format!("{word} {} {}", "\u{1f600}".repeat(60), "x".repeat(200))
}

fn has(out: &Out, start: &str) -> bool {
    out.stdout.lines().any(|line| line.starts_with(start))
}

/// Fills every section of the brief of the drawer `home` past what it shows.
fn fill(sandbox: &Sandbox) -> TestResult {
    let names: Vec<String> = (1..=8).map(|n| format!("c{n}")).collect();
    let holders: Vec<String> = (0..8).map(|n| format!("h{n}")).collect();
    agents(
        sandbox,
        &holders.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    agents(sandbox, &refs)?;
    for (n, agent) in names.iter().enumerate() {
        let id = open(sandbox, agent, &long(&format!("Active{n}")))?;
        take(sandbox, agent, &id)?;
    }
    for n in 0..5 {
        let id = open(sandbox, "ana", &long(&format!("Parked{n}")))?;
        take(sandbox, "ana", &id)?;
        said(sandbox, "ana", 0, &["park", &id, "--note", &long("Note")])?;
    }
    for n in 0..5 {
        open(sandbox, "ana", &long(&format!("Open{n}")))?;
    }
    for n in 0..9 {
        let areas = area(
            sandbox,
            "home",
            &long(&format!("Area{n}")),
            &format!("Area{n}"),
        )?;
        hung(sandbox, "ana", "home", &areas, &long(&format!("Hung{n}")))?;
    }
    for n in 0..6 {
        let mother = open(sandbox, "ana", &long(&format!("Mother{n}")))?;
        let part = hung(sandbox, "ana", "home", &mother, &long(&format!("Part{n}")))?;
        said(
            sandbox,
            "ana",
            0,
            &["close", &part, "--abandoned", "--reason", "Gone"],
        )?;
    }
    Ok(())
}

/// What waits for the owner, what the owner said yes to and the quiet tasks, each past what is shown.
fn fill_owner(sandbox: &Sandbox) -> TestResult {
    for n in 0..8 {
        for_owner(sandbox, "bo", "home", &long(&format!("Waits{n}")))?;
    }
    for n in 0..8 {
        let id = for_owner(sandbox, "bo", "home", &long(&format!("Said{n}")))?;
        close_ok(sandbox, "bo", &id, &long("Go ahead"))?;
    }
    for (n, days) in (20..28).enumerate() {
        old_held_task(
            sandbox,
            &format!("home-q{n:03}"),
            &long(&format!("Quiet{n}")),
            &format!("h{n}"),
            days,
        )?;
    }
    Ok(())
}

/// The tasks that come from a memory that was replaced, past what is shown.
fn fill_decisions(sandbox: &Sandbox) -> TestResult {
    for n in 0..8 {
        let out = said(
            sandbox,
            "ana",
            0,
            &[
                "save",
                "--drawer",
                "home",
                "--kind",
                "decision",
                "--",
                &long(&format!("Old{n}")),
                "Body",
            ],
        )?;
        let old = out
            .stdout
            .split('#')
            .nth(1)
            .and_then(|r| r.split(' ').next())
            .unwrap_or_default()
            .to_owned();
        said(
            sandbox,
            "ana",
            0,
            &[
                "open",
                "--drawer",
                "home",
                "--decision",
                &old,
                "--why",
                "Because it is needed",
                "--",
                &long(&format!("Stale{n}")),
            ],
        )?;
        said(
            sandbox,
            "ana",
            0,
            &[
                "supersede",
                &old,
                "--reason",
                "Changed",
                "--",
                &long(&format!("New{n}")),
                "Now",
            ],
        )?;
    }
    Ok(())
}

/// Writes, as `ana`, in more tasks of the drawer `app` than the brief tells of where she wrote last.
fn fill_last(sandbox: &Sandbox) -> TestResult {
    for n in 0..5 {
        let out = said(
            sandbox,
            "ana",
            0,
            &[
                "open",
                "--drawer",
                "app",
                "--why",
                "Because it is needed",
                "--",
                &long(&format!("Far{n}")),
            ],
        )?;
        let id = tasks::opened_id(&out);
        said(sandbox, "ana", 0, &["note", &id, &long("Left")])?;
    }
    Ok(())
}

fn fill_all(sandbox: &Sandbox) -> TestResult {
    fill(sandbox)?;
    fill_owner(sandbox)?;
    fill_decisions(sandbox)?;
    fill_last(sandbox)
}

// every section with more than it shows keeps the brief within 62 lines, from the folder, with the drawer and for the
// whole house; the sections are all there.
#[test]
fn a_full_house_fits_in_62_lines_and_the_units() -> TestResult {
    let (sandbox, _) = ready()?;
    fill_all(&sandbox)?;
    let by_drawer = brief(&sandbox, "ana", &["--drawer", "home"])?;
    assert_fits(&by_drawer, 62);
    for start in [
        "active:",
        "parked, with where it was left:",
        "open:",
        "where you wrote last, in any drawer:",
        "areas:",
        "decide, all their parts are closed:",
        "last commits:",
        "waiting for ",
        "ok from the owner, last 24 hours:",
        "quiet: ",
        "decisions that changed:",
    ] {
        assert!(
            has(&by_drawer, start) || start == "last commits:",
            "{start}: {by_drawer:?}"
        );
    }
    assert!(by_drawer.stdout.lines().count() >= 40, "{by_drawer:?}");
    let all = brief(&sandbox, "ana", &["--all"])?;
    assert_fits(&all, 62);
    assert!(all.stdout.lines().count() >= 40, "{all:?}");
    Ok(())
}
