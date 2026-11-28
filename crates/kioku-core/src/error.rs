//! The errors of the core library and how a front end should report them.

use rusqlite::ErrorCode;
use std::fmt;
use std::path::PathBuf;

/// How a front end reports an error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Class {
    /// The request is understood and refused, with its cause.
    Refused,
    /// The request is stopped to ask the caller a question; nothing was done and the decision is the caller's.
    Stopped,
    /// The request is badly written.
    Usage,
    /// There is no house, or the database does not answer.
    Home,
}

/// Everything that can go wrong in the core library.
#[derive(Debug)]
pub enum Error {
    /// No usable house was found.
    NoHome(String),
    /// A house already exists in this folder.
    HomeExists(PathBuf),
    /// The database was written by a newer program.
    NewerSchema {
        /// The schema version found in the database.
        found: i64,
        /// The newest schema version this program knows.
        supported: i64,
    },
    /// The SQLite library is older than the one that is safe.
    OldSqlite {
        /// The version of the library in use.
        found: String,
    },
    /// The database file or the place it lives in is not safe to use.
    Storage(String),
    /// Another writer held the database for too long.
    Busy,
    /// A query ran longer than the ceiling and was stopped.
    TooSlow,
    /// An unexpected database error.
    Database(rusqlite::Error),
    /// An unexpected file system error.
    Io(std::io::Error),
    /// The caller is not a registered agent.
    UnknownAgent(String),
    /// The command is only for the owner.
    NotOwner,
    /// A worker tried to save a memory.
    WorkerSave,
    /// The request is refused, with its cause and the way forward.
    Refused(String),
    /// The request is badly written.
    Usage(String),
    /// The request is stopped to ask a question, with the question and the ways forward.
    Stopped(String),
}

impl Error {
    /// How a front end should report this error.
    #[must_use]
    pub fn class(&self) -> Class {
        match self {
            Self::NoHome(_)
            | Self::NewerSchema { .. }
            | Self::OldSqlite { .. }
            | Self::Storage(_)
            | Self::Busy
            | Self::Database(_)
            | Self::Io(_) => Class::Home,
            Self::HomeExists(_)
            | Self::TooSlow
            | Self::UnknownAgent(_)
            | Self::NotOwner
            | Self::WorkerSave
            | Self::Refused(_) => Class::Refused,
            Self::Usage(_) => Class::Usage,
            Self::Stopped(_) => Class::Stopped,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HomeExists(path) => write!(f, "a house already exists in {}", path.display()),
            Self::NewerSchema { found, supported } => write!(
                f,
                "the database has schema version {found} and this program knows up to version {supported}; use a newer program"
            ),
            Self::OldSqlite { found } => write!(
                f,
                "SQLite {found} is too old; version 3.51.3 or later is required"
            ),
            Self::Busy => write!(
                f,
                "the database is busy; another writer held it for too long, try again"
            ),
            Self::TooSlow => write!(
                f,
                "a query ran longer than the time allowed and was stopped; do not retry, tell the owner"
            ),
            Self::Database(error) => write!(f, "database error: {error}"),
            Self::Io(error) => write!(f, "file error: {error}"),
            Self::UnknownAgent(name) => write!(
                f,
                "agent '{name}' is not registered; ask the owner to add it"
            ),
            Self::NotOwner => write!(f, "only the owner can do this; ask the owner"),
            Self::WorkerSave => write!(
                f,
                "a worker does not save memories; leave a note with `kioku jot` and put it in your report instead"
            ),
            Self::NoHome(why)
            | Self::Storage(why)
            | Self::Refused(why)
            | Self::Usage(why)
            | Self::Stopped(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::ConstraintViolation) => {
                Self::Refused(format!("the database refused the change: {error}"))
            }
            Some(ErrorCode::TooBig) => Self::Usage("the text is too long".to_owned()),
            Some(ErrorCode::OperationInterrupted) => Self::TooSlow,
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                Self::Storage("the database file is damaged or is not a database".to_owned())
            }
            _ => Self::Database(error),
        }
    }
}

/// The result type of the core library.
pub type Result<T> = std::result::Result<T, Error>;
