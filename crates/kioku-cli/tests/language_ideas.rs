//! The door of `kioku open` with the language of the house and the ideas: an idea and a task never stop each other,
//! however alike their words are, and two ideas that say the same in other forms of their words are the same idea.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ideas::idea;
use tasks::{count, open, opened_id, ready, run, said};

fn language(sandbox: &harness::Sandbox, value: &str) -> TestResult {
    let set = sandbox.kioku(&["admin", "language", value]).run()?;
    assert_eq!(set.code, 0, "{set:?}");
    Ok(())
}

fn open_task(
    sandbox: &harness::Sandbox,
    title: &str,
) -> Result<harness::Out, Box<dyn std::error::Error>> {
    run(sandbox, "ana", &["open", "--why", "Again", "--", title])
}

fn ideas_alive(sandbox: &harness::Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    count(
        sandbox,
        "SELECT count(*) FROM task WHERE idea = 1 AND state <> 'closed'",
    )
}

// an idea whose words are those of a live task, in other forms, is written down: the door of an idea looks only at
// ideas. The task stays as it was.
#[test]
fn an_idea_alike_to_a_live_task_is_written_without_a_stop() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let task = open(&sandbox, "ana", "Fix the printers")?;
    for text in ["Fixing a printer", "Fix the printers", "PRINTER, fixed"] {
        let out = said(&sandbox, "ana", 0, &["open", "--idea", text])?;
        assert!(opened_id(&out).len() > 3, "{out:?}");
        // the next one has the same words as the idea that was just written: closing it keeps the test to one idea
        let id = opened_id(&out);
        said(
            &sandbox,
            "ana",
            0,
            &["close", &id, "--abandoned", "--reason", "Next form"],
        )?;
    }
    assert_eq!(tasks::state(&sandbox, &task)?, "open -");
    Ok(())
}

// a task whose words are those of a live idea, in other forms, is opened with no stop and without `--new`.
#[test]
fn a_task_alike_to_a_live_idea_is_opened_without_a_stop() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let written = idea(&sandbox, "ana", "Fix the printers")?;
    let out = open_task(&sandbox, "Fixing a printer")?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!out.all().contains("alike"), "{out:?}");
    assert_eq!(ideas_alive(&sandbox)?, 1);
    assert_eq!(tasks::state(&sandbox, &written)?, "parked ana");
    Ok(())
}

// two ideas that say the same in other forms of their words are the same idea: the second is refused and names the
// first; a task that is alike to it does not change that.
#[test]
fn the_same_idea_in_other_forms_is_the_same_idea() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let first = idea(&sandbox, "ana", "Fix the printers")?;
    let task = open(&sandbox, "ana", "Mend the printers")?;
    let again = run(&sandbox, "ana", &["open", "--idea", "Fixing a printer"])?;
    assert_eq!(again.code, 1, "{again:?}");
    assert!(again.stderr.contains("same idea"), "{again:?}");
    assert!(again.stderr.contains(&first), "{again:?}");
    assert!(!again.stderr.contains(&task), "{again:?}");
    assert_eq!(ideas_alive(&sandbox)?, 1);
    Ok(())
}

// reopening an idea looks for its double among the ideas only, with the stems of the language: a closed idea does not
// come back while another idea with its words in other forms is alive, and a live task with those words does not
// stop it.
#[test]
fn reopening_an_idea_looks_for_its_double_among_the_ideas() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let old = idea(&sandbox, "ana", "Fix the printers")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &old, "--abandoned", "--reason", "Not now"],
    )?;
    let task = open(&sandbox, "ana", "Fixing a printer")?;
    let back = run(&sandbox, "ana", &["reopen", &old, "--reason", "Back"])?;
    assert_eq!(back.code, 0, "a live task does not stop an idea: {back:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["close", &old, "--abandoned", "--reason", "Again"],
    )?;
    let new = idea(&sandbox, "ana", "Fixing a printer")?;
    let refused = run(&sandbox, "ana", &["reopen", &old, "--reason", "Back"])?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert!(refused.stderr.contains(&new), "{refused:?}");
    assert!(!refused.stderr.contains(&task), "{refused:?}");
    Ok(())
}
