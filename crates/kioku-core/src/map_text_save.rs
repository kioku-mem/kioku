//! Wiring a memory to the things its title and body name, after it is saved: the things of the drawer of the memory and of
//! `home` that the caller sees, each written as a mention in the name of the caller. It never makes a thing.

use crate::agent;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_text::{Catalog, TextThings, mention};
use rusqlite::{Connection, TransactionBehavior};

/// The drawer of the memory, its class, and its text (the title, a line break and the body), when it is current.
pub(crate) fn memory_text(conn: &Connection, memory: i64) -> Result<(String, DrawerClass, String)> {
    let (drawer, class, title, body): (String, String, String, String) = conn
        .query_row(
            "SELECT m.drawer, d.class, m.title, m.body FROM memory AS m JOIN drawer AS d ON d.id = m.drawer \
             WHERE m.id = ?1 AND m.state = 'current'",
            [memory],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|_| Error::Refused(format!("memory #{memory} is not a current memory")))?;
    let class = DrawerClass::from_stored(&class).ok_or_else(|| {
        Error::Storage("a memory is in a drawer of a class that is not known".to_owned())
    })?;
    Ok((drawer, class, format!("{title}\n{body}")))
}

/// The id of the drawer `home`.
pub(crate) fn home(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT id FROM drawer WHERE class = 'home'", [], |row| {
            row.get(0)
        })?,
    )
}

impl Store {
    /// Wires a memory to the things its title and body name, in the name of `caller`: the live things of the drawer of the
    /// memory and of `home` that the caller sees, by name or by an alias, as whole words of four letters or more. A name that
    /// several of them share is left out and said apart. A thing the memory already has a mention of keeps it as it is.
    ///
    /// # Errors
    /// Returns an error, and writes nothing, when the caller is not registered, the memory is not current, or the database
    /// refuses a mention.
    pub fn wire_text(&mut self, caller: &str, memory: i64) -> Result<TextThings> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let agent = agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        let (drawer, class, text) = memory_text(&tx, memory)?;
        let viewer = MapViewer::new(&agent, class == DrawerClass::Personal);
        let home = home(&tx)?;
        let found = Catalog::load(&tx, &viewer, &[&drawer, &home])?.find(&text);
        for thing in &found.named {
            mention(&tx, memory, thing.id, &agent.name)?;
        }
        tx.commit()?;
        Ok(found)
    }
}
