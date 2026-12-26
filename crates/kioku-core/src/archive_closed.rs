//! Putting away what the closed tasks left behind: their memories of kind task are archived and their pending jots are
//! discarded, by the rule that the database keeps when a task is closed.

use crate::connection::Store;
use crate::error::Result;
use crate::memory_index;
use crate::relocate::writer;
use rusqlite::{Connection, TransactionBehavior};

/// What the closed tasks of a drawer left to put away.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosedLeftovers {
    /// The drawer.
    pub drawer: String,
    /// How many memories are archived.
    pub memories: i64,
    /// How many jots are discarded.
    pub jots: i64,
}

const LEFTOVERS: &str = "SELECT drawer, sum(kind = 'memory'), sum(kind = 'jot') FROM ( \
         SELECT drawer, 'memory' AS kind FROM memory_to_archive \
         UNION ALL SELECT j.drawer, 'jot' FROM jot AS j JOIN task AS t ON t.id = j.task \
         WHERE j.state = 'unverified' AND t.state = 'closed' \
     ) GROUP BY drawer ORDER BY drawer";

fn leftovers(conn: &Connection) -> Result<Vec<ClosedLeftovers>> {
    let rows = conn
        .prepare(LEFTOVERS)?
        .query_map([], |row| {
            Ok(ClosedLeftovers {
                drawer: row.get(0)?,
                memories: row.get(1)?,
                jots: row.get(2)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Archives the memories that the closed tasks left current. Only for a crossing, which writes with the triggers off.
pub(crate) fn sweep(conn: &Connection) -> Result<()> {
    let numbers = conn
        .prepare_cached("SELECT id FROM memory_to_archive ORDER BY id")?
        .query_map([], |row| row.get(0))?
        .collect::<std::result::Result<Vec<i64>, _>>()?;
    for number in numbers {
        memory_index::pass(conn, number, "current", "archived")?;
    }
    Ok(())
}

impl Store {
    /// Says what the closed tasks left to put away in each drawer, without changing anything.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn closed_leftovers(&self) -> Result<Vec<ClosedLeftovers>> {
        leftovers(&self.conn)
    }

    /// Puts away what the closed tasks left, in one transaction, and says what it was in each drawer. The jots are
    /// discarded in the name of `caller`, or of the owner when nobody is declared. A second time there is nothing.
    ///
    /// # Errors
    /// Returns an error when the caller is unknown or the database refuses the change; then nothing is changed.
    pub fn archive_closed(&mut self, caller: Option<&str>) -> Result<Vec<ClosedLeftovers>> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let info = writer(&tx, caller)?;
        let found = leftovers(&tx)?;
        tx.execute(
            "UPDATE memory SET state = 'archived' WHERE id IN (SELECT id FROM memory_to_archive)",
            [],
        )?;
        tx.execute(
            "UPDATE jot SET state = 'discarded', reviewed_by = ?1 \
             WHERE state = 'unverified' AND task IN (SELECT id FROM task WHERE state = 'closed')",
            [&info.name],
        )?;
        tx.commit()?;
        Ok(found)
    }
}
