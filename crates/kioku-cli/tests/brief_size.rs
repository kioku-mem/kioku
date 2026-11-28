//! `kioku brief`: a full drawer, a full house, long titles, emojis, long names and long paths never go over the
//! lines, the units per line or the units in all.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{agents, assert_fits, brief, brief_in, section};
use harness::{Sandbox, TestResult};
use tasks::{ready, run, said, take};

/// Opens a task of the drawer `wide` with the title given, and returns its id.
fn open_wide(
    sandbox: &Sandbox,
    agent: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let args = [
        "open",
        "--drawer",
        "wide",
        "--why",
        "Because it is needed",
        title,
    ];
    Ok(tasks::opened_id(&said(sandbox, agent, 0, &args)?))
}

/// A drawer with a long folder, a long name and alias, a long description and a repository with a long subject.
fn wide_drawer(sandbox: &Sandbox) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let long_path = format!("projects/{}", "p".repeat(140));
    let folder = sandbox.house().join(&long_path);
    std::fs::create_dir_all(&folder)?;
    let (name, alias) = ("n".repeat(30), "m".repeat(30));
    let line = "a".repeat(120);
    let text = format!("{line}\n{line}\n{line}");
    for args in [
        vec!["admin", "drawer", "add", "wide", "--path", &long_path],
        vec!["admin", "drawer", "name", "wide", &name, "--alias", &alias],
    ] {
        let done = run(sandbox, "pat", &args)?;
        assert_eq!(done.code, 0, "{done:?}");
    }
    let described = run(sandbox, "ana", &["describe", "--drawer", "wide", &text])?;
    assert_eq!(described.code, 0, "{described:?}");
    sandbox.git(&folder, &["init", "-q"])?;
    for subject in ["One", "Two", &"u".repeat(400)] {
        sandbox.git(&folder, &["commit", "--allow-empty", "-q", "-m", subject])?;
    }
    Ok(folder)
}

/// Eight active tasks, four parked with long notes and four open, all with titles that are far too long.
fn wide_work(sandbox: &Sandbox) -> TestResult {
    let emoji = "\u{1f600}".repeat(100);
    let mut n = 0_u32;
    for agent in ["c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8"] {
        n = u32::saturating_add(n, 1);
        let id = open_wide(
            sandbox,
            agent,
            &format!("w{n}x w{n}y w{n}z {emoji} {}", "x".repeat(200)),
        )?;
        take(sandbox, agent, &id)?;
    }
    for _ in 0..4 {
        n = u32::saturating_add(n, 1);
        let id = open_wide(
            sandbox,
            "ana",
            &format!("w{n}x w{n}y w{n}z {}", "\u{f1}".repeat(200)),
        )?;
        take(sandbox, "ana", &id)?;
        said(
            sandbox,
            "ana",
            0,
            &[
                "park",
                &id,
                "--note",
                &format!("{} {emoji}", "z".repeat(300)),
            ],
        )?;
    }
    for _ in 0..4 {
        n = u32::saturating_add(n, 1);
        open_wide(
            sandbox,
            "ana",
            &format!("w{n}x w{n}y w{n}z {emoji}{}", "o".repeat(300)),
        )?;
    }
    Ok(())
}

// every section full, with titles and notes that are far too long and with letters that take two units, comes out
// within 27 lines whatever the way the drawer is chosen.
#[test]
fn a_full_drawer_fits_in_its_lines_and_units() -> TestResult {
    let (sandbox, _) = ready()?;
    agents(&sandbox, &["c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8"])?;
    let folder = wide_drawer(&sandbox)?;
    wide_work(&sandbox)?;
    let by_folder = brief_in(&sandbox, "ana", &folder, &[])?;
    assert_eq!(by_folder.code, 0, "{by_folder:?}");
    assert_fits(&by_folder, 27);
    assert_eq!(
        section(&by_folder, "last commits:").len(),
        3,
        "{by_folder:?}"
    );
    assert_eq!(section(&by_folder, "active:").len(), 4, "{by_folder:?}");
    let chosen = brief(&sandbox, "ana", &["--drawer", "wide"])?;
    assert_fits(&chosen, 27);
    let all = brief(&sandbox, "ana", &["--all"])?;
    assert_fits(&all, 27);
    Ok(())
}
