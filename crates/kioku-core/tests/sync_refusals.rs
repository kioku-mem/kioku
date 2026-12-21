//! The packages that do not come in: each refusal says its cause and leaves the house as it was.

#[path = "support/house.rs"]
mod house;
#[path = "support/nodes.rs"]
mod nodes;
#[path = "support/tasks.rs"]
mod tasks;

use nodes::{Node, Outcome, cross};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use tasks::TestResult;

/// Tries to bring a package that must be refused with this cause, and checks that the house did not change.
fn refused(node: &mut Node, text: &str, cause: &str) -> TestResult {
    let state = |node: &Node| -> Outcome<Vec<String>> {
        let mut all = node.holds()?;
        all.extend(node.column("SELECT gid || local FROM sync_row")?);
        all.extend(node.column("SELECT node || received FROM sync_peer")?);
        all.extend(node.column("SELECT id FROM drawer")?);
        all.extend(node.column("SELECT name FROM agent")?);
        Ok(all)
    };
    let before = state(node)?;
    let Err(error) = node.store.sync_import("pat", text) else {
        return Err(format!("the package came in; it had to be refused with: {cause}").into());
    };
    let message = error.to_string();
    assert!(message.contains(cause), "wanted: {cause}\ngot: {message}");
    assert!(message.contains("nothing was imported"), "{message}");
    assert_eq!(before, state(node)?, "{cause}");
    // the rules are on again after a refusal too.
    assert!(node.sql("DELETE FROM event").is_err());
    Ok(())
}

/// Two houses, and the package with all of the first one.
fn sender() -> Outcome<(Node, Node, String)> {
    let (mut a, mut b) = (Node::of("pat")?, Node::of("pat")?);
    a.store.add_drawer("app", "projects/app", None)?;
    a.sql(&tasks::task("app-a1b2", "Move the queue", "ana"))?;
    a.save_in("", Some("app-a1b2"), ("Retries", "Three"))?;
    b.save("Its own", "Of b")?;
    b.store.sync_export("pat", None)?;
    let text = a.store.sync_export("pat", None)?.text;
    Ok((a, b, text))
}

