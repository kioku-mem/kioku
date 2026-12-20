//! The moment `reminder` of `OpenCode`. The plugin counts, for each session, the files that the agent wrote and the
//! commits that it made since its last call to Kioku, and before a call to the model it sends that count. When the count
//! is five files or one commit, the agent writes in the house (it is not a worker), and nothing was written in the house
//! by that agent since the work began (in the history, in the map or in the notes of the session), the answer carries
//! one text for the model. In every other case, and in every failure, the answer is `{}`. It writes nothing.

use crate::hook::{Moment, Outcome};
use crate::hook_claude_code::watch_writes::{HISTORY, MAP, newest};
use crate::hook_own::Work;
use crate::hook_stop::writer;
use crate::nucleus_disk::Folder;
use crate::session::{declared_agent, declared_session, locate_home};
use kioku_core::Store;
use serde_json::{Map, Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The fields of the input that the moment reads besides the folder and the session.
pub(crate) const FIELDS: &[&str] = &["writes", "commits", "since"];
/// How many files written without Kioku make the reminder speak.
pub(crate) const WRITES: u64 = 5;
/// How many commits made without Kioku make the reminder speak.
pub(crate) const COMMITS: u64 = 1;
/// How far back the house is looked at when the input gives no time: thirty minutes.
const LOOK_BACK: Duration = Duration::from_mins(30);
/// A time in milliseconds since 1970, as the database writes a time.
const AT: &str = "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1 / 1000.0, 'unixepoch')";

/// How the text for the model begins.
pub(crate) const START: &str = "Kioku reminder:";
/// What the text for the model says after the work.
const REST: &str = "and nothing was written in Kioku since then. A decision, a correction or a step of a task that this work settles can be kept with `kioku save`, `kioku edit` or `kioku move`; `kioku ladder` shows the ladder.";

/// The work of the moment: the text when the count asks for one, and nothing otherwise.
pub(crate) fn work(given: &Work<'_>) -> Outcome {
    decide(given).map_or_else(
        || Outcome::Made(Value::Object(Map::new())),
        Outcome::Delivered,
    )
}

/// The text, or `None` when there is nothing to say. The count is looked at first, and the house only when it is enough.
fn decide(given: &Work<'_>) -> Option<String> {
    let writes = count(given.fields.own.get("writes"));
    let commits = count(given.fields.own.get("commits"));
    if writes < WRITES && commits < COMMITS {
        return None;
    }
    let since = since(given.fields.own.get("since"))?;
    let name = declared_agent().ok()??;
    let (store, _) = writer(&name)?;
    if wrote_since(&store, &name, since)? || given.is_late() {
        return None;
    }
    Some(text(writes, commits))
}

/// A count of the input: a whole number that is not negative, and 0 for anything else.
fn count(value: Option<&Value>) -> u64 {
    value.and_then(Value::as_u64).unwrap_or(0)
}

/// When the work began: the milliseconds since 1970 that the input gives, or thirty minutes ago when it gives none.
fn since(value: Option<&Value>) -> Option<SystemTime> {
    match value.and_then(Value::as_u64) {
        Some(millis) => UNIX_EPOCH.checked_add(Duration::from_millis(millis)),
        None => SystemTime::now().checked_sub(LOOK_BACK),
    }
}

/// Whether `agent` wrote in the house at or after `since`: an entry of the history, a change of the map, or the notes
/// of the session of the call. `None` when the house does not answer.
fn wrote_since(store: &Store, agent: &str, since: SystemTime) -> Option<bool> {
    let millis = i64::try_from(since.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()?;
    let at: String = store
        .connection()
        .query_row(AT, [millis], |row| row.get(0))
        .ok()?;
    for query in [HISTORY, MAP] {
        if newest(store, query, agent, &at).ok()?.is_some() {
            return Some(true);
        }
    }
    let noted = declared_session().and_then(|session| {
        let folder = locate_home().and_then(|home| Folder::of(&home)).ok()?;
        std::fs::metadata(folder.live(&session))
            .ok()?
            .modified()
            .ok()
    });
    Some(noted.is_some_and(|written| written >= since))
}

/// The text for the model: what was done since the last command of Kioku, and what can keep it.
pub(crate) fn text(writes: u64, commits: u64) -> String {
    let mut done = Vec::new();
    if writes > 0 {
        done.push(format!("changed {writes} {}", plural(writes, "file")));
    }
    if commits > 0 {
        done.push(format!("made {commits} {}", plural(commits, "commit")));
    }
    format!(
        "{START} since the last Kioku command this session {}, {REST}",
        done.join(" and ")
    )
}

fn plural(count: u64, word: &str) -> String {
    if count == 1 {
        word.to_owned()
    } else {
        format!("{word}s")
    }
}

/// The answer of the moment: `{}`, or only `additionalContext` with the text. A failure of any kind is `{}`.
pub(crate) fn answer(_: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Delivered(text) => json!({ "additionalContext": text }),
        _ => Value::Object(Map::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a count is a whole number that is not negative; anything else is 0.
    #[test]
    fn a_count_is_a_whole_number_or_nothing() {
        for (value, want) in [
            (json!(3), 3),
            (json!(0), 0),
            (json!(-1), 0),
            (json!(2.5), 0),
            (json!("4"), 0),
            (json!(null), 0),
        ] {
            assert_eq!(count(Some(&value)), want, "{value}");
        }
        assert_eq!(count(None), 0);
    }

    // the time the input gives is taken as it is; without one the look back is thirty minutes.
    #[test]
    fn the_time_is_the_one_given_or_thirty_minutes_ago() {
        assert_eq!(
            since(Some(&json!(1_500))),
            UNIX_EPOCH.checked_add(Duration::from_millis(1_500))
        );
        let back = since(None).expect("a time");
        let ago = SystemTime::now().duration_since(back).expect("in the past");
        assert!(ago >= LOOK_BACK && ago < LOOK_BACK + Duration::from_secs(60));
        assert!(since(Some(&json!("x"))).is_some());
    }

    // the text says the files and the commits, in the singular or the plural, and only what was done.
    #[test]
    fn the_text_says_what_was_done() {
        assert!(text(5, 0).contains("session changed 5 files, and nothing"));
        assert!(text(1, 1).contains("session changed 1 file and made 1 commit, and"));
        assert!(text(0, 2).contains("session made 2 commits, and"));
        for value in [text(5, 0), text(1, 2)] {
            assert!(value.starts_with(START) && value.is_ascii(), "{value}");
        }
    }

    // the answer has only the text when there is one, and is an empty object for anything else.
    #[test]
    fn the_answer_is_the_text_or_an_empty_object() {
        let moment = crate::hook_opencode::PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == "reminder")
            .expect("the moment");
        assert_eq!(
            answer(moment, &Outcome::Delivered("t".to_owned())),
            json!({"additionalContext": "t"})
        );
        for outcome in [
            Outcome::Made(Value::Object(Map::new())),
            Outcome::TooLate(3),
            Outcome::HookFailed,
            Outcome::NoAnswer("x".to_owned()),
        ] {
            assert_eq!(answer(moment, &outcome), json!({}));
        }
    }

    // below five files and one commit the work answers without asking the house.
    #[test]
    fn a_small_count_does_not_ask_the_house() {
        let moment = crate::hook_opencode::PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == "reminder")
            .expect("the moment");
        let mut fields = crate::hook_input::Fields::default();
        fields.own.insert("writes".to_owned(), json!(WRITES - 1));
        let given = Work {
            moment,
            fields: &fields,
            stage: |_| panic!("no command runs inside"),
            ends: std::time::Instant::now(),
            seconds: 3,
        };
        assert_eq!(work(&given), Outcome::Made(json!({})));
    }
}
