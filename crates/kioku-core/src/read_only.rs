//! Reading with a connection that cannot write: the database itself stops any change while the work runs.

use crate::connection::Store;
use crate::error::Result;
use rusqlite::{Connection, TransactionBehavior};

impl Store {
    /// Runs `work` inside one transaction of a connection that only reads: a statement that writes fails, and the
    /// transaction is never committed. The connection can write again afterwards.
    ///
    /// # Errors
    /// Returns the error of `work`, or an error when the database cannot be read.
    pub fn read_only<T>(&mut self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        self.conn.pragma_update(None, "query_only", true)?;
        let outcome = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(Into::into)
            .and_then(|tx| work(&tx));
        let restored = self.conn.pragma_update(None, "query_only", false);
        let value = outcome?;
        restored?;
        Ok(value)
    }
}
