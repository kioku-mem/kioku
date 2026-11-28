//! A step is a task that says when it is done. Once closed it is no use as a search result, but its work still shows
//! it: a live work lists its closed steps and a closed work folds them away until they are asked for.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use tasks::{open, opened_id, ready, said};

fn has_line(out: &Out, line: &str) -> bool {
    out.stdout.lines().any(|found| found == line)
}

fn step(
    sandbox: &Sandbox,
    parent: &str,
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = said(
        sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            parent,
            "--why",
            "xylophone step",
            "--done-when",
            "It is done",
            "--",
            title,
        ],
    )?;
    Ok(opened_id(&out))
}

fn drop_task(sandbox: &Sandbox, id: &str) -> TestResult {
    said(
        sandbox,
        "ana",
        0,
        &["close", id, "--abandoned", "--reason", "Not needed"],
    )?;
    Ok(())
}

// a closed step is not found by a search; its work, its open steps and a closed task that is not a step are.
#[test]
fn a_closed_step_is_not_found_by_a_search() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--why",
            "xylophone work",
            "--",
            "Restore the xylophone",
        ],
    )?;
    let work = opened_id(&work);
    let closed_step = step(&sandbox, &work, "Sand the bars")?;
    let open_step = step(&sandbox, &work, "Polish the pegs")?;
    let plain = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &work,
            "--why",
            "xylophone step",
            "--",
            "Fetch the mallet",
        ],
    )?;
    let plain = opened_id(&plain);
    drop_task(&sandbox, &closed_step)?;
    drop_task(&sandbox, &plain)?;
    let found = said(&sandbox, "ana", 0, &["search", "xylophone"])?;
    assert!(found.stdout.contains(&work), "{found:?}");
    assert!(found.stdout.contains(&open_step), "{found:?}");
    assert!(found.stdout.contains(&plain), "{found:?}");
    assert!(!found.stdout.contains(&closed_step), "{found:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &closed_step, "--reason", "Once more"],
    )?;
    let again = said(&sandbox, "ana", 0, &["search", "xylophone"])?;
    assert!(again.stdout.contains(&closed_step), "{again:?}");
    Ok(())
}

// a live work lists its live children and also its steps that were closed; a closed task that is not a step does not
// come out; the closed step is still shown on its own with its work.
#[test]
fn a_live_work_shows_its_closed_steps() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Restore the xylophone")?;
    let done = step(&sandbox, &work, "Sand the bars")?;
    let live = step(&sandbox, &work, "Polish the pegs")?;
    let plain = open(&sandbox, "ana", "Plain")?;
    drop_task(&sandbox, &done)?;
    let shown = said(&sandbox, "ana", 0, &["show", &work])?;
    assert!(
        has_line(&shown, &format!("child {done} | closed | Sand the bars")),
        "{shown:?}"
    );
    assert!(
        has_line(&shown, &format!("child {live} | open | Polish the pegs")),
        "{shown:?}"
    );
    assert!(!shown.stdout.contains(&plain), "{shown:?}");
    assert!(!shown.stdout.contains("closed step"), "{shown:?}");
    let own = said(&sandbox, "ana", 0, &["show", &done])?;
    assert!(own.stdout.contains("state: closed"), "{own:?}");
    assert!(own.stdout.contains(&format!("parent: {work}")), "{own:?}");
    Ok(())
}

// a closed work folds its closed steps and says how many there are and how to see them, in the singular too; with
// --all it lists them.
#[test]
fn a_closed_work_folds_its_steps() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Mend the bell")?;
    let ids = [
        step(&sandbox, &work, "Ring the clapper")?,
        step(&sandbox, &work, "Tighten the yoke")?,
        step(&sandbox, &work, "Oil the hinges")?,
    ];
    for id in &ids {
        drop_task(&sandbox, id)?;
    }
    drop_task(&sandbox, &work)?;
    let folded = said(&sandbox, "ana", 0, &["show", &work])?;
    assert!(
        has_line(
            &folded,
            &format!("3 closed steps (see them with: kioku show {work} --all)")
        ),
        "{folded:?}"
    );
    for id in &ids {
        assert!(!folded.stdout.contains(id), "{folded:?}");
    }
    let all = said(&sandbox, "ana", 0, &["show", &work, "--all"])?;
    for id in &ids {
        assert!(
            all.stdout.contains(&format!("child {id} | closed | ")),
            "{all:?}"
        );
    }
    assert!(!all.stdout.contains("closed steps"), "{all:?}");
    let single = open(&sandbox, "ana", "Mend the clock")?;
    let only = step(&sandbox, &single, "Wind it")?;
    drop_task(&sandbox, &only)?;
    drop_task(&sandbox, &single)?;
    let one = said(&sandbox, "ana", 0, &["show", &single])?;
    assert!(
        has_line(
            &one,
            &format!("1 closed step (see it with: kioku show {single} --all)")
        ),
        "{one:?}"
    );
    Ok(())
}

// a work with a dozen closed steps names ten and counts the rest.
#[test]
fn a_live_work_names_ten_closed_steps_and_counts_the_rest() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = open(&sandbox, "ana", "Tune the organ")?;
    for number in 0..12 {
        let id = step(&sandbox, &work, &format!("Pipe {number}"))?;
        drop_task(&sandbox, &id)?;
    }
    let shown = said(&sandbox, "ana", 0, &["show", &work])?;
    let named = shown
        .stdout
        .lines()
        .filter(|line| line.contains(" | closed | Pipe "))
        .count();
    assert_eq!(named, 10, "{shown:?}");
    assert!(has_line(&shown, "2 more closed steps"), "{shown:?}");
    Ok(())
}
