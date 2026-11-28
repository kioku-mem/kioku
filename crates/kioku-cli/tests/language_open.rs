//! The door of `kioku open` with the language of the house: a word is its stem and the empty words do not count, so
//! the same task in other forms of its words is the same task, and alike tasks are counted by stems. Without a language
//! the door compares whole words, as it always did. Reopening a task and editing a title use the same door.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult, fixture};
use tasks::{count, open, ready, run, said};

fn language(sandbox: &Sandbox, value: &str) -> TestResult {
    let set = sandbox.kioku(&["admin", "language", value]).run()?;
    assert_eq!(set.code, 0, "{set:?}");
    Ok(())
}

fn open_with(
    sandbox: &Sandbox,
    flags: &[&str],
    title: &str,
) -> Result<Out, Box<dyn std::error::Error>> {
    let mut args = vec!["open"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--why", "Again", "--", title]);
    run(sandbox, "ana", &args)
}

fn tasks_in(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    count(sandbox, "SELECT count(*) FROM task")
}

// with English, other forms of the same words are the same task: it is not opened, not even with --new, and the
// refusal names the task that is alive and how to take it.
#[test]
fn other_forms_of_the_same_words_are_the_same_task() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let id = open(&sandbox, "ana", "Fix the printers")?;
    for title in ["Fixing a printer", "PRINTER, fixed", "the printers fix"] {
        for flags in [&[][..], &["--new"][..]] {
            let out = open_with(&sandbox, flags, title)?;
            assert_eq!(out.code, 1, "{title}: {out:?}");
            assert!(
                out.stderr.contains(&format!("already alive: {id}")),
                "{title}: {out:?}"
            );
            assert!(
                out.stderr.contains(&format!("kioku take {id}")),
                "{title}: {out:?}"
            );
            assert!(!out.all().contains("--new"), "{title}: {out:?}");
        }
    }
    assert_eq!(tasks_in(&sandbox)?, 1);
    Ok(())
}

// without a language, the same pairs are other tasks, as they were: only the same whole words are the same task.
#[test]
fn without_a_language_the_forms_are_other_tasks() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Fix the printers")?;
    let other = open_with(&sandbox, &["--new"], "Fixing a printer")?;
    assert_eq!(other.code, 0, "{other:?}");
    let same = open_with(&sandbox, &["--new"], "the PRINTERS fix")?;
    assert_eq!(same.code, 1, "{same:?}");
    assert!(
        same.stderr.contains(&format!("already alive: {id}")),
        "{same:?}"
    );
    // the empty words count when there is no language
    let with_empty = open_with(&sandbox, &[], "Fix printers")?;
    assert_eq!(with_empty.code, 1, "{with_empty:?}");
    assert!(with_empty.stderr.contains("alike"), "{with_empty:?}");
    Ok(())
}

// alike is counted by stems: more than half of the words of the shorter title; --new opens it.
#[test]
fn alike_tasks_are_counted_by_stems() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let id = open(&sandbox, "ana", "Fix the printers")?;
    let alike = open_with(&sandbox, &[], "Fixing the old printer")?;
    assert_eq!(alike.code, 1, "{alike:?}");
    assert!(alike.stderr.contains("alike tasks are alive"), "{alike:?}");
    assert!(alike.stderr.contains(&format!("{id} | open")), "{alike:?}");
    assert!(!alike.all().contains("the same"), "{alike:?}");
    let forced = open_with(&sandbox, &["--new"], "Fixing the old printer")?;
    assert_eq!(forced.code, 0, "{forced:?}");
    // half of the words is not enough
    let half = open_with(&sandbox, &[], "Fixing the roof")?;
    assert_eq!(half.code, 0, "{half:?}");
    // what is not alike opens without asking
    let apart = open_with(&sandbox, &[], "Water the ferns")?;
    assert_eq!(apart.code, 0, "{apart:?}");
    assert_eq!(tasks_in(&sandbox)?, 4);
    Ok(())
}

// a title with only empty words has no words: it is the same only as the same text without capitals or extra spaces,
// and it is not alike to anything.
#[test]
fn a_title_of_empty_words_is_the_same_only_as_its_own_text() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let id = open(&sandbox, "ana", "The of")?;
    let same = open_with(&sandbox, &["--new"], "the    OF")?;
    assert_eq!(same.code, 1, "{same:?}");
    assert!(
        same.stderr.contains(&format!("already alive: {id}")),
        "{same:?}"
    );
    let other = open_with(&sandbox, &[], "Of the")?;
    assert_eq!(other.code, 0, "{other:?}");
    let with_words = open_with(&sandbox, &[], "The printer of the house")?;
    assert_eq!(with_words.code, 0, "{with_words:?}");
    Ok(())
}

// the place in the tree still decides what is the same: two children of different parents are alike and not the
// same, even when their words are the same stems.
#[test]
fn children_of_different_parents_are_alike_and_not_the_same() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let first = open(&sandbox, "ana", "Paint the fence")?;
    let second = open(&sandbox, "ana", "Varnish the door")?;
    let child = open_with(&sandbox, &["--parent", &first], "Buying the toners")?;
    assert_eq!(child.code, 0, "{child:?}");
    let clash = open_with(&sandbox, &["--parent", &first, "--new"], "Buy a toner")?;
    assert_eq!(clash.code, 1, "{clash:?}");
    assert!(clash.stderr.contains("already alive"), "{clash:?}");
    let elsewhere = open_with(&sandbox, &["--parent", &second], "Buy a toner")?;
    assert_eq!(elsewhere.code, 1, "{elsewhere:?}");
    assert!(elsewhere.stderr.contains("alike tasks"), "{elsewhere:?}");
    assert!(!elsewhere.all().contains("the same"), "{elsewhere:?}");
    let forced = open_with(&sandbox, &["--parent", &second, "--new"], "Buy a toner")?;
    assert_eq!(forced.code, 0, "{forced:?}");
    Ok(())
}

