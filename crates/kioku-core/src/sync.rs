//! Crossing the memory with other nodes: each one is a house of the same owner in another machine, with no server between
//! them. A node exports what it learned after a cursor, another one imports it, and what both changed apart is kept on
//! both sides as a dispute.

mod apply;
mod chain;
mod checks;
mod cursor;
mod dispute;
mod drawers;
mod fields;
mod import;
mod insert;
mod insert_items;
mod json;
mod json_read;
mod kept;
mod key;
mod package;
mod part;
mod read;
mod read_log;
mod row;
mod scan;
mod types;
mod version;

pub use types::{SyncDispute, SyncPackage, SyncPeer, SyncReport, SyncRow, SyncStatus};

use crate::agent::{AgentInfo, AgentKind};
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::{agent, guard};
use cursor::Cursor;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use std::time::Duration;

/// How long a crossing may run: the first one of a big house reads and writes all of it.
const CROSSING_TIME: Duration = Duration::from_mins(15);

/// Only who reads and writes every drawer crosses the memory, because a package has all of them.
fn require(conn: &Connection, caller: &str) -> Result<AgentInfo> {
    let info = agent::require(conn, caller)?;
    if info.kind == AgentKind::Worker || !info.personal || !info.drawers.is_empty() {
        return Err(Error::Refused(format!(
            "a package has every drawer, the personal one too, so only the owner and the agents that may use all of them sync; '{}' may not; ask the owner",
            info.name
        )));
    }
    Ok(info)
}

/// Says that a refusal left the house as it was, when it does not say it.
fn nothing_imported(error: Error) -> Error {
    match error {
        Error::Refused(why) if !why.contains("nothing was imported") => {
            Error::Refused(format!("{why}; nothing was imported"))
        }
        other => other,
    }
}

