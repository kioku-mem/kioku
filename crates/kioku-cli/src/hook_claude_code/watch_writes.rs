//! What the caller wrote in the house since the watch began to count in a session, asked to the house and not to the
//! record of the conversation: the database keeps who wrote each entry and when, and the notes of the session are a
//! file of their own. The count begins the first time the watch looks at a session; a mark in the folder of the notes
//! keeps that time, as the database writes a time.

use crate::nucleus_disk::Folder;
use kioku_core::Store;
use kioku_core::platform::CreateMode;
use kioku_core::task_session::session_file;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

/// The last write of the caller: when, as the database writes a time, and what it was.
#[derive(Debug)]
pub(crate) struct Written {
    pub(crate) at: String,
    pub(crate) what: String,
}

/// The house or the mark did not answer: the watch is silent.
pub(crate) struct Unanswered;

/// The count of a session: when it began, the mark that keeps it, and what else the mark keeps.
pub(crate) struct Count {
    pub(crate) began: String,
    mark: PathBuf,
    kept: Option<String>,
}

/// The newest entry of the history of the house that a caller (`?1`) wrote at or after a time (`?2`), with its name, its
/// number or task, and what it says of a supersede or a jot. The question that the opening asks by itself about a quiet
/// task is not a write of the caller.
pub(crate) const HISTORY: &str = "SELECT at, action || coalesce(' #' || memory, '') || coalesce(' task ' || task, '') \
    || CASE WHEN action IN ('superseded', 'jotted') THEN coalesce(' (' || detail || ')', '') ELSE '' END \
    FROM event WHERE agent = ?1 AND action <> 'asked' AND at >= ?2 ORDER BY at DESC LIMIT 1";
/// The newest change of the map that a caller (`?1`) made at or after a time (`?2`): the map has no entries in the
/// history. A new thing and a retired mention are not looked at: a thing is made only with its mention, by the same
/// caller in the same order, and a mention is retired only with the cable that held it.
pub(crate) const MAP: &str = "SELECT at, 'wired' FROM ( \
    SELECT at FROM cable WHERE agent = ?1 AND at >= ?2 \
    UNION ALL SELECT retired_at FROM cable WHERE retired_by = ?1 AND retired_at >= ?2 \
    UNION ALL SELECT merged_at FROM thing WHERE merged_by = ?1 AND merged_at >= ?2 \
    UNION ALL SELECT at FROM thing_alias WHERE agent = ?1 AND at >= ?2 \
    UNION ALL SELECT at FROM mention WHERE agent = ?1 AND at >= ?2 \
    UNION ALL SELECT at FROM thing_move WHERE agent = ?1 AND at >= ?2 \
    ) ORDER BY at DESC LIMIT 1";
/// The time now, and a time given in milliseconds since 1970, as the database writes a time.
const NOW: &str = "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";
const AT: &str = "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1 / 1000.0, 'unixepoch')";

/// The count of `session`: the time in its mark, or now when it has none, and then the mark is left. `None` when the
/// mark cannot be read or left: a count that cannot be kept is not given.
pub(crate) fn count(folder: &Folder, session: &str, store: &Store) -> Option<Count> {
    let mark = folder.dir.join(session_file(session, ".watch"));
    match fs::read_to_string(&mark) {
        Ok(text) => {
            let mut lines = text.lines();
            let began = lines.next().filter(|line| is_time(line))?.to_owned();
            let kept = lines.next().map(str::to_owned);
            Some(Count { began, mark, kept })
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let began = time(store, NOW, &[])?;
            folder.make_dir().ok()?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .create_mode(0o600)
                .open(&mark)
                .ok()?;
            file.write_all(format!("{began}\n").as_bytes()).ok()?;
            Some(Count {
                began,
                mark,
                kept: None,
            })
        }
        Err(_) => None,
    }
}

