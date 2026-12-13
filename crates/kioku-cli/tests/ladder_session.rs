//! The ladder and the session: the rung comes from the notes of the session and never from what is in progress; a
//! session with no rung says so; a closed session shows the rung it archived and stays closed; a damaged file of notes
//! is told and left where it is.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ladder.rs"]
mod ladder;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use ladder::{ask, decide, lines, lines_with, open_plain, show};
use sessions::{first_line, folder, go, names, rung, said_in};
use std::time::SystemTime;
use tasks::{ready, snapshot};

fn modified(path: &std::path::Path) -> Result<SystemTime, Box<dyn std::error::Error>> {
    Ok(std::fs::metadata(path)?.modified()?)
}

// a session that no command has touched says that it has no rung and shows the two ways forward; it does not fall to
// what is in progress, it names no task of the house, and it writes nothing: with another session, with no session and
// with a name that is not a session.
#[test]
fn without_a_rung_it_says_so_and_does_not_fall_to_what_is_in_progress() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    let bread = open_plain(&sandbox, None, "Bake the bread")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &gate])?;
    said_in(&sandbox, "bo", "s2", 0, &["take", &bread])?;
    let before = (names(&folder(&sandbox)), snapshot(&sandbox)?);
    let long = "x".repeat(129);
    for agent in ["ana", "bo", "wil"] {
        for session in [
            Some("s9"),
            None,
            Some("../x"),
            Some("with space"),
            Some(long.as_str()),
        ] {
            let out = ask(&sandbox, agent, session, None)?;
            assert_eq!(out.code, 0, "{session:?}: {out:?}");
            assert_eq!(first_line(&out), "ladder | no rung");
            let found = lines(&out);
            assert_eq!(found.len(), 3, "{out:?}");
            assert!(
                found
                    .get(1)
                    .is_some_and(|line| line.contains("no rung") && line.contains("another"))
            );
            assert!(
                found
                    .get(2)
                    .is_some_and(|line| line.contains("kioku ladder <task>")
                        && line.contains("kioku take <task>"))
            );
            for hidden in [
                gate.as_str(),
                bread.as_str(),
                "Mend the gate",
                "Bake the bread",
            ] {
                assert_eq!(lines_with(&out, hidden), 0, "{out:?}");
            }
        }
    }
    assert_eq!(before, (names(&folder(&sandbox)), snapshot(&sandbox)?));
    assert_eq!(rung(&sandbox, "s9")?, "none");
    assert!(!folder(&sandbox).join("s9.json").exists());
    Ok(())
}

// the rung is what the commands of tasks noted for the session: each session shows its own, and a task that is given
// wins over the rung of the session and does not move it.
#[test]
fn each_session_shows_its_own_rung() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    let shed = open_plain(&sandbox, None, "Paint the shed")?;
    let bread = open_plain(&sandbox, None, "Bake the bread")?;
    let well = open_plain(&sandbox, None, "Dig the well")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &gate])?;
    said_in(&sandbox, "bo", "s2", 0, &["take", &bread])?;
    said_in(
        &sandbox,
        "ana",
        "s3",
        0,
        &["note", &well, "from the third session"],
    )?;
    for (agent, session, wanted, title) in [
        ("ana", "s1", &gate, "Mend the gate"),
        ("bo", "s2", &bread, "Bake the bread"),
        ("ana", "s3", &well, "Dig the well"),
    ] {
        let out = ask(&sandbox, agent, Some(session), None)?;
        assert_eq!(
            first_line(&out),
            format!("ladder {wanted} | work {wanted} | session")
        );
        assert_eq!(lines_with(&out, title), 1, "{out:?}");
    }
    let given = ask(&sandbox, "ana", Some("s1"), Some(&shed))?;
    assert_eq!(
        first_line(&given),
        format!("ladder {shed} | work {shed} | given")
    );
    assert_eq!(rung(&sandbox, "s1")?, gate);
    let fresh = ask(&sandbox, "ana", Some("s9"), Some(&shed))?;
    assert_eq!(
        first_line(&fresh),
        format!("ladder {shed} | work {shed} | given")
    );
    assert_eq!(rung(&sandbox, "s9")?, "none");
    Ok(())
}

