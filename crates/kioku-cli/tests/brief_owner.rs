//! `kioku brief`: what waits for the owner of the house and the owner's last oks. A task of the owner has its own
//! section, never counts as parked or open work of the agent, and the name of the owner is the one of the house.

#[path = "support/brief.rs"]
mod brief_help;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use brief_help::{age_closing, brief, close_ok, for_owner, ids, section};
use harness::{Sandbox, TestResult};
use tasks::{open, ready, said, take};

const WAITING: &str = "waiting for pat:";

// three tasks of the owner, the newest first, with the order that lists them all; the tasks of the owner are not
// parked or open work, and what is alive stays in the brief; the owner reads them as for him.
#[test]
fn what_waits_for_the_owner_has_its_section_and_is_not_parked_or_open_work() -> TestResult {
    let (sandbox, _) = ready()?;
    let parked = open(&sandbox, "ana", "Oil the hinges")?;
    take(&sandbox, "ana", &parked)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &parked, "--note", "Waiting for oil"],
    )?;
    let mut waiting = Vec::new();
    for (agent, title) in [
        ("bo", "Approve the roof budget"),
        ("bo", "Sign the fence contract"),
        ("kai", "Choose the pump model"),
        ("bo", "Decide on solar panels"),
        ("bo", "Pick the gate colour"),
    ] {
        waiting.push(for_owner(&sandbox, agent, "home", title)?);
    }
    let own = open(&sandbox, "pat", "Count the tiles")?;
    take(&sandbox, "pat", &own)?;
    let out = brief(&sandbox, "ana", &[])?;
    let newest: Vec<String> = waiting.iter().rev().take(3).cloned().collect();
    assert_eq!(ids(&out, WAITING), newest, "{out:?}");
    assert_eq!(
        section(&out, WAITING),
        [
            format!("  {} | Pick the gate colour | for pat", newest[0]),
            format!("  {} | Decide on solar panels | for pat", newest[1]),
            format!("  {} | Choose the pump model | for pat", newest[2]),
            "  and 2 more | kioku list --for-owner".to_owned(),
        ]
    );
    assert_eq!(
        ids(&out, "parked, with where it was left:"),
        std::slice::from_ref(&parked)
    );
    assert!(section(&out, "open:").is_empty(), "{out:?}");
    assert_eq!(ids(&out, "active:"), std::slice::from_ref(&own), "{out:?}");
    let at = |text: &str| out.stdout.find(text).unwrap_or(usize::MAX);
    assert!(
        at("parked, with") < at(WAITING) && at(WAITING) < at("kioku search"),
        "{out:?}"
    );
    // the owner reads the same rows as for him
    let mine = brief(&sandbox, "pat", &[])?;
    assert_eq!(
        section(&mine, "waiting for you:")[0],
        format!("  {} | Pick the gate colour | for you", newest[0])
    );
    assert!(!mine.stdout.contains("waiting for pat"), "{mine:?}");
    Ok(())
}

// the name of the owner is not written in the program: another house, another owner.
#[test]
fn the_owner_is_the_one_of_the_house() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("zed", &["kim"])?;
    let id = for_owner(&sandbox, "kim", "home", "Ask the lamp question")?;
    let out = brief(&sandbox, "kim", &[])?;
    assert_eq!(
        section(&out, "waiting for zed:"),
        [format!("  {id} | Ask the lamp question | for zed")]
    );
    let owner = brief(&sandbox, "zed", &[])?;
    assert_eq!(
        section(&owner, "waiting for you:"),
        [format!("  {id} | Ask the lamp question | for you")]
    );
    Ok(())
}

// the whole house puts the drawer in front of each row, and what the owner waits for in the personal drawer never
// comes in, not even for an agent that may write there.
#[test]
fn the_whole_house_names_the_drawer_and_leaves_the_personal_one_out() -> TestResult {
    let (sandbox, _) = ready()?;
    let shed = for_owner(&sandbox, "bo", "app", "Wire the shed")?;
    for_owner(&sandbox, "kai", "personal", "Review the secret will")?;
    let out = brief(&sandbox, "kai", &["--all"])?;
    assert_eq!(
        section(&out, WAITING),
        [format!("  [app] {shed} | Wire the shed | for pat")]
    );
    assert!(!out.stdout.contains("secret will"), "{out:?}");
    let personal = brief(&sandbox, "kai", &["--drawer", "personal"])?;
    assert!(!personal.stdout.contains("secret will"), "{personal:?}");
    assert!(section(&personal, WAITING).is_empty(), "{personal:?}");
    Ok(())
}

