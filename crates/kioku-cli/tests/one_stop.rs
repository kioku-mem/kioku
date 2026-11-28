//! A command that stops to ask is one thing in the program: the stop of closing a task and the stop of saving into a
//! task come out with the same exit status, the whole answer on the standard output, nothing on the error output and
//! no `kioku:` before the first line.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/saves.rs"]
mod saves;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, TestResult};
use tasks::{open, opened_id, ready, said};

fn shape(out: &Out) {
    assert_eq!(out.code, 4, "{out:?}");
    assert_eq!(out.stderr, "", "{out:?}");
    assert!(!out.stdout.is_empty(), "{out:?}");
    assert!(!out.stdout.starts_with("kioku:"), "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert!(!out.stdout.ends_with("\n\n"), "{out:?}");
}

// a save that the door stops and a close that asks about an older step of the work are told the same way.
#[test]
fn the_stop_of_saving_and_the_stop_of_closing_come_out_the_same_way() -> TestResult {
    let (sandbox, _) = ready()?;
    let work = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &["open", "--why", "x", "--", "Work"],
    )?);
    let mut kids = Vec::new();
    for title in ["Old step", "Closing step"] {
        kids.push(opened_id(&said(
            &sandbox,
            "ana",
            0,
            &["open", "--parent", &work, "--why", "x", "--", title],
        )?));
    }
    let (old, closer) = (
        kids.first().cloned().unwrap_or_default(),
        kids.get(1).cloned().unwrap_or_default(),
    );
    let kept = saves::saved(
        &sandbox,
        "ana",
        &closer,
        &[],
        "Keys",
        &format!("This answers {old} and nothing else"),
    )?;
    let closing = said(
        &sandbox,
        "ana",
        4,
        &[
            "close",
            &closer,
            "--done",
            "--proof",
            &kept.to_string(),
            "--reason",
            "Keys tuned",
        ],
    )?;
    shape(&closing);
    let task = open(&sandbox, "ana", "Send the invoices")?;
    saves::saved(
        &sandbox,
        "ana",
        &task,
        &[],
        "Corrected invoices go out",
        "Corrected invoices go out every month",
    )?;
    let saving = saves::save(
        &sandbox,
        "ana",
        &task,
        &[],
        "Corrected invoice goes out",
        "The corrected invoice goes out every month",
    )?;
    shape(&saving);
    Ok(())
}