/// The package with its last line made again, as somebody who writes one by hand does.
fn signed(body: &str) -> Outcome<String> {
    let rows = body
        .lines()
        .skip(1)
        .filter(|line| {
            !line.starts_with(r#"{"t":"drawer""#) && !line.starts_with(r#"{"t":"agent""#)
        })
        .count();
    let mut hash = String::new();
    for byte in Sha256::digest(body) {
        write!(hash, "{byte:02x}")?;
    }
    Ok(format!("{body}{{\"end\":{rows},\"sha256\":\"{hash}\"}}\n"))
}

fn body(text: &str) -> &str {
    text.trim_end()
        .rsplit_once('\n')
        .map_or("", |(body, _)| body)
}

// wherever the package is cut, it does not come in.
#[test]
fn a_package_that_is_cut_does_not_come_in() -> TestResult {
    let (_a, mut b, text) = sender()?;
    refused(&mut b, "", "the package is empty")?;
    let ends: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
    for at in ends.iter().step_by(4) {
        refused(
            &mut b,
            text.get(..*at).unwrap_or_default(),
            "cut or damaged",
        )?;
        refused(
            &mut b,
            text.get(..=*at)
                .filter(|cut| cut.len() < text.len())
                .unwrap_or("{"),
            "cut or damaged",
        )?;
    }
    refused(&mut b, text.trim_end(), "its last line does not end")?;
    b.store.sync_import("pat", &text)?;
    Ok(())
}

// one letter that is not the one that was written is enough.
#[test]
fn a_package_with_a_changed_letter_does_not_come_in() -> TestResult {
    let (_a, mut b, text) = sender()?;
    refused(&mut b, &text.replacen("Retries", "Retried", 1), "SHA-256")?;
    refused(
        &mut b,
        "this is not a package\nnor this\n",
        "cut or damaged",
    )?;
    Ok(())
}

// a package that agrees with its own sum but says something that cannot be.
#[test]
fn a_package_that_agrees_with_itself_and_is_wrong_does_not_come_in() -> TestResult {
    let (_a, mut b, text) = sender()?;
    let format = signed(&format!("{}\n", body(&text)).replacen(
        r#""kioku_sync":1"#,
        r#""kioku_sync":2"#,
        1,
    ))?;
    refused(&mut b, &format, "has format 2")?;
    let kind =
        signed(&format!("{}\n", body(&text)).replacen(r#""t":"task""#, r#""t":"spell""#, 1))?;
    refused(&mut b, &kind, "it has the kind 'spell'")?;
    // a memory whose task is not in the package nor in the house.
    let lines: Vec<&str> = body(&text)
        .lines()
        .filter(|line| !line.starts_with(r#"{"t":"task""#))
        .collect();
    refused(
        &mut b,
        &signed(&format!("{}\n", lines.join("\n")))?,
        "neither the package nor this house has",
    )?;
    // a task without its state.
    let lines: Vec<&str> = body(&text)
        .lines()
        .filter(|line| !line.contains(r#""part":"state""#))
        .collect();
    refused(
        &mut b,
        &signed(&format!("{}\n", lines.join("\n")))?,
        "no state of this task",
    )?;
    // a value that the database does not take.
    let wrong = signed(&format!("{}\n", body(&text)).replacen(
        r#""state":"open""#,
        r#""state":"asleep""#,
        1,
    ))?;
    refused(&mut b, &wrong, "the database refused the change")?;
    b.store
        .sync_import("pat", &signed(&format!("{}\n", body(&text)))?)?;
    Ok(())
}

// what is between what was received and where the package starts would be lost without anybody knowing it.
#[test]
fn a_package_that_leaves_a_gap_does_not_come_in() -> TestResult {
    let (mut a, mut b, _) = sender()?;
    let cursor = a.store.sync_export("pat", None)?.cursor;
    a.save("Later", "Text")?;
    let late = a.store.sync_export("pat", Some(&cursor))?;
    assert!(b.store.sync_leaves_gap("pat", &late.text)?);
    refused(&mut b, &late.text, "would be lost")?;
    cross(&mut a, &mut b)?;
    assert!(!b.store.sync_leaves_gap("pat", &late.text)?);
    Ok(())
}

// a cursor of before the house was put back from a copy is not believed: the whole package goes.
#[test]
fn a_cursor_of_another_time_gives_everything() -> TestResult {
    let (mut a, _, whole) = sender()?;
    let other = a.store.sync_export("pat", Some("3-00000000"))?;
    assert!(other.whole_instead);
    assert_eq!(other.text, whole);
    let far = a.store.sync_export("pat", Some("999999-00000000"))?;
    assert!(far.whole_instead);
    assert!(a.store.sync_export("pat", Some("yesterday")).is_err());
    Ok(())
}

#[test]
fn only_houses_of_one_owner_cross() -> TestResult {
    let (mut a, _, text) = sender()?;
    let mut other = Node::of("sam")?;
    let error = other.store.sync_import("sam", &text).err();
    let message = error.map_or_default(|e| e.to_string());
    assert!(
        message.contains("only houses of one owner are synced"),
        "{message}"
    );
    assert!(other.column("SELECT title FROM memory")?.is_empty());
    refused(&mut a, &text, "this same node")?;
    Ok(())
}

// a package has the personal drawer, so an agent that may not use it neither makes one nor brings one, and the agents
// that a package brings may not use it either.
#[test]
fn who_may_not_use_every_drawer_does_not_sync() -> TestResult {
    let (mut a, mut b, text) = sender()?;
    for caller in ["ana", "nobody"] {
        assert!(a.store.sync_export(caller, None).is_err());
        assert!(a.store.sync_import(caller, &text).is_err());
        assert!(a.store.sync_status(caller).is_err());
        assert!(a.store.sync_settle(caller, "0000000000").is_err());
        assert!(a.store.sync_new_node(caller).is_err());
    }
    a.store
        .add_agent("kai", kioku_core::AgentKind::Agent, true, &[])?;
    a.store.sync_export("kai", None)?;
    let report = cross(&mut a, &mut b)?;
    assert_eq!(report.agents, ["kai"]);
    assert_eq!(
        b.column("SELECT name FROM agent WHERE personal = 1")?,
        ["pat"]
    );
    Ok(())
}
