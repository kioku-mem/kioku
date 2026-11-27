//! Joining two current memories with a "see also" link.

use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory;
use rusqlite::{OptionalExtension, TransactionBehavior};

/// What `link` did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Linked {
    /// The link was made now; the smaller number is first.
    Made(i64, i64),
    /// The two memories were linked already; the smaller number is first.
    Already(i64, i64),
}

impl Store {
    /// Joins two current memories, with no direction and no repetition.
    ///
    /// # Errors
    /// Returns an error when the caller may not write, a number is not usable, or a memory is not current.
    pub fn link(&mut self, caller: &str, first: i64, second: i64) -> Result<Linked> {
        if first == second {
            return Err(Error::Refused(format!(
                "memory #{first} cannot be linked to itself; give two different numbers"
            )));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let agent = crate::agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        chain::require_writer(&agent, "link")?;
        let rows = [
            chain::find(&tx, &agent, first)?,
            chain::find(&tx, &agent, second)?,
        ];
        for row in &rows {
            if row.state != "current" {
                return Err(chain::not_current(&tx, row)?);
            }
            let class = chain::class_of(&tx, &row.drawer)?;
            memory::check_may_write(&agent, &row.drawer, &class)?;
        }
        let (a, b) = (first.min(second), first.max(second));
        let present: Option<i64> = tx
            .query_row(
                "SELECT 1 FROM link WHERE a = ?1 AND b = ?2",
                (a, b),
                |row| row.get(0),
            )
            .optional()?;
        if present.is_some() {
            return Ok(Linked::Already(a, b));
        }
        tx.execute(
            "INSERT INTO link (a, b, agent) VALUES (?1, ?2, ?3)",
            (a, b, caller),
        )?;
        tx.commit()?;
        Ok(Linked::Made(a, b))
    }
}
