//! Closing a task from the terminal: the proof by its form, the one-line answer, who closes, and the children.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use tasks::{home_commit, open, open_child, ready, run, said, snapshot, state, take, text};

fn row(
    sandbox: &harness::Sandbox,
    id: &str,
    columns: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT {columns} FROM task WHERE id = '{id}'"),
    )
}

// closing says how it ends and why; as done it needs its proof; the usage errors name what is missing.
#[test]
fn closing_asks_for_its_result_its_reason_and_its_proof() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Fix the printer")?;
    take(&sandbox, "ana", &id)?;
    let out = said(
        &sandbox,
        "ana",
        2,
        &["close", &id, "--done", "--reason", "No proof given"],
    )?;
    assert!(out.stderr.contains("--proof"), "{out:?}");
    let out = said(
        &sandbox,
        "ana",
        2,
        &["close", &id, "--done", "--proof", "abc1234"],
    )?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    said(&sandbox, "ana", 2, &["close", &id, "--reason", "Neither"])?;
    said(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &id,
            "--done",
            "--abandoned",
            "--proof",
            "abc1234",
            "--reason",
            "Both",
        ],
    )?;
    assert_eq!(state(&sandbox, &id)?, "active ana");
    Ok(())
}

// the proof is read by its form and kept classified: a hash is a commit, a number a memory that the closer can
// see, a file that exists a path made absolute; anything else is refused and the task stays as it was.
#[test]
fn a_proof_is_read_by_its_form() -> TestResult {
    let (sandbox, _) = ready()?;
    let commit = home_commit(&sandbox)?;
    let id = open(&sandbox, "ana", "Fix the printer")?;
    take(&sandbox, "ana", &id)?;
    let folder = sandbox.root().join("papers");
    std::fs::create_dir_all(&folder)?;
    let existing = folder.join("proof.txt");
    std::fs::write(&existing, "x")?;
    for bad in ["it works, trust me", "abc12", "nothing-here.txt", ".", "/"] {
        let out = run(
            &sandbox,
            "ana",
            &[
                "close",
                &id,
                "--done",
                "--proof",
                bad,
                "--reason",
                "A bad proof",
            ],
        )?;
        assert!(out.code == 1 || out.code == 2, "{bad}: {out:?}");
        assert!(out.stderr.contains("proof"), "{bad}: {out:?}");
        assert_eq!(state(&sandbox, &id)?, "active ana");
    }
    let unseen = said(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            "999",
            "--reason",
            "Not a memory",
        ],
    )?;
    assert!(unseen.stderr.contains("commit"), "{unseen:?}");
    said(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            "1234567890123456789",
            "--reason",
            "Too many",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            &commit,
            "--reason",
            "The printer prints again",
        ],
    )?;
    assert_eq!(
        row(
            &sandbox,
            &id,
            "state || '|' || result || '|' || holder || '|' || proof || '|' || close_reason"
        )?,
        format!("closed|done|ana|commit {commit}|The printer prints again")
    );
    Ok(())
}

// a number the closer can see is a memory, with or without the hash sign, and a file that exists is a path made
// absolute from where the command runs.
#[test]
fn memories_and_files_are_proofs() -> TestResult {
    let (sandbox, _) = ready()?;
    let folder = sandbox.root().join("papers");
    std::fs::create_dir_all(&folder)?;
    let existing = folder.join("proof.txt");
    std::fs::write(&existing, "x")?;
    sandbox.save("ana", "lesson", "The driver", "The vendor driver fixes it")?;
    let second = open(&sandbox, "ana", "Sharpen knives")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &second,
            "--done",
            "--proof",
            "#1",
            "--reason",
            "Written down",
        ],
    )?;
    assert_eq!(row(&sandbox, &second, "proof")?, "memory #1");
    let third = open(&sandbox, "ana", "Polish boots")?;
    let by_path = sandbox
        .kioku(&[
            "close",
            &third,
            "--done",
            "--proof",
            "proof.txt",
            "--reason",
            "It is in the file",
        ])
        .agent("ana")
        .dir(&folder)
        .run()?;
    assert_eq!(by_path.code, 0, "{by_path:?}");
    let expected = existing.display().to_string();
    let expected = expected.strip_prefix(r"\\?\").unwrap_or(&expected);
    assert_eq!(row(&sandbox, &third, "proof")?, format!("path {expected}"));
    Ok(())
}

