//! What a memory just saved names by its title and body, for the answer of `save` and `supersede`: the things of the drawer
//! of the memory and of `home` that the caller sees. It is read, never written.

use crate::agent;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_text::{TextThings, text_names};
use rusqlite::Connection;

/// The drawer of the memory, its class, and its text (the title, a line break and the body), when it is current.
fn memory_text(conn: &Connection, memory: i64) -> Result<(String, DrawerClass, String)> {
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

impl Store {
    /// The things that the title and the body of a memory name for `caller`: the live things of the drawer of the memory and
    /// of `home` that the caller sees, by name or by an alias, as whole words of four letters or more. A name that several of
    /// them share is left out and said apart. Nothing is written.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, the memory is not current, or the database cannot be read.
    pub fn text_names(&self, caller: &str, memory: i64) -> Result<TextThings> {
        let agent = agent::load(&self.conn, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        let (drawer, class, text) = memory_text(&self.conn, memory)?;
        let viewer = MapViewer::new(&agent, class == DrawerClass::Personal);
        text_names(&self.conn, &viewer, &drawer, &text)
    }
}