impl Store {
    /// Runs `work` in one transaction that may take as long as a crossing needs.
    fn crossing<T>(
        &mut self,
        caller: &str,
        rules: bool,
        work: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        require(&self.conn, caller)?;
        guard::install(&mut self.conn, CROSSING_TIME)?;
        let quiet = self
            .conn
            .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, rules);
        let done = quiet.map_err(Error::from).and_then(|_| {
            let tx = self
                .conn
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let value = work(&tx)?;
            tx.commit()?;
            Ok(value)
        });
        let restored = self
            .conn
            .set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER, true);
        let guard_back = guard::install(&mut self.conn, self.options.query_timeout);
        let value = done?;
        restored?;
        guard_back?;
        Ok(value)
    }

    /// How this node stands with the others: its id, the nodes it knows and the open disputes. It only reads.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync or the house cannot be read.
    pub fn sync_status(&self, caller: &str) -> Result<SyncStatus> {
        require(&self.conn, caller)?;
        let peers = self
            .conn
            .prepare("SELECT node, remote, received, received_at, sent, sent_at FROM sync_peer ORDER BY node")?
            .query_map([], |row| {
                Ok(SyncPeer {
                    node: row.get(0)?,
                    remote: row.get(1)?,
                    received: row.get(2)?,
                    received_at: row.get(3)?,
                    sent: row.get(4)?,
                    sent_at: row.get(5)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(SyncStatus {
            node: package::node_id(&self.conn)?,
            cursor: Cursor::newest(&self.conn)?.to_string(),
            peers,
            disputes: dispute::open(&self.conn)?,
        })
    }

    /// Writes the package of what this node learned after the cursor `since`, or of everything without one. A cursor that
    /// is not of this node gives everything too, and says so.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync or `since` is not a cursor.
    pub fn sync_export(&mut self, caller: &str, since: Option<&str>) -> Result<SyncPackage> {
        self.sync_export_but(caller, since, None)
    }

    /// Writes a package as `sync_export` does, without the rows between the two cursors of `skip`: the ones that the other
    /// node has just sent.
    ///
    /// # Errors
    /// The errors of `sync_export`.
    pub fn sync_export_but(
        &mut self,
        caller: &str,
        since: Option<&str>,
        skip: Option<(&str, &str)>,
    ) -> Result<SyncPackage> {
        let asked = Cursor::parse(since.unwrap_or("0"))?;
        let skip = skip
            .map(|(from, to)| Ok::<_, Error>((Cursor::parse(from)?.seq, Cursor::parse(to)?.seq)))
            .transpose()?
            .unwrap_or_default();
        self.crossing(caller, true, |conn| {
            scan::scan(conn)?;
            let whole_instead = !asked.is_of(conn)?;
            let since = if whole_instead {
                Cursor::default()
            } else {
                asked
            };
            let (text, rows) = package::write(conn, &since, skip)?;
            Ok(SyncPackage {
                text,
                rows,
                since: since.to_string(),
                cursor: Cursor::newest(conn)?.to_string(),
                whole_instead,
            })
        })
    }

    /// Brings a package of another node: everything it has that this house does not, in one transaction, or nothing.
    /// Bringing it twice changes nothing the second time.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync, the package is cut, damaged or of another format, it comes from this
    /// same node or from a house of another owner, or it starts after what this house has received from that node.
    pub fn sync_import(&mut self, caller: &str, text: &str) -> Result<SyncReport> {
        require(&self.conn, caller)?;
        package::read(text)
            .and_then(|package| self.crossing(caller, false, |conn| import::import(conn, &package)))
            .map_err(nothing_imported)
    }

    /// Whether a package starts after what this house has received from the node that made it, as when another node answers
    /// where one was: it would be refused, and a package without a cursor is not.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync or the house cannot be read.
    pub fn sync_leaves_gap(&self, caller: &str, text: &str) -> Result<bool> {
        require(&self.conn, caller)?;
        let Some((node, since)) = package::origin(text) else {
            return Ok(false);
        };
        Ok(since.seq > import::received(&self.conn, &node)?.seq)
    }

    /// Writes down how a node is reached and, when something was sent to it, up to where it has received.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync or the house cannot be written.
    pub fn sync_reached(
        &mut self,
        caller: &str,
        node: &str,
        remote: &str,
        (received, sent): (Option<&str>, Option<&str>),
    ) -> Result<()> {
        for cursor in [received, sent].into_iter().flatten() {
            Cursor::parse(cursor)?;
        }
        self.crossing(caller, true, |conn| {
            conn.execute(
                "UPDATE sync_peer SET remote = NULL WHERE remote = ?1 AND node <> ?2",
                (remote, node),
            )?;
            conn.execute(
                "UPDATE sync_peer SET remote = ?2, received = coalesce(?3, received), sent = coalesce(?4, sent), \
                 sent_at = CASE WHEN ?4 IS NULL THEN sent_at ELSE strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END WHERE node = ?1",
                (node, remote, received, sent),
            )?;
            Ok(())
        })
    }

    /// The cursor up to which this node has received from the node that was reached at `remote`; `0` for one never reached.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync, the house cannot be read or what it holds is not a cursor.
    pub fn sync_received(&self, caller: &str, remote: &str) -> Result<String> {
        require(&self.conn, caller)?;
        let text: Option<String> = self
            .conn
            .query_row(
                "SELECT received FROM sync_peer WHERE remote = ?1",
                [remote],
                |row| row.get(0),
            )
            .optional()?;
        // It goes in a line that a shell runs in the other machine, so nothing but a cursor leaves here.
        Ok(Cursor::parse(text.as_deref().unwrap_or("0"))?.to_string())
    }

    /// Closes a dispute leaving everything as it is in this house; the other nodes learn it in the next crossing.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync or there is no open dispute with that name.
    pub fn sync_settle(&mut self, caller: &str, name: &str) -> Result<SyncDispute> {
        self.crossing(caller, true, |conn| {
            scan::scan(conn)?;
            dispute::settle(conn, caller, name)
        })
    }

    /// Gives this house a new id of node, for a house that began as a copy of another one. It forgets the other nodes, so
    /// the next crossing with each is whole.
    ///
    /// # Errors
    /// Returns an error when the caller may not sync or the house cannot be written.
    pub fn sync_new_node(&mut self, caller: &str) -> Result<String> {
        self.crossing(caller, true, |conn| {
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('node_id', lower(hex(randomblob(16)))) \
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [],
            )?;
            conn.execute("DELETE FROM sync_peer", [])?;
            package::node_id(conn)
        })
    }
}