// the answer of a closing is one line that does not repeat the reason; abandoning asks for no proof and keeps the
// one it is given; a task that nobody holds is closed by anyone, in their name; a closed task is not closed again.
#[test]
fn closing_answers_one_line_and_says_who_closed() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "Water ferns")?;
    let out = said(
        &sandbox,
        "bo",
        0,
        &["close", &id, "--abandoned", "--reason", "Not needed"],
    )?;
    assert_eq!(out.stdout, format!("closed {id} (abandoned)\n"));
    assert_eq!(
        row(
            &sandbox,
            &id,
            "state || '|' || holder || '|' || coalesce(proof, '-')"
        )?,
        "closed|bo|-"
    );
    let again = said(
        &sandbox,
        "bo",
        1,
        &["close", &id, "--abandoned", "--reason", "Again"],
    )?;
    assert!(
        again.stderr.contains("closed") && again.stderr.contains("kioku reopen"),
        "{again:?}"
    );
    let kept = open(&sandbox, "ana", "Stack crates")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &kept,
            "--abandoned",
            "--proof",
            "abc1234",
            "--reason",
            "Replaced",
        ],
    )?;
    assert_eq!(row(&sandbox, &kept, "proof")?, "commit abc1234");
    Ok(())
}

// a task with live children is not closed, done or abandoned, until it says what happens to them; the two ways go
// only with abandoned and one at a time.
#[test]
fn a_parent_does_not_leave_children_hanging() -> TestResult {
    let (sandbox, _) = ready()?;
    let commit = home_commit(&sandbox)?;
    let mother = open(&sandbox, "ana", "Orchard plan")?;
    let first = open_child(&sandbox, "ana", &mother, "Prune trees")?;
    let second = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &mother,
            "--debt",
            "--why",
            "x",
            "Order mulch",
        ],
    )?;
    let second = second
        .stdout
        .split(' ')
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    take(&sandbox, "ana", &mother)?;
    let before = snapshot(&sandbox)?;
    for args in [
        vec![
            "close",
            mother.as_str(),
            "--done",
            "--proof",
            commit.as_str(),
            "--reason",
            "x",
        ],
        vec!["close", mother.as_str(), "--abandoned", "--reason", "x"],
    ] {
        let out = said(&sandbox, "ana", 1, &args)?;
        for needle in [
            first.as_str(),
            second.as_str(),
            "--close-children",
            "--children-to",
        ] {
            assert!(out.stderr.contains(needle), "{needle}: {out:?}");
        }
    }
    said(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &mother,
            "--done",
            "--proof",
            "abc1234",
            "--reason",
            "x",
            "--close-children",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &mother,
            "--done",
            "--proof",
            "abc1234",
            "--reason",
            "x",
            "--children-to",
            &first,
        ],
    )?;
    said(
        &sandbox,
        "ana",
        2,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "x",
            "--close-children",
            "--children-to",
            &first,
        ],
    )?;
    assert_eq!(snapshot(&sandbox)?, before);
    Ok(())
}

// --close-children closes every live descendant as abandoned, the reason of each names the parent and the reason
// of the parent keeps what was written and names them; if another agent holds one, nothing is touched.
#[test]
fn closing_the_children_is_all_or_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, "ana", "Orchard plan")?;
    let first = open_child(&sandbox, "ana", &mother, "Prune trees")?;
    let second = open_child(&sandbox, "ana", &mother, "Order mulch")?;
    let deep = open_child(&sandbox, "ana", &second, "Buy shears")?;
    take(&sandbox, "bo", &first)?;
    let before = snapshot(&sandbox)?;
    let held = said(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "Dropped",
            "--close-children",
        ],
    )?;
    assert!(held.stderr.contains("bo"), "{held:?}");
    assert_eq!(snapshot(&sandbox)?, before);
    said(&sandbox, "bo", 0, &["park", &first, "--note", "Still mine"])?;
    said(
        &sandbox,
        "ana",
        1,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "Dropped",
            "--close-children",
        ],
    )?;
    said(
        &sandbox,
        "bo",
        0,
        &["close", &first, "--abandoned", "--reason", "Given up"],
    )?;
    let third = open_child(&sandbox, "ana", &mother, "Hire pickers")?;
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &mother,
            "--abandoned",
            "--reason",
            "The plan was dropped",
            "--close-children",
        ],
    )?;
    assert!(
        out.stdout
            .starts_with(&format!("closed {mother} (abandoned)\n")),
        "{out:?}"
    );
    for id in [&second, &third, &deep] {
        assert_eq!(
            row(&sandbox, id, "state || ' ' || result")?,
            "closed abandoned"
        );
        assert!(row(&sandbox, id, "close_reason")?.contains(&mother));
    }
    let why = row(&sandbox, &mother, "close_reason")?;
    assert!(
        why.contains("The plan was dropped") && why.contains(&second) && why.contains(&third),
        "{why}"
    );
    Ok(())
}

