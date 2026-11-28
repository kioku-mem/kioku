//! The schema and its migrations. Each migration runs in one short transaction that takes the write turn first.

use crate::error::{Error, Result};
use crate::tokenizer;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// The migrations, in order. Migration `n` takes the schema from version `n - 1` to version `n`.
const MIGRATIONS: [&str; 18] = [
    include_str!("sql/0001_base.sql"),
    include_str!("sql/0002_search.sql"),
    include_str!("sql/0003_supersede.sql"),
    include_str!("sql/0004_jots.sql"),
    include_str!("sql/0005_tasks.sql"),
    include_str!("sql/0006_task_memories.sql"),
    include_str!("sql/0007_task_edits.sql"),
    include_str!("sql/0008_drawer_folders.sql"),
    include_str!("sql/0009_ideas.sql"),
    include_str!("sql/0010_pins_and_questions.sql"),
    include_str!("sql/0011_task_rod.sql"),
    include_str!("sql/0012_task_move_order.sql"),
    include_str!("sql/0013_task_sessions.sql"),
    include_str!("sql/0014_language.sql"),
    include_str!("sql/0015_ways_and_dates.sql"),
    include_str!("sql/0016_owner_tasks.sql"),
    include_str!("sql/0017_areas.sql"),
    include_str!("sql/0018_common_areas.sql"),
];

/// The migration that adds the index of the jots; the splitter of the house is applied to it afterwards.
const JOT_INDEX_VERSION: i64 = 4;
/// The migration that adds the index of the tasks; the splitter of the house is applied to it afterwards.
const TASK_INDEX_VERSION: i64 = 6;

/// The newest schema version this program knows.
#[must_use]
pub fn latest() -> i64 {
    i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX)
}

/// The schema version stored in the database; 0 for a database with no schema yet.
///
/// # Errors
/// Returns a storage error when the stored version cannot be read.
pub fn stored_version(conn: &Connection) -> Result<i64> {
    let has_meta: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'meta')",
        [],
        |row| row.get(0),
    )?;
    if !has_meta {
        return Ok(0);
    }
    let text: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match text {
        None => Ok(0),
        Some(text) => text
            .parse()
            .map_err(|_| Error::Storage("the stored schema version is not a number".to_owned())),
    }
}

/// Refuses a database that was written by a newer program.
///
/// # Errors
/// Returns `NewerSchema` when `found` is newer than the schema this program knows.
pub fn refuse_newer(found: i64) -> Result<()> {
    if found > latest() {
        return Err(Error::NewerSchema {
            found,
            supported: latest(),
        });
    }
    Ok(())
}

/// Brings the schema up to the newest version, one migration per transaction.
///
/// # Errors
/// Returns an error when a migration fails; the failed migration leaves no trace.
pub fn upgrade(conn: &mut Connection) -> Result<()> {
    for (index, sql) in MIGRATIONS.iter().enumerate() {
        let version = i64::try_from(index.saturating_add(1)).unwrap_or(i64::MAX);
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if stored_version(&tx)? >= version {
            continue;
        }
        tx.execute_batch(sql)?;
        if version == JOT_INDEX_VERSION {
            tokenizer::align_jot_index(&tx)?;
        }
        if version == TASK_INDEX_VERSION {
            tokenizer::align_task_index(&tx)?;
        }
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('schema_version', ?1) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [version.to_string()],
        )?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_database_has_version_zero_and_upgrades_to_the_latest() {
        let mut conn = Connection::open_in_memory().ok();
        let Some(conn) = conn.as_mut() else {
            return;
        };
        assert_eq!(stored_version(conn).ok(), Some(0));
        assert!(upgrade(conn).is_ok());
        assert_eq!(stored_version(conn).ok(), Some(latest()));
        assert!(upgrade(conn).is_ok());
        assert_eq!(stored_version(conn).ok(), Some(latest()));
    }

    #[test]
    fn a_newer_version_is_refused() {
        assert!(refuse_newer(latest()).is_ok());
        assert!(matches!(
            refuse_newer(latest().saturating_add(1)),
            Err(Error::NewerSchema { .. })
        ));
    }
}