/// Closes tasks of the owner in the ways the oks must tell apart; returns the four closed in a row, the one that had a
/// decision saved before, and the one of the other drawer.
fn closed_house(
    sandbox: &Sandbox,
) -> Result<(Vec<String>, String, String), Box<dyn std::error::Error>> {
    let mut done = Vec::new();
    for (title, closer, phrase) in [
        ("Approve the roof budget", "bo", "Fine, go on"),
        ("Sign the fence contract", "bo", "Sign it"),
        (
            "Choose the pump model",
            "ana",
            "The big pump\nsecret second line",
        ),
        ("Decide on solar panels", "bo", "Yes to panels"),
    ] {
        let id = for_owner(sandbox, "bo", "app", title)?;
        close_ok(sandbox, closer, &id, phrase)?;
        done.push(id);
    }
    let gate = for_owner(sandbox, "bo", "app", "Pick the gate colour")?;
    said(
        sandbox,
        "bo",
        0,
        &[
            "save",
            "--task",
            &gate,
            "--kind",
            "decision",
            "Prototype pick",
            "Green prototype",
        ],
    )?;
    close_ok(sandbox, "bo", &gate, "Green is fine")?;
    let dropped = for_owner(sandbox, "bo", "app", "Confirm the bank transfer")?;
    said(
        sandbox,
        "bo",
        0,
        &[
            "close",
            &dropped,
            "--abandoned",
            "--reason",
            "Not needed",
            "--ok",
            "No longer",
        ],
    )?;
    let audit = for_owner(sandbox, "bo", "home", "Authorise the audit")?;
    close_ok(sandbox, "bo", &audit, "Audit approved")?;
    let will = for_owner(sandbox, "kai", "personal", "Review the will draft")?;
    close_ok(sandbox, "kai", &will, "Will approved")?;
    if let Some(first) = done.first() {
        age_closing(sandbox, first, 2)?;
    }
    Ok((done, gate, audit))
}

// the ok of the owner of the last 24 hours: three at most, the newest closing first, with who closed and only the first
// line of the phrase, not a decision saved before; the abandoned, the old and the personal are left out.
#[test]
fn the_oks_of_the_last_day_come_with_who_closed_and_the_first_line_of_the_phrase() -> TestResult {
    let (sandbox, _) = ready()?;
    let (done, gate, audit) = closed_house(&sandbox)?;
    let header = "ok from the owner, last 24 hours:";
    let out = brief_help::brief_in(&sandbox, "ana", &sandbox.house().join("projects/app"), &[])?;
    assert_eq!(
        section(&out, header),
        [
            format!("  {gate} | Pick the gate colour | closed by bo | ok: Green is fine"),
            format!(
                "  {} | Decide on solar panels | closed by bo | ok: Yes to panels",
                done[3]
            ),
            format!(
                "  {} | Choose the pump model | closed by you | ok: The big pump",
                done[2]
            ),
            "  and 1 more | kioku list --closed".to_owned(),
        ],
        "{out:?}"
    );
    for hidden in [
        "secret second line",
        "Green prototype",
        "Prototype pick",
        "bank transfer",
        "will draft",
    ] {
        assert!(!out.stdout.contains(hidden), "{hidden}: {out:?}");
    }
    let mine = brief_help::brief_in(&sandbox, "bo", &sandbox.house().join("projects/app"), &[])?;
    assert!(
        section(&mine, header)[0].contains("closed by you"),
        "{mine:?}"
    );
    assert!(
        section(&mine, header)[2].contains("closed by ana"),
        "{mine:?}"
    );
    let all = brief(&sandbox, "kai", &["--all"])?;
    assert_eq!(ids(&all, header).len(), 3, "{all:?}");
    assert!(
        section(&all, header)[0].starts_with(&format!("  [home] {audit} |")),
        "{all:?}"
    );
    assert!(
        section(&all, header)[1].starts_with(&format!("  [app] {gate} |")),
        "{all:?}"
    );
    assert!(!all.stdout.contains("Will approved"), "{all:?}");
    let personal = brief(&sandbox, "kai", &["--drawer", "personal"])?;
    assert!(section(&personal, header).is_empty(), "{personal:?}");
    // when the day has passed, there is none left
    for id in done.iter().chain([&gate, &audit]) {
        age_closing(&sandbox, id, 2)?;
    }
    let later = brief(&sandbox, "ana", &["--all"])?;
    assert!(section(&later, header).is_empty(), "{later:?}");
    Ok(())
}
