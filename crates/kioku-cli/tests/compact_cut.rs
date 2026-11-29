//! What comes back after a compact fits in the 10000 units that Claude Code lets through: a full set of notes with a
//! small ladder comes whole and with no notice; notes that do not fit are cut by whole lines from the end and told; a
//! ladder that does not fit by itself is cut by whole lines, the notes do not come in and both are told.

#[path = "support/compact.rs"]
mod compacts;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use compacts::{
    COMPACT, FIRST, HEADER_AGENT, LADDER_CUT, NOTES_CUT, compact_input, full_notes, hook, reply,
    said, step, units, words, work_on,
};
use harness::{Sandbox, TestResult};
use std::path::Path;
use tasks::ready;

const NOTES_CUT_PERSON: &str = "the notes of the session did not fit in what a hook can give and were cut after their last whole line";
const LADDER_CUT_PERSON: &str =
    "the ladder did not fit in what a hook can give and was cut after its last whole line";

/// The lines that `bo` gets from `ladder` and `session show` in `session`.
fn parts(
    sandbox: &Sandbox,
    app: &Path,
    session: &str,
) -> Result<(Vec<String>, Vec<String>), Box<dyn std::error::Error>> {
    let ladder = said(sandbox, "bo", session, app, &["ladder"])?;
    let notes = said(sandbox, "bo", session, app, &["session", "show"])?;
    let lines = |text: &str| {
        text.trim_end_matches('\n')
            .split('\n')
            .map(str::to_owned)
            .collect()
    };
    Ok((lines(&ladder.stdout), lines(&notes.stdout)))
}

/// The answer after a compact of `session` for `bo`, with the lines of its text.
fn answer_lines(
    sandbox: &Sandbox,
    app: &Path,
    session: &str,
) -> Result<(Vec<String>, Option<String>), Box<dyn std::error::Error>> {
    let input = compact_input(app, session, "compact");
    let out = hook(
        sandbox,
        &COMPACT,
        Some("bo"),
        None,
        &sandbox.house(),
        input.as_bytes(),
    )?;
    let answer = reply(&out)?;
    let text = answer.context.ok_or("a context")?;
    assert!(units(&text) <= 10_000, "{}", units(&text));
    Ok((
        text.split('\n').map(str::to_owned).collect(),
        answer.message,
    ))
}

/// A task with `steps` steps under it, in `session`.
fn big_ladder(
    sandbox: &Sandbox,
    app: &Path,
    session: &str,
    steps: u64,
    sizes: (usize, usize),
) -> TestResult {
    let root = work_on(sandbox, "bo", session, app, &words(5_000, 36))?;
    for index in 0..steps {
        step(
            sandbox,
            "bo",
            session,
            &root,
            index.saturating_add(100),
            sizes,
        )?;
    }
    Ok(())
}

// a small ladder and eight full notes come whole, with no notice and no message.
#[test]
fn a_full_set_of_notes_with_a_small_ladder_comes_whole() -> TestResult {
    let (sandbox, app) = ready()?;
    work_on(&sandbox, "bo", "sc", &app, "Mend the gate")?;
    full_notes(&sandbox, "bo", "sc", 30)?;
    let (ladder, notes) = parts(&sandbox, &app, "sc")?;
    assert_eq!(notes.len(), 9);
    let (lines, message) = answer_lines(&sandbox, &app, "sc")?;
    let mut want = vec![FIRST.to_owned()];
    want.extend(ladder);
    want.push(String::new());
    want.push(HEADER_AGENT.to_owned());
    want.extend(notes);
    assert_eq!(lines, want);
    assert!(message.is_none());
    Ok(())
}