// a task that is closed does not count, and reopening one does not bring back a double of other forms.
#[test]
fn reopening_does_not_bring_back_a_double_in_other_forms() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let old = open(&sandbox, "ana", "Fix the printers")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &old, "--abandoned", "--reason", "Done elsewhere"],
    )?;
    let again = open_with(&sandbox, &[], "Fixing a printer")?;
    assert_eq!(again.code, 0, "{again:?}");
    let new = tasks::opened_id(&again);
    let reopen = run(&sandbox, "ana", &["reopen", &old, "--reason", "Back"])?;
    assert_eq!(reopen.code, 1, "{reopen:?}");
    assert!(
        reopen.stderr.contains(&format!("already alive: {new}")),
        "{reopen:?}"
    );
    assert_eq!(tasks::state(&sandbox, &old)?, "closed ana");
    Ok(())
}

// editing the title to other forms of the words of a live task is refused, like opening it.
#[test]
fn editing_a_title_into_a_double_in_other_forms_is_refused() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "english")?;
    let printers = open(&sandbox, "ana", "Fix the printers")?;
    let roof = open(&sandbox, "ana", "Mend the roof")?;
    let before = tasks::wording(&sandbox)?;
    let edit = run(
        &sandbox,
        "ana",
        &[
            "edit",
            &roof,
            "--title",
            "Fixing a printer",
            "--reason",
            "Wrong words",
        ],
    )?;
    assert_eq!(edit.code, 1, "{edit:?}");
    assert!(
        edit.stderr.contains(&format!("already alive: {printers}")),
        "{edit:?}"
    );
    assert_eq!(tasks::wording(&sandbox)?, before);
    // without a language the same edit goes through
    language(&sandbox, "none")?;
    let allowed = run(
        &sandbox,
        "ana",
        &[
            "edit",
            &roof,
            "--title",
            "Fixing a printer",
            "--reason",
            "Other words",
        ],
    )?;
    assert_eq!(allowed.code, 0, "{allowed:?}");
    Ok(())
}

// the setting is read at the moment of each command, so changing it changes what the door says at once.
#[test]
fn changing_the_language_changes_the_door_at_once() -> TestResult {
    let (sandbox, _) = ready()?;
    open(&sandbox, "ana", "Fix the printers")?;
    let none = open_with(&sandbox, &["--new"], "Fixing a printer")?;
    assert_eq!(none.code, 0, "{none:?}");
    language(&sandbox, "english")?;
    let english = open_with(&sandbox, &["--new"], "Printer fixed")?;
    assert_eq!(english.code, 1, "{english:?}");
    language(&sandbox, "none")?;
    let back = open_with(&sandbox, &["--new"], "Printer fixed")?;
    assert_eq!(back.code, 0, "{back:?}");
    Ok(())
}

// a well-formed word that the program does not know, put there by hand, is never guessed: the door refuses, says how to
// set the language, and writes nothing.
#[test]
fn a_language_the_program_does_not_know_stops_the_door() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Fix the printers")?;
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = 'klingon' WHERE key = 'language'")?;
    let events = count(&sandbox, "SELECT count(*) FROM event")?;
    let opened = open_with(&sandbox, &[], "Water the ferns")?;
    assert_eq!(opened.code, 1, "{opened:?}");
    assert!(opened.stderr.contains("kioku admin language"), "{opened:?}");
    assert!(opened.stderr.contains("klingon"), "{opened:?}");
    let forced = open_with(&sandbox, &["--new"], "Water the ferns")?;
    assert_eq!(forced.code, 1, "{forced:?}");
    assert_eq!(tasks_in(&sandbox)?, 1);
    assert_eq!(count(&sandbox, "SELECT count(*) FROM event")?, events);
    let close = run(
        &sandbox,
        "ana",
        &["close", &id, "--abandoned", "--reason", "Not needed"],
    )?;
    assert_eq!(close.code, 0, "{close:?}");
    let reopen = run(&sandbox, "ana", &["reopen", &id, "--reason", "Needed"])?;
    assert_eq!(reopen.code, 1, "{reopen:?}");
    assert!(reopen.stderr.contains("kioku admin language"), "{reopen:?}");
    assert_eq!(tasks::state(&sandbox, &id)?, "closed ana");
    language(&sandbox, "english")?;
    let fixed = open_with(&sandbox, &[], "Water the ferns")?;
    assert_eq!(fixed.code, 0, "{fixed:?}");
    Ok(())
}

// pairs of titles in Spanish, with what the stems of the language say: the same task or another one.
#[test]
fn spanish_titles_are_compared_by_their_stems() -> TestResult {
    let (sandbox, _) = ready()?;
    language(&sandbox, "spanish")?;
    let pairs = fixture("spanish_pairs.tsv")?;
    assert!(pairs.lines().count() >= 6);
    for line in pairs.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let [first, second, verdict] = parts[..] else {
            panic!("a row with three columns is needed: {line}");
        };
        let opened = open_with(&sandbox, &["--new"], first)?;
        assert_eq!(opened.code, 0, "{first}: {opened:?}");
        let id = tasks::opened_id(&opened);
        let again = open_with(&sandbox, &["--new"], second)?;
        match verdict {
            "same" => {
                assert_eq!(again.code, 1, "{line}: {again:?}");
                assert!(
                    again.stderr.contains(&format!("already alive: {id}")),
                    "{line}: {again:?}"
                );
            }
            _ => assert_eq!(again.code, 0, "{line}: {again:?}"),
        }
    }
    Ok(())
}
