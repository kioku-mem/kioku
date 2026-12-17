//! The mark that remembers that a session was warned of a full window, and the rearming of the warning after a compact.
//! The mark is an empty file, `<session>.warned`, in the folder of the notes of the sessions of the house.

use crate::hook::{Moment, Outcome};
use crate::hook_compact::compact_answer;
use crate::nucleus_disk::Folder;
use crate::session::{declared_session, locate_home};
use kioku_core::platform::CreateMode;
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// Leaves the mark of `session` in one atomic step: the file is made only if it is not there. `None` when it was there
/// already, which means that the session was warned, and when it cannot be left, which means that a warning could not be
/// remembered and so is not given.
pub(super) fn leave(folder: &Folder, session: &str) -> Option<PathBuf> {
    folder.make_dir().ok()?;
    let mark = folder.warned(session);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .create_mode(0o600)
        .open(&mark)
        .ok()
        .map(|_| mark)
}

/// Rearms the warning of `session`, and of no other: takes its mark away. A mark that is not there is not a failure, and
/// what is in its place when it is not a file is left as it was.
///
/// # Errors
/// Returns the error of the system when the mark is there and cannot be taken away.
pub(crate) fn rearm_window_warning(home: &Path, session: &str) -> io::Result<()> {
    let Ok(folder) = Folder::of(home) else {
        return Ok(());
    };
    match fs::remove_file(folder.warned(session)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// The error of the system as a short ASCII text with no control byte.
fn plain(error: &io::Error) -> String {
    error
        .to_string()
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// Rearms the warning of the session of the call, in the house of the call. `None` when it went well or there was nothing
/// to rearm (no session, no house); the notice for the person when the mark could not be taken away.
pub(crate) fn rearm_here() -> Option<String> {
    let session = declared_session()?;
    let home = locate_home().ok()?;
    let error = rearm_window_warning(&home, &session).err()?;
    Some(format!(
        "the context warning could not be rearmed ({}), so it will not warn again in this session",
        plain(&error)
    ))
}

/// Adds a notice to the message that the person reads in an answer: after the ones it has, or alone.
fn add_notice(answer: Value, notice: &str) -> Value {
    let mut answer = answer;
    if let Some(object) = answer.as_object_mut() {
        let said = object.get("systemMessage").and_then(Value::as_str);
        let text = said.map_or_else(
            || format!("Kioku: {notice}"),
            |said| format!("{said}; {notice}"),
        );
        object.insert("systemMessage".to_owned(), Value::String(text));
    }
    answer
}

/// The outcome of the moment after a compact with the notice of a rearming that failed added to what the person reads.
pub(crate) fn with_notice(moment: &Moment, outcome: Outcome, notice: Option<String>) -> Outcome {
    let Some(notice) = notice else {
        return outcome;
    };
    let answer = match outcome {
        Outcome::Made(value) => value,
        other => compact_answer(moment, &other),
    };
    Outcome::Made(add_notice(answer, &notice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn house(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("kioku-mark-{name}-{}", std::process::id()));
        std::fs::create_dir_all(home.join(".kioku")).expect("a house");
        home
    }

    // the mark is made once, empty, private, in a private folder; a second time it is not made again.
    #[test]
    fn the_mark_is_made_once() {
        let home = house("once");
        let folder = Folder::of(&home).expect("a house");
        let mark = leave(&folder, "s1").expect("made");
        assert_eq!(mark, home.join(".kioku").join("session").join("s1.warned"));
        assert_eq!(std::fs::metadata(&mark).expect("a file").len(), 0);
        assert!(leave(&folder, "s1").is_none());
        assert!(leave(&folder, "s2").is_some());
        std::fs::remove_dir_all(&home).ok();
    }

    // eight threads that leave the mark of the same session at the same moment: one of them makes it, in every round.
    #[test]
    fn the_mark_is_made_by_one_of_many_at_once() {
        let home = house("race");
        let folder = Folder::of(&home).expect("a house");
        for round in 0..300 {
            let session = format!("r{round}");
            let gate = std::sync::Barrier::new(8);
            let made = std::thread::scope(|scope| {
                let threads: Vec<_> = (0..8)
                    .map(|_| {
                        scope.spawn(|| {
                            gate.wait();
                            leave(&folder, &session).is_some()
                        })
                    })
                    .collect();
                threads
                    .into_iter()
                    .map(|thread| thread.join().expect("a thread"))
                    .filter(|made| *made)
                    .count()
            });
            assert_eq!(made, 1, "round {round}");
        }
        std::fs::remove_dir_all(&home).ok();
    }

    // a folder where the mark would go, and a file where the folder would go, give no mark.
    #[test]
    fn a_mark_that_cannot_be_left_is_none() {
        let home = house("blocked");
        let folder = Folder::of(&home).expect("a house");
        std::fs::create_dir_all(folder.warned("s1")).expect("a folder in its place");
        assert!(leave(&folder, "s1").is_none());
        std::fs::remove_dir_all(home.join(".kioku").join("session")).ok();
        std::fs::write(home.join(".kioku").join("session"), "").expect("a file");
        assert!(leave(&folder, "s2").is_none());
        std::fs::remove_dir_all(&home).ok();
    }

    // rearming takes away the mark of its session and of no other; a mark that is not there is not a failure; a folder in
    // its place is a failure and is left as it was.
    #[test]
    fn rearming_takes_away_one_mark() {
        let home = house("rearm");
        let folder = Folder::of(&home).expect("a house");
        leave(&folder, "s1").expect("made");
        leave(&folder, "s2").expect("made");
        rearm_window_warning(&home, "s1").expect("rearmed");
        assert!(!folder.warned("s1").exists() && folder.warned("s2").exists());
        rearm_window_warning(&home, "s1").expect("nothing to rearm is not a failure");
        std::fs::remove_file(folder.warned("s2")).expect("removed");
        std::fs::create_dir_all(folder.warned("s2").join("inside")).expect("a folder in its place");
        assert!(rearm_window_warning(&home, "s2").is_err());
        assert!(folder.warned("s2").join("inside").is_dir());
        rearm_window_warning(&home.join("elsewhere"), "s1").expect("no house is nothing to rearm");
        assert!(!home.join("elsewhere").exists());
        std::fs::remove_dir_all(&home).ok();
    }

    // a notice is added after the message that the person has, or alone, and stays one line.
    #[test]
    fn a_notice_is_added_to_the_message_of_the_person() {
        assert_eq!(
            add_notice(json!({}), "a"),
            json!({"systemMessage": "Kioku: a"})
        );
        assert_eq!(
            add_notice(
                json!({"systemMessage": "Kioku: x; y", "hookSpecificOutput": {}}),
                "a"
            ),
            json!({"systemMessage": "Kioku: x; y; a", "hookSpecificOutput": {}})
        );
    }

    // the error of the system is said with ASCII only and no control byte.
    #[test]
    fn the_cause_is_plain_ascii() {
        let error = io::Error::other("caf\u{e9}\u{1b}[0m\nnext");
        assert_eq!(plain(&error), "caf??[0m?next");
    }
}
