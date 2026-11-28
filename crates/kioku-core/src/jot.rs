//! Jots: short notes that any agent may leave. A jot is not a memory: it waits unverified until somebody reviews it.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::memory::{self, DrawerChoice};
use crate::{agent, chain, names};
use rusqlite::TransactionBehavior;

/// The most bytes in a jot.
pub const MAX_JOT_BYTES: usize = 100_000;

/// A jot to leave.
#[derive(Clone, Copy, Debug)]
pub struct NewJot<'a> {
    /// Where it goes.
    pub drawer: DrawerChoice<'a>,
    /// What it says.
    pub text: &'a str,
    /// The job it belongs to, as the launcher gave it, when there is one.
    pub job: Option<&'a str>,
}

/// Where a jot fell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Jotted {
    /// The number of the jot, which is not a number of a memory.
    pub id: i64,
    /// The id of the drawer.
    pub drawer: String,
    /// The job it was kept with, if any.
    pub job: Option<String>,
    /// Whether a job was given that is not a job label, so the jot was kept without it.
    pub job_refused: bool,
}

fn check_text(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::Usage(
            "the jot is empty; write what you found, for example `kioku jot \"the build needs the flag\"`"
                .to_owned(),
        ));
    }
    if text.contains('\0') {
        return Err(Error::Usage(
            "the jot cannot hold a NUL character".to_owned(),
        ));
    }
    if text.len() > MAX_JOT_BYTES {
        return Err(Error::Usage(format!(
            "the jot is too long: it has at most {MAX_JOT_BYTES} bytes"
        )));
    }
    Ok(())
}

impl Store {
    /// Leaves a jot for `caller`. The number, the author, the date and the state are set here and by the
    /// database, never by the caller. A job that is not a job label does not stop the jot: it is left out.
    ///
    /// # Errors
    /// Returns an error when the text is not allowed, the caller is not registered, the drawer is unknown or the
    /// caller may not write in it.
    pub fn jot(&mut self, caller: &str, new: &NewJot<'_>) -> Result<Jotted> {
        check_text(new.text)?;
        let wanted = new.job.filter(|label| !label.is_empty());
        let job = wanted.filter(|label| names::is_job(label));
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let info = agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        let drawer = memory::choose_drawer(&tx, new.drawer)?;
        let class = chain::class_of(&tx, &drawer)?;
        memory::check_may_write(&info, &drawer, &class)?;
        tx.execute(
            "INSERT INTO jot (drawer, author, text, job) VALUES (?1, ?2, ?3, ?4)",
            (&drawer, caller, new.text, job),
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(Jotted {
            id,
            drawer,
            job: job.map(str::to_owned),
            job_refused: wanted.is_some() && job.is_none(),
        })
    }
}
