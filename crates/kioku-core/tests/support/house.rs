//! A throwaway house for tests of the core library.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use kioku_core::{AgentKind, DrawerChoice, Kind, NewMemory, Store};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

pub type TestResult = Result<(), Box<dyn Error>>;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A temporary folder that holds a house and is removed when dropped.
pub struct Temp {
    root: PathBuf,
}

impl Temp {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("kioku-core-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&root)?;
        Ok(Self {
            root: std::fs::canonicalize(&root)?,
        })
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn database(&self) -> PathBuf {
        self.root.join(".kioku").join("kioku.db")
    }

    /// A raw connection that skips every rule of the program.
    pub fn raw(&self) -> Result<rusqlite::Connection, Box<dyn Error>> {
        let conn = rusqlite::Connection::open(self.database())?;
        conn.pragma_update(None, "foreign_keys", true)?;
        Ok(conn)
    }

    /// Opens a house with owner `pat`, agents `ana` and `bo`, and one saved memory by `ana`.
    pub fn house(&self) -> Result<Store, Box<dyn Error>> {
        let mut store = Store::create(&self.root, "pat")?;
        store.add_agent("ana", AgentKind::Agent, false, &[])?;
        store.add_agent("bo", AgentKind::Agent, false, &[])?;
        store.save(
            "ana",
            &NewMemory {
                drawer: DrawerChoice::Named("home"),
                kind: Kind::Lesson,
                title: "First title",
                body: "First body",
                commit: None,
                origin: None,
                task: None,
                allow_alike: false,
            },
        )?;
        Ok(store)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}
