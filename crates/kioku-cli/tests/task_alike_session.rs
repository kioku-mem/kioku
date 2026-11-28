//! The stop of closing writes nothing, and the files of a session are part of nothing: the rung and the notes of the
//! session stay as they were after the stop, and a closing that is answered with `--keep` leaves the rung as any closing does.

#[path = "support/alike.rs"]
mod alike;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/sessions.rs"]
mod sessions;
#[path = "support/tasks.rs"]
mod tasks;

use alike::{Failing, WHY, closer, closing, open};
use harness::{Out, Sandbox, TestResult};
use sessions::{folder, go, rung, said_in};
use std::path::Path;
use std::time::SystemTime;
use tasks::{ready, state, wording};

/// Everything the folder of the sessions holds: the path, the bytes and the time of the last write of each file.
fn photo(dir: &Path) -> Failing<Vec<(String, Vec<u8>, SystemTime)>> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(found);
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(photo(&path)?);
        } else {
            let when = std::fs::metadata(&path)?.modified()?;
            found.push((path.display().to_string(), std::fs::read(&path)?, when));
        }
    }
    found.sort_by(|one, other| one.0.cmp(&other.0));
    Ok(found)
}

fn close_in(sandbox: &Sandbox, session: &str, code: i32, args: &[String]) -> Failing<Out> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = go(sandbox, Some("ana"), Some(session), &refs)?;
    assert_eq!(out.code, code, "{args:?}: {out:?}");
    Ok(out)
}

// in a session, the stop leaves the base and the files of the session as they were, down to the time of the last write,
// and the closing that follows an answer of `--keep` leaves the rung where any closing leaves it.
#[test]
fn the_stop_writes_nothing_in_the_session_and_keep_leaves_the_rung_alone() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1 of stones", "Tower1")?;
    let older = alike::open(
        &sandbox,
        Some(&mother),
        "regild the pendulum bob with brass gold leaf",
        "Regild1",
    )?;
    let closing = closer(&sandbox, &mother, 1, WHY)?;
    said_in(&sandbox, "ana", "s1", 0, &["take", &closing.id])?;
    assert_eq!(rung(&sandbox, "s1")?, closing.id);
    let before = (photo(&folder(&sandbox))?, wording(&sandbox)?);
    let out = close_in(&sandbox, "s1", 4, &closing_args(&closing, &[]))?;
    assert!(out.stdout.contains(&format!("ask {older} |")), "{out:?}");
    assert_eq!((photo(&folder(&sandbox))?, wording(&sandbox)?), before);
    assert_eq!(rung(&sandbox, "s1")?, closing.id);
    close_in(
        &sandbox,
        "s1",
        0,
        &closing_args(&closing, &["--keep", &older]),
    )?;
    assert_eq!(state(&sandbox, &closing.id)?, "closed ana");
    assert_eq!(rung(&sandbox, "s1")?, closing.id);
    Ok(())
}

fn closing_args(closer: &alike::Closer, extra: &[&str]) -> Vec<String> {
    closing(closer, alike::REASON, extra)
}