// --children-to passes the live children to another live task of the same drawer; a place that does not exist, is
// closed, is the task itself or is inside it is refused and nothing moves; the children keep their state and
// their debt, and their history says from where, to where and why.
#[test]
fn the_children_go_to_another_parent() -> TestResult {
    let (sandbox, _) = ready()?;
    let old = open(&sandbox, "ana", "Cellar rebuild")?;
    let first = open_child(&sandbox, "ana", &old, "Pour concrete")?;
    let debt = said(
        &sandbox,
        "ana",
        0,
        &[
            "open",
            "--parent",
            &old,
            "--debt",
            "--why",
            "x",
            "Seal walls",
        ],
    )?;
    let debt = debt.stdout.split(' ').nth(1).unwrap_or_default().to_owned();
    let barn = open(&sandbox, "ana", "Barn repair")?;
    let shed = open(&sandbox, "ana", "Shed demolition")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &shed, "--abandoned", "--reason", "Closed"],
    )?;
    let before = snapshot(&sandbox)?;
    for place in ["home-zzzz", shed.as_str(), old.as_str(), first.as_str()] {
        said(
            &sandbox,
            "ana",
            1,
            &[
                "close",
                &old,
                "--abandoned",
                "--reason",
                "To a bad place",
                "--children-to",
                place,
            ],
        )?;
    }
    assert_eq!(snapshot(&sandbox)?, before);
    let out = said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &old,
            "--abandoned",
            "--reason",
            "Merged into the other",
            "--children-to",
            &barn,
        ],
    )?;
    assert!(
        out.stdout
            .starts_with(&format!("closed {old} (abandoned)\n")),
        "{out:?}"
    );
    assert_eq!(
        row(&sandbox, &debt, "parent || ' ' || debt || ' ' || state")?,
        format!("{barn} 1 open")
    );
    assert_eq!(
        row(&sandbox, &first, "parent || ' ' || state")?,
        format!("{barn} open")
    );
    let history = said(&sandbox, "ana", 0, &["history", &first])?;
    for needle in [old.as_str(), barn.as_str(), "Merged into the other"] {
        assert!(history.stdout.contains(needle), "{needle}: {history:?}");
    }
    let other = open(&sandbox, "ana", "Garden layout")?;
    let closed_child = open_child(&sandbox, "ana", &other, "Dig beds")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &closed_child,
            "--abandoned",
            "--reason",
            "Closed first",
        ],
    )?;
    let commit = home_commit(&sandbox)?;
    let done = said(
        &sandbox,
        "ana",
        0,
        &[
            "close", &other, "--done", "--proof", &commit, "--reason", "All done",
        ],
    )?;
    assert_eq!(done.stdout, format!("closed {other} (done)\n"));
    Ok(())
}

// a task is reopened with a reason, only by the one who closed it, and only when it is closed; it comes back open,
// with nobody holding it and with the closing cleared; it can be closed and reopened again.
#[test]
fn reopening_asks_for_its_reason_and_its_closer() -> TestResult {
    let (sandbox, _) = ready()?;
    let commit = home_commit(&sandbox)?;
    let id = open(&sandbox, "ana", "The printer again")?;
    take(&sandbox, "ana", &id)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &id, "--note", "The parked note"],
    )?;
    take(&sandbox, "ana", &id)?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            &commit,
            "--reason",
            "Done once",
        ],
    )?;
    let out = said(&sandbox, "ana", 2, &["reopen", &id])?;
    assert!(out.stderr.contains("--reason"), "{out:?}");
    said(&sandbox, "ana", 2, &["reopen", &id, "--reason", "   "])?;
    let other = said(
        &sandbox,
        "bo",
        1,
        &["reopen", &id, "--reason", "Not the closer"],
    )?;
    assert!(
        other.stderr.contains("ana") && other.stderr.contains("--parent"),
        "{other:?}"
    );
    let out = said(
        &sandbox,
        "ana",
        0,
        &["reopen", &id, "--reason", "It broke again"],
    )?;
    assert_eq!(out.stdout, format!("reopened {id}\n"));
    assert_eq!(
        row(
            &sandbox,
            &id,
            "state || '|' || coalesce(holder, '-') || '|' || coalesce(result, '-') || '|' || coalesce(proof, '-') || '|' || coalesce(close_reason, '-')"
        )?,
        "open|-|-|-|-"
    );
    let not_closed = said(&sandbox, "ana", 1, &["reopen", &id, "--reason", "Twice"])?;
    assert!(
        not_closed.stderr.contains("not closed") && not_closed.stderr.contains("kioku take"),
        "{not_closed:?}"
    );
    let taken = said(&sandbox, "ana", 0, &["take", &id])?;
    assert!(!taken.stdout.contains("The parked note"), "{taken:?}");
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &id,
            "--done",
            "--proof",
            &commit,
            "--reason",
            "Done twice",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &id, "--reason", "And again"],
    )?;
    Ok(())
}

// reopening does not bring back a twin: when another live task is the same, the refusal names it.
#[test]
fn reopening_does_not_bring_back_a_twin() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = open(&sandbox, "ana", "The printer again")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &id, "--abandoned", "--reason", "Closed for good"],
    )?;
    let twin = open(&sandbox, "ana", "The printer again")?;
    let out = said(
        &sandbox,
        "ana",
        1,
        &["reopen", &id, "--reason", "There is a twin now"],
    )?;
    assert!(out.stderr.contains(&twin), "{out:?}");
    assert_eq!(state(&sandbox, &id)?, "closed ana");
    Ok(())
}
