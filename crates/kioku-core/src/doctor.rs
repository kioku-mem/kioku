//! The settings of the live connection, as `kioku admin doctor` reports them.

use crate::connection::{LIMITS, Store};
use crate::error::Result;
use crate::{fscheck, memory_index, migrate};
use rusqlite::config::DbConfig;

fn word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn synchronous_name(level: i64) -> &'static str {
    match level {
        0 => "off",
        1 => "normal",
        2 => "full",
        _ => "extra",
    }
}

impl Store {
    /// One `(name, value)` pair for each setting of this connection, read back from SQLite, and the result of
    /// the full integrity, memory index and foreign key checks.
    ///
    /// # Errors
    /// Returns an error when a setting cannot be read.
    pub fn settings(&self) -> Result<Vec<(String, String)>> {
        let conn = &self.conn;
        let pragma_int = |name: &str| -> Result<i64> {
            Ok(conn.pragma_query_value(None, name, |row| row.get::<_, i64>(0))?)
        };
        let mut out = vec![
            ("sqlite_version".to_owned(), rusqlite::version().to_owned()),
            (
                "foreign_keys".to_owned(),
                word(conn.db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY)?).to_owned(),
            ),
            (
                "defensive".to_owned(),
                word(conn.db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE)?).to_owned(),
            ),
            (
                "trusted_schema".to_owned(),
                word(conn.db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA)?).to_owned(),
            ),
            (
                "busy_timeout".to_owned(),
                pragma_int("busy_timeout")?.to_string(),
            ),
            (
                "journal_mode".to_owned(),
                conn.pragma_query_value(None, "journal_mode", |row| row.get::<_, String>(0))?,
            ),
            (
                "synchronous".to_owned(),
                synchronous_name(pragma_int("synchronous")?).to_owned(),
            ),
            (
                "cell_size_check".to_owned(),
                word(pragma_int("cell_size_check")? != 0).to_owned(),
            ),
            ("mmap_size".to_owned(), pragma_int("mmap_size")?.to_string()),
            (
                "hard_heap_limit".to_owned(),
                pragma_int("hard_heap_limit")?.to_string(),
            ),
            (
                "query_timeout_ms".to_owned(),
                self.options.query_timeout.as_millis().to_string(),
            ),
            (
                "schema_version".to_owned(),
                format!("{}", migrate::stored_version(conn)?),
            ),
        ];
        for (limit, _) in LIMITS {
            let name = format!("{limit:?}").to_ascii_lowercase();
            out.push((name, conn.limit(limit)?.to_string()));
        }
        let kind = fscheck::filesystem_type(&crate::home::database_path(&self.home));
        out.push((
            "filesystem".to_owned(),
            kind.unwrap_or_else(|| "unknown".to_owned()),
        ));
        let integrity: String =
            conn.pragma_query_value(None, "integrity_check", |row| row.get(0))?;
        out.push(("integrity_check".to_owned(), integrity));
        out.push(("memory_index_check".to_owned(), memory_index::check(conn)));
        let broken = conn
            .prepare("PRAGMA foreign_key_check")?
            .query_map([], |row| row.get::<_, String>(0))?
            .count();
        out.push((
            "foreign_key_check".to_owned(),
            if broken == 0 {
                "ok".to_owned()
            } else {
                format!("{broken} broken")
            },
        ));
        Ok(out)
    }
}