/// The last write of `agent` since the count began, in the database or in the notes of `session`; `Ok(None)` when
/// there is none.
pub(crate) fn last(
    store: &Store,
    agent: &str,
    count: &Count,
    folder: &Folder,
    session: &str,
) -> Result<Option<Written>, Unanswered> {
    let in_history = newest(store, HISTORY, agent, &count.began)?;
    let in_map = newest(store, MAP, agent, &count.began)?;
    let noted = notes_time(store, folder, session)
        .filter(|at| *at >= count.began)
        .map(|at| Written {
            at,
            what: "session note".to_owned(),
        });
    Ok([in_history, in_map, noted]
        .into_iter()
        .flatten()
        .max_by(|one, other| one.at.cmp(&other.at)))
}

/// The one row of `query` for `agent` since `began`: `Ok(None)` when there is none.
pub(crate) fn newest(
    store: &Store,
    query: &str,
    agent: &str,
    began: &str,
) -> Result<Option<Written>, Unanswered> {
    let connection = store.connection();
    let mut statement = connection.prepare(query).map_err(|_| Unanswered)?;
    let mut rows = statement.query([agent, began]).map_err(|_| Unanswered)?;
    match rows.next().map_err(|_| Unanswered)? {
        Some(row) => Ok(Some(Written {
            at: row.get(0).map_err(|_| Unanswered)?,
            what: row.get(1).map_err(|_| Unanswered)?,
        })),
        None => Ok(None),
    }
}

/// When the notes of `session` were last written, as the database writes a time.
fn notes_time(store: &Store, folder: &Folder, session: &str) -> Option<String> {
    let written = fs::metadata(folder.live(session)).ok()?.modified().ok()?;
    let millis = i64::try_from(written.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()?;
    time(store, AT, &[millis])
}

fn time(store: &Store, query: &str, given: &[i64]) -> Option<String> {
    let found = match given {
        [] => store.connection().query_row(query, [], |row| row.get(0)),
        [one] => store.connection().query_row(query, [one], |row| row.get(0)),
        _ => return None,
    };
    found.ok()
}

/// Whether a text is a time as the database writes one: `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn is_time(text: &str) -> bool {
    let shape = "dddd-dd-ddTdd:dd:dd.dddZ";
    text.len() == shape.len()
        && text
            .bytes()
            .zip(shape.bytes())
            .all(|(letter, form)| match form {
                b'd' => letter.is_ascii_digit(),
                other => letter == other,
            })
}

/// A time as the line says it: the day, the hour and the minute, in UTC.
pub(super) fn shown(at: &str) -> String {
    match (at.get(..10), at.get(11..16)) {
        (Some(day), Some(minute)) => format!("{day} {minute} UTC"),
        _ => at.to_owned(),
    }
}

/// For the watch of Antigravity, whose record says no time: how many turns have begun since the last write, this one
/// included, kept in the mark from one turn to the next. `Ok(None)` when nothing was written since the count began.
pub(super) fn turns_since(
    count: &Count,
    written: Option<&Written>,
) -> Result<Option<usize>, Unanswered> {
    let Some(written) = written else {
        return Ok(None);
    };
    let before = count.kept.as_deref().and_then(|line| line.split_once(' '));
    let turns = match before {
        Some((seen, turns)) if seen == written.at => turns
            .parse::<usize>()
            .map_err(|_| Unanswered)?
            .saturating_add(1),
        _ => 1,
    };
    let text = format!("{}\n{} {turns}\n", count.began, written.at);
    fs::write(&count.mark, text).map_err(|_| Unanswered)?;
    Ok(Some(turns))
}

#[cfg(test)]
mod tests {
    use super::*;

    // a time as the database writes one is one; any other text is not, and it is shown with the day and the minute.
    #[test]
    fn a_time_has_the_shape_of_the_database() {
        assert!(is_time("2026-12-13T14:10:00.823Z"));
        for bad in ["2026-12-13T14:10:00Z", "2026-12-13 14:10:00.823Z", "", "x"] {
            assert!(!is_time(bad), "{bad}");
        }
        assert_eq!(shown("2026-12-13T14:10:00.823Z"), "2026-12-13 14:10 UTC");
    }
}
