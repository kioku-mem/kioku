//! A damaged file of notes never jams the session: it is moved aside with its name and its content, the command that
//! found it says where it is, and the next one starts with empty notes. A healthy file that cannot be read is left
//! where it is.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use sessions::{folder, ignores_permissions, names, said_in};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use tasks::ready;

const BROKEN: [&[u8]; 5] = [
    b"",
    b"{half",
    b"[1, 2]",
    b"\xff\xfe not text",
    b"kioku-session 1\nline one agreement\n",
];

const COMMANDS: [&[&str]; 4] = [
    &["session", "show"],
    &["session", "agree", "brief", "one line"],
    &["session", "pending", "tests", "to run"],
    &["session", "drop", "brief"],
];

fn aside(sandbox: &Sandbox, session: &str) -> Vec<String> {
    let start = format!("{session}.damaged");
    names(&folder(sandbox))
        .into_iter()
        .filter(|name| name.starts_with(&start))
        .collect()
}

/// Gives back the permissions a test took away, also when the test fails, so that the folder can be removed.
struct Restore(PathBuf);

impl Drop for Restore {
    fn drop(&mut self) {
        std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700)).ok();
        for name in names(&self.0) {
            let file = self.0.join(name);
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)).ok();
        }
    }
}

// a file that is not notes, whatever it holds, is moved aside whole by every command that reads it; the command says
// that it was damaged and where it went, and the next one finds empty notes and writes.
#[test]
fn a_damaged_file_is_moved_aside_and_the_session_goes_on() -> TestResult {
    let (sandbox, _) = ready()?;
    for args in COMMANDS {
        for content in BROKEN {
            std::fs::create_dir_all(folder(&sandbox))?;
            std::fs::write(folder(&sandbox).join("s1.json"), content)?;
            let out = said_in(&sandbox, "ana", "s1", 1, args)?;
            assert!(out.stderr.contains("damaged"), "{args:?}: {out:?}");
            let copies = aside(&sandbox, "s1");
            assert_eq!(copies.len(), 1, "{args:?} {content:?}: {copies:?}");
            assert!(out.stderr.contains(&copies[0]), "{out:?}");
            assert_eq!(std::fs::read(folder(&sandbox).join(&copies[0]))?, content);
            assert!(!folder(&sandbox).join("s1.json").exists());
            let next = said_in(&sandbox, "ana", "s1", 0, &["session", "show"])?;
            assert!(next.stdout.starts_with("session s1 | 0 of 8"), "{next:?}");
            assert!(next.stdout.contains("empty"), "{next:?}");
            said_in(
                &sandbox,
                "ana",
                "s1",
                0,
                &["session", "agree", "brief", "the session goes on"],
            )?;
            std::fs::remove_file(folder(&sandbox).join(&copies[0]))?;
            std::fs::remove_file(folder(&sandbox).join("s1.json"))?;
        }
    }
    Ok(())
}

// damaged twice, two copies stay, even when both happen in the same second.
#[test]
fn damaged_twice_keeps_both_copies() -> TestResult {
    let (sandbox, _) = ready()?;
    std::fs::create_dir_all(folder(&sandbox))?;
    for content in ["{one", "{two"] {
        std::fs::write(folder(&sandbox).join("s1.json"), content)?;
        said_in(&sandbox, "ana", "s1", 1, &["session", "show"])?;
    }
    let copies = aside(&sandbox, "s1");
    assert_eq!(copies.len(), 2, "{copies:?}");
    let mut kept: Vec<String> = copies
        .iter()
        .map(|name| std::fs::read_to_string(folder(&sandbox).join(name)))
        .collect::<Result<_, _>>()?;
    kept.sort();
    assert_eq!(kept, ["{one", "{two"]);
    Ok(())
}

// closing damaged notes also moves them aside and says so; it does not archive them and does not fail.
#[test]
fn closing_damaged_notes_moves_them_aside() -> TestResult {
    let (sandbox, _) = ready()?;
    std::fs::create_dir_all(folder(&sandbox))?;
    std::fs::write(folder(&sandbox).join("s2.json"), "{broken")?;
    let out = said_in(&sandbox, "ana", "s2", 0, &["session", "close"])?;
    assert!(out.stdout.contains("damaged"), "{out:?}");
    assert_eq!(aside(&sandbox, "s2").len(), 1);
    assert!(!folder(&sandbox).join("archive").join("s2.json").exists());
    assert!(!folder(&sandbox).join("s2.json").exists());
    Ok(())
}

// healthy notes that cannot be read are not damaged: the command says it cannot read them and leaves them where
// they are, for reading, writing and closing.
#[test]
fn healthy_notes_that_cannot_be_read_are_left_alone() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "ana",
        "s3",
        0,
        &["session", "agree", "brief", "readable"],
    )?;
    if ignores_permissions(&folder(&sandbox))? {
        return Ok(());
    }
    let _restore = Restore(folder(&sandbox));
    let file = folder(&sandbox).join("s3.json");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o0))?;
    for args in [
        &["session", "show"][..],
        &["session", "close"],
        &["session", "agree", "x", "y"],
    ] {
        let out = said_in(&sandbox, "ana", "s3", 1, args)?;
        assert!(out.stderr.contains("cannot be read"), "{out:?}");
        assert!(!out.all().contains("damaged"), "{out:?}");
    }
    assert!(aside(&sandbox, "s3").is_empty());
    assert!(!folder(&sandbox).join("archive").join("s3.json").exists());
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))?;
    let shown = said_in(&sandbox, "ana", "s3", 0, &["session", "show"])?;
    assert!(shown.stdout.contains("readable"), "{shown:?}");
    Ok(())
}

// damaged notes that cannot be moved aside are said to be damaged and not moved, and stay where they were; this is
// provoked with a folder that does not allow renaming inside it.
#[test]
fn damaged_notes_that_cannot_be_moved_stay_where_they_are() -> TestResult {
    let (sandbox, _) = ready()?;
    said_in(
        &sandbox,
        "ana",
        "s4",
        0,
        &["session", "agree", "brief", "first"],
    )?;
    if ignores_permissions(&folder(&sandbox))? {
        return Ok(());
    }
    let _restore = Restore(folder(&sandbox));
    std::fs::write(folder(&sandbox).join("s4.json"), "{broken")?;
    std::fs::set_permissions(folder(&sandbox), std::fs::Permissions::from_mode(0o500))?;
    for args in [&["session", "show"][..], &["session", "close"]] {
        let out = said_in(&sandbox, "ana", "s4", 1, args)?;
        assert!(out.stderr.contains("damaged"), "{out:?}");
        assert!(out.stderr.contains("could not move it aside"), "{out:?}");
    }
    assert_eq!(std::fs::read(folder(&sandbox).join("s4.json"))?, b"{broken");
    assert!(aside(&sandbox, "s4").is_empty());
    Ok(())
}
