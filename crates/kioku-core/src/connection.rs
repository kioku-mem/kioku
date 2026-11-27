//! Opening the database of a house with every safety setting applied.

use crate::error::{Error, Result};
use crate::home::{DB_FILE, MARK_DIR, database_path};
use crate::{fscheck, guard, migrate};
use rusqlite::config::DbConfig;
use rusqlite::limits::Limit;
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The oldest SQLite that is safe with several writers: 3.51.3.
const MIN_SQLITE: i32 = 3_051_003;
/// The mark that says a database file was made by this program ("KIOK").
pub(crate) const APPLICATION_ID: i32 = 0x4B49_4F4B;
/// The most memory SQLite may use, in bytes.
const HEAP_LIMIT: i64 = 128 * 1024 * 1024;

/// The limits of SQLite, lowered to what the program needs.
pub const LIMITS: [(Limit, i32); 12] = [
    (Limit::SQLITE_LIMIT_LENGTH, 1_000_000),
    (Limit::SQLITE_LIMIT_SQL_LENGTH, 100_000),
    (Limit::SQLITE_LIMIT_COLUMN, 32),
    (Limit::SQLITE_LIMIT_EXPR_DEPTH, 64),
    (Limit::SQLITE_LIMIT_COMPOUND_SELECT, 8),
    (Limit::SQLITE_LIMIT_VDBE_OP, 50_000),
    (Limit::SQLITE_LIMIT_FUNCTION_ARG, 8),
    (Limit::SQLITE_LIMIT_ATTACHED, 0),
    (Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH, 256),
    (Limit::SQLITE_LIMIT_VARIABLE_NUMBER, 64),
    (Limit::SQLITE_LIMIT_TRIGGER_DEPTH, 8),
    (Limit::SQLITE_LIMIT_WORKER_THREADS, 0),
];

/// How a connection waits and for how long a query may run.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// How long a writer waits for its turn.
    pub busy_timeout: Duration,
    /// How long one statement may run before it is stopped.
    pub query_timeout: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            busy_timeout: Duration::from_secs(10),
            query_timeout: Duration::from_secs(30),
        }
    }
}

/// An open house database.
pub struct Store {
    pub(crate) conn: Connection,
    pub(crate) home: PathBuf,
    pub(crate) options: Options,
}

/// Checks the version of the SQLite library.
///
/// # Errors
/// Returns `OldSqlite` when `number` is older than 3.51.3.
pub fn check_sqlite_version(number: i32, text: &str) -> Result<()> {
    if number < MIN_SQLITE {
        return Err(Error::OldSqlite {
            found: text.to_owned(),
        });
    }
    Ok(())
}

pub(crate) fn configure(conn: &Connection, options: &Options) -> Result<()> {
    conn.busy_timeout(options.busy_timeout)?;
    for (limit, value) in LIMITS {
        conn.set_limit(limit, value)?;
    }
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_FKEY, true)?;
    conn.pragma_update(None, "cell_size_check", true)?;
    conn.pragma_update(None, "mmap_size", 0)?;
    conn.pragma_update(None, "hard_heap_limit", HEAP_LIMIT)?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    let mode: String = conn.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
    }
    Ok(())
}

fn open_connection(path: &Path, options: &Options) -> Result<Connection> {
    check_sqlite_version(rusqlite::version_number(), rusqlite::version())?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let conn = Connection::open_with_flags(path, flags)?;
    configure(&conn, options)?;
    Ok(conn)
}

fn check_health(conn: &Connection) -> Result<()> {
    let verdict: String = conn.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    if verdict != "ok" {
        return Err(Error::Storage(
            "the database file failed its health check; restore it from a copy".to_owned(),
        ));
    }
    let mark: i32 = conn.pragma_query_value(None, "application_id", |row| row.get(0))?;
    if mark != APPLICATION_ID {
        return Err(Error::Storage(
            "the file is not a Kioku database".to_owned(),
        ));
    }
    Ok(())
}

impl Store {
    /// Opens the database of an existing house.
    ///
    /// # Errors
    /// Returns an error when there is no database, it is unsafe or damaged, or it is newer than this program.
    pub fn open(home: &Path) -> Result<Self> {
        Self::open_with(home, Options::default())
    }

    /// Opens the database of an existing house with the given waiting options.
    ///
    /// # Errors
    /// Returns an error when there is no database, it is unsafe or damaged, or it is newer than this program.
    pub fn open_with(home: &Path, options: Options) -> Result<Self> {
        let path = database_path(home);
        if std::fs::symlink_metadata(&path).is_err() {
            return Err(Error::NoHome(format!(
                "there is no house at {}: it has no {MARK_DIR}/{DB_FILE}; set KIOKU_HOME to a house or open one with `kioku admin init`",
                home.display()
            )));
        }
        fscheck::check_file(&path)?;
        let mut conn = open_connection(&path, &options)?;
        check_health(&conn)?;
        let stored = migrate::stored_version(&conn)?;
        migrate::refuse_newer(stored)?;
        if stored < migrate::latest() {
            migrate::upgrade(&mut conn)?;
        }
        guard::install(&mut conn, options.query_timeout)?;
        Ok(Self {
            conn,
            home: home.to_path_buf(),
            options,
        })
    }

    pub(crate) fn from_parts(conn: Connection, home: PathBuf, options: Options) -> Self {
        Self {
            conn,
            home,
            options,
        }
    }

    /// The connection, for tools and tests that need to run their own SQL.
    #[must_use]
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// The folder of the house.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_sqlite_is_refused_and_new_is_accepted() {
        assert!(check_sqlite_version(3_051_002, "3.51.2").is_err());
        assert!(check_sqlite_version(3_051_003, "3.51.3").is_ok());
        assert!(check_sqlite_version(3_054_001, "3.54.1").is_ok());
    }

    #[test]
    fn the_library_in_use_is_new_enough() {
        assert!(check_sqlite_version(rusqlite::version_number(), rusqlite::version()).is_ok());
    }
}
