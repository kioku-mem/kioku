//! Opening a new house: the database file, its schema, its drawers and its owner.

use crate::connection::{APPLICATION_ID, Options, Store, check_sqlite_version, configure};
use crate::error::{Error, Result};
use crate::home::{MARK_DIR, database_path};
use crate::{fscheck, guard, migrate, names};
use rusqlite::TransactionBehavior;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::Path;

const SEED_DRAWERS: &str = "\
INSERT INTO drawer (id, name, class, path) VALUES \
('home', 'Home', 'home', '.'), \
('personal', 'Personal', 'personal', NULL), \
('system', 'Internal', 'system', NULL)";

fn create_file(home: &Path) -> Result<()> {
    let dir = home.join(MARK_DIR);
    if let Err(error) = std::fs::create_dir(&dir)
        && error.kind() != ErrorKind::AlreadyExists
    {
        return Err(error.into());
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(database_path(home)) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            Err(Error::HomeExists(home.to_path_buf()))
        }
        Err(error) => Err(error.into()),
    }
}

fn build(home: &Path, owner: &str, options: Options) -> Result<Store> {
    check_sqlite_version(rusqlite::version_number(), rusqlite::version())?;
    let path = database_path(home);
    fscheck::check_file(&path)?;
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
        | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX
        | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut conn = rusqlite::Connection::open_with_flags(&path, flags)?;
    configure(&conn, &options)?;
    conn.pragma_update(None, "application_id", APPLICATION_ID)?;
    migrate::upgrade(&mut conn)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO meta (key, value) VALUES ('house_id', lower(hex(randomblob(16))))",
        [],
    )?;
    tx.execute(SEED_DRAWERS, [])?;
    tx.execute(
        "INSERT INTO agent (name, kind, personal) VALUES (?1, 'owner', 1)",
        [owner],
    )?;
    tx.commit()?;
    guard::install(&mut conn, options.query_timeout)?;
    Ok(Store::from_parts(conn, home.to_path_buf(), options))
}

impl Store {
    /// Opens a new house in `home` with `owner` as its owner.
    ///
    /// # Errors
    /// Returns `HomeExists` when the folder already holds a house, and a usage error when the owner name is
    /// not allowed. When anything fails, the half-made database file is removed.
    pub fn create(home: &Path, owner: &str) -> Result<Self> {
        names::check_agent(owner)?;
        create_file(home)?;
        let built = build(home, owner, Options::default());
        if built.is_err() {
            let db = database_path(home);
            for suffix in ["", "-wal", "-shm"] {
                let mut name = db.clone().into_os_string();
                name.push(suffix);
                std::fs::remove_file(name).ok();
            }
        }
        built
    }
}
