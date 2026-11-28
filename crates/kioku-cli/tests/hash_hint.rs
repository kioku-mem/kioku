//! A number written with a leading hash in a terminal is lost together with the rest of the line, because the hash
//! starts a comment. Where the command then lacks a number, it says so and says how to write it; where it lacks
//! something else, or the number is there but wrong, it says nothing of the sort.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, TestResult};
use tasks::{ready, run, said};

/// Whether a text shows a command with a number that starts with the hash, like the one the hint warns about.
fn shows_hashed_command(text: &str) -> bool {
    text.lines().any(|line| {
        let Some((_, after)) = line.split_once("kioku ") else {
            return false;
        };
        let mut words = after.split(' ').skip(1);
        words.any(|word| {
            word.strip_prefix('#')
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        })
    })
}

fn hinted(out: &Out, example: &str) {
    assert_eq!(out.code, 2, "{out:?}");
    assert!(out.stderr.contains("comment"), "{out:?}");
    assert!(out.stderr.contains(example), "{out:?}");
    assert!(!shows_hashed_command(&out.stderr), "{out:?}");
    assert!(!out.stderr.contains("panicked"), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
}

// the commands that take a number as the first or second word: with it gone, the usage comes with the hint, and
// the line of `show` writes the command as it should be written.
#[test]
fn a_command_that_lost_its_number_says_the_hash_starts_a_comment() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], &str); 8] = [
        (&["show"], "kioku show 5"),
        (&["history"], "kioku history 5"),
        (&["adopt"], "kioku adopt 5"),
        (&["pin"], "kioku pin 5"),
        (&["link"], "kioku link 5 6"),
        (&["link", "1"], "kioku link 5 6"),
        (&["supersede"], "kioku supersede 5"),
        (&["supersede", "--reason", "why"], "kioku supersede 5"),
    ];
    for (args, example) in cases {
        let out = run(&sandbox, "ana", args)?;
        hinted(&out, example);
        assert!(out.stderr.contains("usage: kioku"), "{args:?} {out:?}");
    }
    Ok(())
}

// the options that carry the number of a memory: the proof of a closing, the memory a task comes from, and the
// memories that are merged.
#[test]
fn an_option_that_lost_its_number_says_the_hash_starts_a_comment() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], &str); 4] = [
        (
            &[
                "close",
                "home-aaaa",
                "--done",
                "--reason",
                "Finished",
                "--proof",
            ],
            "--proof 5",
        ),
        (
            &["open", "--why", "x", "A title", "--decision"],
            "--decision 5",
        ),
        (
            &["edit", "home-aaaa", "--reason", "x", "--decision"],
            "--decision 5",
        ),
        (&["supersede", "1", "--reason", "x", "--merge"], "--merge 5"),
    ];
    for (args, example) in cases {
        let out = run(&sandbox, "ana", args)?;
        hinted(&out, example);
        assert!(
            out.stderr.contains("missing argument"),
            "the usage line is kept: {out:?}"
        );
    }
    Ok(())
}

// where the number is not what is missing, the hint stays out: a search without words, a command without what it
// asks for, a command or an option that does not exist, a number that is there and wrong, and a pin with its number
// and no paper.
#[test]
fn the_hint_stays_out_where_it_does_not_fit() -> TestResult {
    let (sandbox, _) = ready()?;
    let cases: [(&[&str], i32); 9] = [
        (&["search"], 2),
        (&["open"], 2),
        (&["take"], 2),
        (&["jot"], 2),
        (&["frobnicate"], 2),
        (&["list", "--nonsense"], 2),
        (&["pin", "1"], 2),
        (&["show", "abc"], 2),
        (&["link", "1", "abc"], 2),
    ];
    for (args, code) in cases {
        let out = run(&sandbox, "ana", args)?;
        assert_eq!(out.code, code, "{args:?} {out:?}");
        assert!(!out.stderr.contains("comment"), "{args:?} {out:?}");
    }
    for args in [&["note"][..], &["edit"][..]] {
        let out = run(&sandbox, "ana", args)?;
        assert_eq!(out.code, 2, "{args:?} {out:?}");
        assert!(!out.stderr.contains("comment"), "{args:?} {out:?}");
    }
    Ok(())
}

// between quotes the number arrives whole and the command works, and nothing it says teaches the hashed form.
#[test]
fn a_quoted_number_works_and_no_message_teaches_the_hashed_form() -> TestResult {
    let (sandbox, _) = ready()?;
    let saved = said(
        &sandbox,
        "ana",
        0,
        &["save", "--kind", "lesson", "--", "First note", "alpha body"],
    )?;
    assert!(saved.stdout.starts_with("saved #1"), "{saved:?}");
    for args in [&["show", "#1"][..], &["history", "#1"][..]] {
        let out = said(&sandbox, "ana", 0, args)?;
        assert!(!shows_hashed_command(&out.stdout), "{out:?}");
    }
    let again = said(&sandbox, "ana", 1, &["adopt", "#1"])?;
    assert!(!shows_hashed_command(&again.stderr), "{again:?}");
    Ok(())
}
