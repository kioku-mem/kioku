//! Pinning a memory to the paper where its rule lives, from the terminal: what it answers, what it writes and what
//! it takes as a paper.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/pins.rs"]
mod pins;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use pins::{pinned, refused_pin, save};
use tasks::{count, ready, said, text};

// pinning says in its first line where the rule lives, writes the pin and its event, and pinning again changes the
// paper and says which one it was.
#[test]
fn pinning_says_where_the_rule_lives_and_changing_it_says_the_old_paper() -> TestResult {
    let (sandbox, _) = ready()?;
    let hinges = save(&sandbox, "ana", "Hinges")?;
    let n = hinges.to_string();
    let first = said(&sandbox, "ana", 0, &["pin", &n, "docs/gate.md"])?;
    assert_eq!(
        first.stdout,
        format!("pinned #{n} | lives in docs/gate.md\n")
    );
    assert_eq!(pinned(&sandbox)?, format!("1 2 {n}~docs/gate.md~ana"));
    let second = said(&sandbox, "ana", 0, &["pin", &n, "docs/gate-v2.md"])?;
    assert_eq!(
        second.stdout,
        format!("pinned #{n} | lives in docs/gate-v2.md | was docs/gate.md\n")
    );
    assert_eq!(
        count(&sandbox, "SELECT count(*) FROM pin")?,
        2,
        "pinning twice leaves two rows"
    );
    let events = text(
        &sandbox,
        "SELECT group_concat(agent || ':' || detail, ';') FROM (SELECT * FROM event WHERE action = 'pinned' ORDER BY id)",
    )?;
    assert_eq!(events, "ana:docs/gate.md;ana:docs/gate-v2.md");
    Ok(())
}

// pinning to the paper where the memory lives already is refused and writes nothing; going back to an older paper
// is a change.
#[test]
fn the_same_paper_is_refused_and_an_older_one_is_a_change() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = save(&sandbox, "ana", "Hinges")?.to_string();
    said(&sandbox, "ana", 0, &["pin", &n, "docs/a.md"])?;
    let said_so = refused_pin(&sandbox, "ana", 1, &["pin", &n, "docs/a.md"])?;
    assert!(said_so.contains("already"), "{said_so}");
    said(&sandbox, "ana", 0, &["pin", &n, "docs/b.md"])?;
    let back = said(&sandbox, "ana", 0, &["pin", &n, "docs/a.md"])?;
    assert!(back.stdout.ends_with("| was docs/b.md\n"), "{back:?}");
    Ok(())
}

// the paper is one argument with spaces if need be, and up to 200 letters counted as letters, not as bytes.
#[test]
fn a_paper_may_have_spaces_and_two_hundred_letters() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = save(&sandbox, "ana", "Hinges")?.to_string();
    let spaced = said(&sandbox, "ana", 0, &["pin", &n, "docs/my gate.md"])?;
    assert_eq!(
        spaced.stdout,
        format!("pinned #{n} | lives in docs/my gate.md\n")
    );
    let long = "\u{f1}".repeat(200);
    let out = said(&sandbox, "ana", 0, &["pin", &n, &long])?;
    assert_eq!(
        out.stdout,
        format!("pinned #{n} | lives in {long} | was docs/my gate.md\n")
    );
    Ok(())
}

// a paper that is blank, has a line break or has more than 200 letters is a command badly written, says what was
// expected and writes nothing.
#[test]
fn a_paper_that_is_not_one_line_of_up_to_two_hundred_letters_is_a_usage_error() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = save(&sandbox, "ana", "Hinges")?.to_string();
    let too_long = "a".repeat(201);
    let accents = "\u{f1}".repeat(201);
    for paper in [
        "",
        "   ",
        "docs/a.md\ndocs/b.md",
        "docs/a.md\r",
        too_long.as_str(),
        accents.as_str(),
    ] {
        let said_so = refused_pin(&sandbox, "ana", 2, &["pin", &n, paper])?;
        assert!(
            said_so.contains("one line") && said_so.contains("200"),
            "{paper:?}: {said_so}"
        );
    }
    Ok(())
}

// the command needs exactly a number and a paper, and the number has to be a number.
#[test]
fn a_command_badly_written_is_a_usage_error_that_names_the_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let n = save(&sandbox, "ana", "Hinges")?.to_string();
    for args in [
        vec!["pin"],
        vec!["pin", n.as_str()],
        vec!["pin", n.as_str(), "docs/a.md", "docs/b.md"],
    ] {
        let said_so = refused_pin(&sandbox, "ana", 2, &args)?;
        assert!(said_so.contains("kioku pin"), "{args:?}: {said_so}");
    }
    refused_pin(&sandbox, "ana", 2, &["pin", "abc", "docs/a.md"])?;
    refused_pin(
        &sandbox,
        "ana",
        2,
        &["pin", "--bogus", n.as_str(), "docs/a.md"],
    )?;
    Ok(())
}
