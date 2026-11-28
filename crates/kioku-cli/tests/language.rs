//! The language of the house is a setting that only the owner reads and changes. Changing it rewrites nothing that is
//! stored and leaves no event.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use tasks::{ready, run, said, text};

const LANGUAGE: &str = "SELECT value FROM meta WHERE key = 'language'";

/// Everything that is stored, apart from the setting: memories, tasks, events and the search indexes.
const STORED: &str = "SELECT (SELECT count(*) FROM memory) || '|' || (SELECT count(*) FROM task) || '|' || \
     (SELECT count(*) FROM event) || '|' || (SELECT count(*) FROM memory_fts) || '|' || \
     (SELECT count(*) FROM task_fts) || '|' || coalesce((SELECT group_concat(id || state || title || body, ';') FROM memory), '') || '|' || \
     coalesce((SELECT group_concat(id || state || title || why, ';') FROM task), '') || '|' || \
     coalesce((SELECT group_concat(id || action, ';') FROM event), '')";

fn owner(sandbox: &Sandbox, args: &[&str]) -> Result<harness::Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).run()
}

// a house is born with no language, and the owner reads it, with or without saying who is calling.
#[test]
fn a_new_house_says_none() -> TestResult {
    let (sandbox, _) = ready()?;
    assert_eq!(text(&sandbox, LANGUAGE)?, "none");
    let shown = owner(&sandbox, &["admin", "language"])?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert_eq!(shown.stdout, "language none\n");
    let named = run(&sandbox, "pat", &["admin", "language"])?;
    assert_eq!(named.code, 0, "{named:?}");
    assert_eq!(named.stdout, "language none\n");
    Ok(())
}

// the owner sets it, and the answer says what it was; setting the same value again is not an error.
#[test]
fn the_owner_sets_the_language_and_is_told_what_it_was() -> TestResult {
    let (sandbox, _) = ready()?;
    for (value, was) in [
        ("spanish", "none"),
        ("english", "spanish"),
        ("english", "english"),
        ("none", "english"),
    ] {
        let set = owner(&sandbox, &["admin", "language", value])?;
        assert_eq!(set.code, 0, "{set:?}");
        assert_eq!(set.stdout, format!("language {value} | was {was}\n"));
        assert_eq!(text(&sandbox, LANGUAGE)?, value);
        let shown = owner(&sandbox, &["admin", "language"])?;
        assert_eq!(shown.stdout, format!("language {value}\n"));
    }
    Ok(())
}

// only the three words, in lowercase, one at a time; the message names them and repeats what was typed, and the
// setting stays.
#[test]
fn a_value_the_program_does_not_know_is_a_badly_written_command() -> TestResult {
    let (sandbox, _) = ready()?;
    owner(&sandbox, &["admin", "language", "english"])?;
    for typed in ["klingon", "Spanish", "ENGLISH", "none ", "", "span1sh"] {
        let out = owner(&sandbox, &["admin", "language", typed])?;
        assert_eq!(out.code, 2, "{typed}: {out:?}");
        for word in ["spanish", "english", "none"] {
            assert!(out.stderr.contains(word), "{typed}: {out:?}");
        }
        assert!(out.stderr.contains(typed.trim()), "{typed}: {out:?}");
    }
    let two = owner(&sandbox, &["admin", "language", "spanish", "english"])?;
    assert_eq!(two.code, 2, "{two:?}");
    assert!(two.stderr.contains("spanish english"), "{two:?}");
    for word in ["spanish", "english", "none"] {
        assert!(two.stderr.contains(word), "{two:?}");
    }
    assert_eq!(text(&sandbox, LANGUAGE)?, "english");
    Ok(())
}

// reading and setting are for the owner: an agent, a worker and an agent tied to a drawer are refused with the word
// owner, and nothing changes.
#[test]
fn only_the_owner_reads_and_sets_the_language() -> TestResult {
    let (sandbox, _) = ready()?;
    let added = sandbox
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    for agent in ["ana", "wil", "tia", "kai"] {
        for args in [
            &["admin", "language", "spanish"][..],
            &["admin", "language"][..],
        ] {
            let out = run(&sandbox, agent, args)?;
            assert_eq!(out.code, 1, "{agent} {args:?}: {out:?}");
            assert!(out.stderr.contains("owner"), "{agent}: {out:?}");
            assert_eq!(out.stdout, "", "{agent}: {out:?}");
        }
    }
    assert_eq!(text(&sandbox, LANGUAGE)?, "none");
    Ok(())
}

// a value of the form of the setting that the program does not know, written by hand, is shown as it is, and the
// owner can set it back with the command.
#[test]
fn a_word_written_by_hand_is_shown_as_it_is() -> TestResult {
    let (sandbox, _) = ready()?;
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = 'klingon' WHERE key = 'language'")?;
    let shown = owner(&sandbox, &["admin", "language"])?;
    assert_eq!(shown.stdout, "language klingon\n", "{shown:?}");
    let set = owner(&sandbox, &["admin", "language", "spanish"])?;
    assert_eq!(set.stdout, "language spanish | was klingon\n", "{set:?}");
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = 'english' WHERE key = 'language'")?;
    let shown = owner(&sandbox, &["admin", "language"])?;
    assert_eq!(shown.stdout, "language english\n", "{shown:?}");
    Ok(())
}

// changing it rewrites no memory, no task, no event and no index, in either direction, and writes no event.
#[test]
fn changing_the_language_rewrites_nothing_that_is_stored() -> TestResult {
    let (sandbox, _) = ready()?;
    let opened = said(
        &sandbox,
        "ana",
        0,
        &["open", "--why", "Invoices go out", "Corrected invoices"],
    )?;
    let task = tasks::opened_id(&opened);
    said(
        &sandbox,
        "ana",
        0,
        &[
            "save",
            "--task",
            &task,
            "--kind",
            "lesson",
            "Corrected invoices go out",
            "Corrected invoices go out every month",
        ],
    )?;
    let before = text(&sandbox, STORED)?;
    for value in ["spanish", "english", "none", "english"] {
        let set = owner(&sandbox, &["admin", "language", value])?;
        assert_eq!(set.code, 0, "{set:?}");
        assert_eq!(text(&sandbox, STORED)?, before, "after {value}");
    }
    let events = text(
        &sandbox,
        "SELECT group_concat(DISTINCT action) FROM (SELECT action FROM event ORDER BY id)",
    )?;
    assert_eq!(events, "opened,saved");
    Ok(())
}