// a ladder that fits and notes that do not: the notes are cut from the end by whole lines, as many as fit, and told to
// the model (last line) and to the person.
#[test]
fn notes_that_do_not_fit_are_cut_by_whole_lines() -> TestResult {
    let (sandbox, app) = ready()?;
    big_ladder(&sandbox, &app, "sa", 62, (105, 40))?;
    full_notes(&sandbox, "bo", "sa", 300)?;
    let (ladder, notes) = parts(&sandbox, &app, "sa")?;
    let ladder_units: usize = ladder.iter().map(|line| units(line)).sum();
    assert!(ladder_units < 9_000, "{ladder_units}");
    let (lines, message) = answer_lines(&sandbox, &app, "sa")?;
    assert_eq!(lines.first().map(String::as_str), Some(FIRST));
    assert_eq!(lines.get(1..=ladder.len()), Some(ladder.as_slice()));
    let header_at = ladder.len().saturating_add(2);
    assert_eq!(
        lines.get(header_at.saturating_sub(1)).map(String::as_str),
        Some("")
    );
    assert_eq!(lines.get(header_at).map(String::as_str), Some(HEADER_AGENT));
    assert_eq!(lines.last().map(String::as_str), Some(NOTES_CUT));
    let kept = lines.len().saturating_sub(header_at).saturating_sub(2);
    assert!((2..notes.len()).contains(&kept), "{kept}");
    let from = header_at.saturating_add(1);
    assert_eq!(
        lines.get(from..from.saturating_add(kept)),
        notes.get(..kept)
    );
    let whole = lines.join("\n");
    let next = notes.get(kept).ok_or("a next line")?;
    assert!(
        units(&whole).saturating_add(1).saturating_add(units(next)) > 10_000,
        "cut before its time"
    );
    assert_eq!(message, Some(format!("Kioku: {NOTES_CUT_PERSON}")));
    Ok(())
}

// a ladder that does not fit by itself: cut by whole lines with the two notices, no notes, and the person is told of both.
#[test]
fn a_ladder_that_does_not_fit_is_cut_and_the_notes_do_not_come_in() -> TestResult {
    let (sandbox, app) = ready()?;
    big_ladder(&sandbox, &app, "sb", 62, (160, 40))?;
    full_notes(&sandbox, "bo", "sb", 600)?;
    let (ladder, _) = parts(&sandbox, &app, "sb")?;
    let total: usize = ladder
        .iter()
        .map(|line| units(line).saturating_add(1))
        .sum();
    assert!(total > 10_000, "{total}");
    let (lines, message) = answer_lines(&sandbox, &app, "sb")?;
    let count = lines.len();
    assert_eq!(
        lines.get(count.saturating_sub(2)).map(String::as_str),
        Some(LADDER_CUT)
    );
    assert_eq!(
        lines.get(count.saturating_sub(1)).map(String::as_str),
        Some(NOTES_CUT)
    );
    let kept = count.saturating_sub(3);
    assert!(kept >= 1 && kept < ladder.len(), "{kept}");
    assert_eq!(lines.get(1..=kept), ladder.get(..kept));
    assert!(
        !lines
            .iter()
            .any(|line| line == HEADER_AGENT || line.starts_with("- key-"))
    );
    let next = ladder.get(kept).ok_or("a next line")?;
    assert!(
        units(&lines.join("\n"))
            .saturating_add(1)
            .saturating_add(units(next))
            > 10_000,
        "cut before its time"
    );
    assert_eq!(
        message,
        Some(format!("Kioku: {LADDER_CUT_PERSON}; {NOTES_CUT_PERSON}"))
    );
    Ok(())
}

// a ladder that does not fit and notes that are empty: only the ladder is told.
#[test]
fn a_ladder_that_does_not_fit_with_no_notes_only_tells_of_the_ladder() -> TestResult {
    let (sandbox, app) = ready()?;
    big_ladder(&sandbox, &app, "sj", 62, (160, 40))?;
    let (_, message) = answer_lines(&sandbox, &app, "sj")?;
    assert_eq!(message, Some(format!("Kioku: {LADDER_CUT_PERSON}")));
    let (lines, _) = answer_lines(&sandbox, &app, "sj")?;
    assert_eq!(lines.last().map(String::as_str), Some(LADDER_CUT));
    assert!(!lines.iter().any(|line| line == NOTES_CUT));
    Ok(())
}
