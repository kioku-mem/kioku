//! `kioku sync` from the terminal: packages in files and in pipes, and what it says of a command that does not fit.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;

fn house() -> Result<Sandbox, Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    Ok(sandbox)
}

fn sync(sandbox: &Sandbox, args: &[&str], stdin: &str) -> Result<Out, Box<dyn Error>> {
    let mut line = vec!["sync"];
    line.extend(args);
    sandbox
        .kioku(&line)
        .agent("pat")
        .stdin(stdin.as_bytes())
        .run()
}

fn titles(sandbox: &Sandbox) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(sandbox
        .raw()?
        .prepare("SELECT title FROM memory WHERE state = 'current' ORDER BY title")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?)
}

/// The cursor that the status of a node says.
fn cursor(sandbox: &Sandbox) -> Result<String, Box<dyn Error>> {
    let status = sync(sandbox, &["status"], "")?;
    let first = status.stdout.lines().next().unwrap_or_default().to_owned();
    Ok(first
        .split_once("cursor ")
        .map(|(_, cursor)| cursor.to_owned())
        .ok_or(first)?)
}

// node-a writes a file, node-b brings it and pipes its own to node-c, and node-c to node-a.
#[test]
fn three_nodes_cross_with_files_and_pipes() -> TestResult {
    let (a, b, c) = (house()?, house()?, house()?);
    a.save("ana", "lesson", "From node-a", "One")?;
    b.save("ana", "lesson", "From node-b", "Two")?;
    c.save("ana", "lesson", "From node-c", "Three")?;
    let file = a.outside().join("package.jsonl").display().to_string();
    let wrote = sync(&a, &["export", "--out", &file], "")?;
    assert_eq!(wrote.code, 0, "{wrote:?}");
    assert!(wrote.stdout.starts_with("exported "), "{wrote:?}");
    assert!(wrote.stdout.contains(&cursor(&a)?), "{wrote:?}");
    let brought = sync(&b, &["import", "--in", &file], "")?;
    assert_eq!(brought.code, 0, "{brought:?}");
    assert!(brought.stdout.contains("memory 1"), "{brought:?}");
    let piped = sync(&b, &["export"], "")?;
    assert_eq!(sync(&c, &["import"], &piped.stdout)?.code, 0);
    let since = cursor(&a)?;
    let piped = sync(&c, &["export"], "")?;
    assert_eq!(sync(&a, &["import"], &piped.stdout)?.code, 0);
    assert_eq!(titles(&a)?, ["From node-a", "From node-b", "From node-c"]);
    assert_eq!(titles(&a)?, titles(&c)?);

    // only what came after the cursor goes, and bringing it again says that there is nothing new.
    let late = sync(&a, &["export", "--since", &since], "")?;
    assert!(!late.stdout.contains("From node-a"), "{late:?}");
    assert!(late.stdout.contains("From node-c"), "{late:?}");
    assert_eq!(sync(&b, &["import"], &late.stdout)?.code, 0);
    assert_eq!(titles(&b)?, titles(&a)?);
    let again = sync(&b, &["import"], &late.stdout)?;
    assert!(again.stdout.contains("nothing new"), "{again:?}");
    let status = sync(&b, &["status"], "")?;
    assert_eq!(status.stdout.matches("peer ").count(), 1, "{status:?}");
    assert!(status.stdout.contains("disputes: none"), "{status:?}");
    Ok(())
}

// a package holds the personal drawer: its file is of its owner alone, and it does not take the place of another one.
#[test]
fn the_file_of_a_package_is_private_and_new() -> TestResult {
    let a = house()?;
    let file = a.outside().join("package.jsonl");
    let path = file.display().to_string();
    assert_eq!(sync(&a, &["export", "--out", &path], "")?.code, 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file)?.permissions().mode() & 0o777,
            0o600
        );
    }
    let held = std::fs::read(&file)?;
    let again = sync(&a, &["export", "--out", &path], "")?;
    assert_eq!(again.code, 1, "{again:?}");
    assert!(again.stderr.contains("already a file"), "{again:?}");
    assert_eq!(held, std::fs::read(&file)?);
    Ok(())
}