// closing a session archives its rung; the ladder shows that rung with the same first line, reads the archive where it
// is, keeps its time, leaves no live file, and the same agent still takes the task from another session without
// `--relay`.
#[test]
fn a_closed_session_shows_its_archived_rung_and_stays_closed() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Make the gate last")?;
    let hinge = open_plain(&sandbox, Some(&gate), "Oil the hinge")?;
    let ruling = decide(&sandbox, &gate, "Hinge ruling", "Grease, never paint")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &hinge])?;
    said_in(&sandbox, "ana", "s1", 0, &["note", &hinge, "Oiled once."])?;
    said_in(&sandbox, "ana", "s1", 0, &["session", "close"])?;
    let archived = folder(&sandbox).join("archive").join("s1.json");
    assert!(archived.exists() && !folder(&sandbox).join("s1.json").exists());
    let (time, files, rows) = (
        modified(&archived)?,
        (
            names(&folder(&sandbox)),
            names(&folder(&sandbox).join("archive")),
        ),
        snapshot(&sandbox)?,
    );
    for _ in 0..2 {
        let out = show(&sandbox, Some("s1"), None)?;
        assert_eq!(
            first_line(&out),
            format!("ladder {hinge} | work {gate} | session")
        );
        assert_eq!(
            lines_with(
                &out,
                &format!("  {hinge} | active | Oil the hinge | held by ana <- here")
            ),
            1
        );
        assert_eq!(
            lines_with(&out, &format!("  #{ruling} | {gate} | Hinge ruling")),
            1
        );
        assert!(!folder(&sandbox).join("s1.json").exists());
        assert_eq!(modified(&archived)?, time);
        assert_eq!(
            files,
            (
                names(&folder(&sandbox)),
                names(&folder(&sandbox).join("archive"))
            )
        );
        assert_eq!(rows, snapshot(&sandbox)?);
    }
    said_in(&sandbox, "ana", "s2", 0, &["take", &hinge])?;
    // a session that never existed has no rung and no file
    let none = show(&sandbox, Some("s8"), None)?;
    assert_eq!(first_line(&none), "ladder | no rung");
    assert!(!folder(&sandbox).join("s8.json").exists());
    assert!(!folder(&sandbox).join("archive").join("s8.json").exists());
    Ok(())
}

// a file of notes that is not ours, or is empty, is told with code 1, `damaged` and the path; the ladder does not
// move it aside, does not touch it and says the same the second time; a task that is given does not read the notes.
#[test]
fn a_damaged_or_empty_file_is_told_and_left_alone() -> TestResult {
    let (sandbox, _) = ready()?;
    let gate = open_plain(&sandbox, None, "Mend the gate")?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &gate])?;
    let broken: [(&str, &[u8]); 4] = [
        ("s5", b"{half"),
        ("s6", b""),
        ("s7", b"\xff\xfe not text"),
        ("s4", b"kioku-session 1\nrung home-aaaa maybe\n"),
    ];
    for (session, content) in broken {
        std::fs::write(folder(&sandbox).join(format!("{session}.json")), content)?;
    }
    let before = (names(&folder(&sandbox)), snapshot(&sandbox)?);
    for (session, content) in broken {
        let path = folder(&sandbox).join(format!("{session}.json"));
        let time = modified(&path)?;
        for _ in 0..2 {
            let out = ask(&sandbox, "ana", Some(session), None)?;
            assert_eq!(out.code, 1, "{out:?}");
            let text = out.all();
            assert!(
                text.contains("damaged") && text.contains(&format!("{session}.json")),
                "{text}"
            );
            assert_eq!(std::fs::read(&path)?, content);
            assert_eq!(modified(&path)?, time);
        }
        let given = go(&sandbox, Some("ana"), Some(session), &["ladder", &gate])?;
        assert_eq!(given.code, 0, "{given:?}");
    }
    assert_eq!(before, (names(&folder(&sandbox)), snapshot(&sandbox)?));
    assert!(
        names(&folder(&sandbox))
            .iter()
            .all(|name| !name.contains(".damaged-"))
    );
    Ok(())
}
