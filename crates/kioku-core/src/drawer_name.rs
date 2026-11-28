//! The long name of a drawer and, with it, an alias.

use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::names;
use rusqlite::TransactionBehavior;

/// The most letters of the long name of a drawer.
pub const MAX_NAME_LETTERS: usize = 200;

/// What naming a drawer did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Named {
    /// The id of the drawer.
    pub id: String,
    /// The long name, as written.
    pub name: String,
    /// The alias given with the name, when there is one.
    pub alias: Option<String>,
}

impl Store {
    /// Gives a drawer a long name and, when `alias` is given, one more alias. Its other aliases stay. Nothing is
    /// changed when any part is refused.
    ///
    /// # Errors
    /// Returns a usage error for a blank name, one of more than 200 letters or an alias that is not allowed, and a
    /// refusal for a drawer that does not exist, the personal drawer and an alias that another drawer has.
    pub fn name_drawer(&mut self, drawer: &str, name: &str, alias: Option<&str>) -> Result<Named> {
        if name.trim().is_empty() || name.chars().count() > MAX_NAME_LETTERS {
            return Err(Error::Usage(format!(
                "the long name of a drawer has 1 to {MAX_NAME_LETTERS} letters and is not blank"
            )));
        }
        if let Some(alias) = alias {
            names::check_drawer(alias)?;
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = drawer::resolve(&tx, drawer)?;
        drawer::refuse_personal(&tx, &id)?;
        if let Some(alias) = alias {
            drawer::refuse_taken(&tx, alias)?;
        }
        tx.execute("UPDATE drawer SET name = ?1 WHERE id = ?2", (name, &id))?;
        if let Some(alias) = alias {
            tx.execute(
                "INSERT INTO drawer_alias (alias, drawer) VALUES (?1, ?2)",
                (alias, &id),
            )?;
        }
        tx.commit()?;
        Ok(Named {
            id,
            name: name.to_owned(),
            alias: alias.map(str::to_owned),
        })
    }
}