// the core writes its own JSON: another reader reads every line, and another writer writes the same bytes.
#[test]
fn every_line_of_a_package_is_json_for_anybody() -> TestResult {
    let a = house()?;
    a.save(
        "ana",
        "lesson",
        "A \"quoted\" title",
        "Tab\tand line\nand back\\slash, caf\u{e9} \u{1f600} \u{2028} \u{7f}",
    )?;
    let package = sync(&a, &["export"], "")?.stdout;
    assert!(package.lines().count() >= 5, "{package}");
    for line in package.lines() {
        let read: serde_json::Value = serde_json::from_str(line)?;
        assert_eq!(read.to_string(), line);
    }
    let b = house()?;
    assert_eq!(sync(&b, &["import"], &package)?.code, 0);
    let bodies = |node: &Sandbox| -> Result<String, Box<dyn Error>> {
        Ok(node
            .raw()?
            .query_row("SELECT title || body FROM memory", [], |row| row.get(0))?)
    };
    assert_eq!(bodies(&a)?, bodies(&b)?);
    Ok(())
}

#[test]
fn a_cut_package_is_refused_and_writes_nothing() -> TestResult {
    let (a, b) = (house()?, house()?);
    a.save("ana", "lesson", "From node-a", "One")?;
    let whole = sync(&a, &["export"], "")?.stdout;
    let half = whole.get(..whole.len() / 2).unwrap_or_default();
    for (text, cause) in [(half, "cut or damaged"), ("", "is empty")] {
        let out = sync(&b, &["import"], text)?;
        assert_eq!(out.code, 1, "{out:?}");
        assert!(out.stderr.contains(cause), "{out:?}");
        assert!(out.stderr.contains("nothing was imported"), "{out:?}");
    }
    assert!(titles(&b)?.is_empty());
    let missing = sync(&b, &["import", "--in", "no-such-file"], "")?;
    assert_eq!(missing.code, 2, "{missing:?}");
    Ok(())
}

// both sides of a dispute are in the status, and settle closes it.
#[test]
fn a_dispute_is_seen_and_settled() -> TestResult {
    let (a, b) = (house()?, house()?);
    a.save("ana", "lesson", "Retries", "Three")?;
    let first = sync(&a, &["export"], "")?.stdout;
    assert_eq!(sync(&b, &["import"], &first)?.code, 0);
    for (node, title) in [(&a, "Retries five"), (&b, "Retries ten")] {
        let done = node
            .kioku(&[
                "supersede",
                "1",
                "--reason",
                "it changed",
                "--",
                title,
                "Text",
            ])
            .agent("ana")
            .run()?;
        assert_eq!(done.code, 0, "{done:?}");
    }
    let from_a = sync(&a, &["export"], "")?.stdout;
    let brought = sync(&b, &["import"], &from_a)?;
    assert!(brought.stdout.contains("dispute "), "{brought:?}");
    let status = sync(&b, &["status"], "")?.stdout;
    assert!(status.contains("disputes: 1"), "{status}");
    assert!(
        status.contains("Retries five") && status.contains("Retries ten"),
        "{status}"
    );
    let name = status
        .split_once("kioku sync settle ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .ok_or("no way to settle")?;
    let settled = sync(&b, &["settle", name], "")?;
    assert_eq!(settled.code, 0, "{settled:?}");
    assert!(sync(&b, &["status"], "")?.stdout.contains("disputes: none"));
    assert_eq!(sync(&b, &["settle", name], "")?.code, 1);
    assert_eq!(titles(&b)?, ["Retries five", "Retries ten"]);
    Ok(())
}

#[test]
fn a_line_that_does_not_fit_says_the_usage() -> TestResult {
    let a = house()?;
    for args in [
        &[][..],
        &["everything"],
        &["status", "now"],
        &["export", "--in", "x"],
        &["export", "--since", "yesterday"],
        &["import", "--out", "x"],
        &["peer"],
        &["peer", "node-b", "node-c"],
        &["peer", "--", "-oProxyCommand=true"],
        &["peer", "node-b", "--transport", ""],
        &["peer", "node-b", "--program", " "],
        &["settle"],
        &["new-node", "x"],
    ] {
        let out = sync(&a, args, "")?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
    }
    Ok(())
}

#[test]
fn an_agent_that_does_not_read_every_drawer_does_not_sync() -> TestResult {
    let a = house()?;
    let out = a.kioku(&["sync", "export"]).agent("ana").run()?;
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let none = a.kioku(&["sync", "status"]).run()?;
    assert_ne!(none.code, 0, "{none:?}");
    Ok(())
}
