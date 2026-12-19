//! What pinning refuses, each with its cause and the way forward, and without writing anything: the memory of
//! another agent, one that does not exist or is not seen, one that was replaced or is archived, and who may not pin.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/pins.rs"]
mod pins;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use pins::{refused_pin, save, save_in};
use tasks::{ready, said};

// the memory of another agent is not pinned, and its pin is not changed: the answer says whose it is and how to
// make a copy of one's own.
#[test]
fn the_memory_of_another_agent_is_not_pinned_or_repinned() -> TestResult {
    let (sandbox, _) = ready()?;
    let mine = save(&sandbox, "ana", "Hinges")?.to_string();
    let theirs = save(&sandbox, "bo", "Latch")?.to_string();
    said(&sandbox, "ana", 0, &["pin", &mine, "docs/gate.md"])?;
    let said_so = refused_pin(&sandbox, "ana", 1, &["pin", &theirs, "docs/latch.md"])?;
    assert!(said_so.contains("owned by bo"), "{said_so}");
    assert!(
        said_so.contains(&format!("kioku adopt {theirs}")),
        "{said_so}"
    );
    let repin = refused_pin(&sandbox, "bo", 1, &["pin", &mine, "docs/other.md"])?;
    assert!(repin.contains("owned by ana"), "{repin}");
    assert!(repin.contains(&format!("kioku adopt {mine}")), "{repin}");
    Ok(())
}

// a memory that does not exist and one that an agent tied to other drawers does not see answer alike: no memory and
// its number, and nothing of what it says.
#[test]
fn a_memory_that_is_missing_or_not_seen_is_no_memory() -> TestResult {
    let (sandbox, _) = ready()?;
    let said_so = refused_pin(&sandbox, "ana", 1, &["pin", "999", "docs/a.md"])?;
    assert!(
        said_so.contains("no memory") && said_so.contains("999"),
        "{said_so}"
    );
    let n = save(&sandbox, "ana", "Hinges")?.to_string();
    said(
        &sandbox,
        "pat",
        0,
        &["admin", "agent", "add", "tia", "--drawer", "app"],
    )?;
    let hidden = refused_pin(&sandbox, "tia", 1, &["pin", &n, "docs/a.md"])?;
    assert!(
        hidden.contains("no memory") && !hidden.contains("Hinges"),
        "{hidden}"
    );
    let own = save_in(&sandbox, "tia", "app", "Appmem")?.to_string();
    let pinned = said(&sandbox, "tia", 0, &["pin", &own, "docs/app.md"])?;
    assert_eq!(
        pinned.stdout,
        format!("pinned #{own} | lives in docs/app.md\n")
    );
    Ok(())
}

// a memory that was replaced is not pinned: the answer sends to the one that counts today, also when the chain has
// several turns. An archived memory is not pinned and the answer does not write a null.
#[test]
fn what_was_replaced_sends_to_the_memory_of_today_and_what_is_archived_says_so() -> TestResult {
    let (sandbox, _) = ready()?;
    let first = save(&sandbox, "ana", "Hinges")?.to_string();
    let second = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &first,
            "--reason",
            "Sharper",
            "--",
            "Hinges v2",
            "Oil and check",
        ],
    )?;
    let second = second
        .stdout
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .trim_start_matches('#')
        .to_owned();
    let third = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &second,
            "--reason",
            "Again",
            "--",
            "Hinges v3",
            "Oil, check, measure",
        ],
    )?;
    let third = third
        .stdout
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .trim_start_matches('#')
        .to_owned();
    for old in [&first, &second] {
        let said_so = refused_pin(&sandbox, "ana", 1, &["pin", old, "docs/old.md"])?;
        assert!(said_so.contains("superseded"), "{said_so}");
        assert!(said_so.contains(&format!("kioku pin {third}")), "{said_so}");
    }
    let kept = save(&sandbox, "ana", "Old rule")?;
    let raw = sandbox.raw()?;
    raw.execute_batch(&format!(
        "DROP TRIGGER memory_keep; UPDATE memory SET state = 'archived' WHERE id = {kept}"
    ))?;
    let said_so = refused_pin(
        &sandbox,
        "ana",
        1,
        &["pin", &kept.to_string(), "docs/old.md"],
    )?;
    assert!(
        said_so.contains("archived") && !said_so.contains("NULL"),
        "{said_so}"
    );
    Ok(())
}

// a worker does not pin and is sent to jot; with no agent the command says which variable is missing; in the
// personal drawer an agent without permission is refused, another permitted reader is told whose memory it is, and
// its owner pins it.
#[test]
fn who_may_pin_a_worker_nobody_and_the_personal_drawer() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = save(&sandbox, "ana", "Hinges")?.to_string();
    let worker = refused_pin(&sandbox, "wil", 1, &["pin", &n, "docs/a.md"])?;
    assert!(worker.contains("kioku jot"), "{worker}");
    let nobody = sandbox.kioku(&["pin", &n, "docs/a.md"]).run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.all().contains("KIOKU_AGENT"), "{nobody:?}");
    let diet = save_in(&sandbox, "kai", "personal", "Diet")?.to_string();
    let denied = refused_pin(&sandbox, "bo", 1, &["pin", &diet, "docs/diet.md"])?;
    assert!(denied.contains("personal"), "{denied}");
    let other = refused_pin(&sandbox, "pat", 1, &["pin", &diet, "docs/diet.md"])?;
    assert!(other.contains("owned by kai"), "{other}");
    let own = said(&sandbox, "kai", 0, &["pin", &diet, "docs/diet.md"])?;
    assert_eq!(
        own.stdout,
        format!("pinned #{diet} | lives in docs/diet.md\n")
    );
    Ok(())
}
