//! Pinning a memory to the paper where the rule it holds lives.

use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::render::shell_word;
use crate::search::Hit;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// The most letters in a paper.
pub const MAX_PAPER_LETTERS: usize = 200;

/// What a pin made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pinned {
    /// The number of the memory.
    pub id: i64,
    /// The paper where its rule lives now.
    pub paper: String,
    /// The paper where it lived before, when it was pinned elsewhere.
    pub was: Option<String>,
}

/// One time a memory was pinned, as the history of a memory tells it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinEvent {
    /// The memory that was pinned.
    pub memory: i64,
    /// The agent that pinned it.
    pub agent: String,
    /// When, in UTC.
    pub at: String,
    /// The paper it was pinned to.
    pub paper: String,
}

/// Checks that a paper is one line of at most 200 letters that is not blank.
///
/// # Errors
/// Returns a usage error that says what a paper is when it is not.
pub fn check_paper(paper: &str) -> Result<()> {
    let one_line = !paper.contains(['\n', '\r', '\0']);
    if paper.trim().is_empty() || !one_line || paper.chars().count() > MAX_PAPER_LETTERS {
        return Err(Error::Usage(format!(
            "a paper is one line of 1 to {MAX_PAPER_LETTERS} letters, for example docs/rules.md"
        )));
    }
    Ok(())
}

/// The paper where a memory lives now, or `None` when it is not pinned.
pub(crate) fn paper_of(conn: &Connection, memory: i64) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT paper FROM pin WHERE memory = ?1 ORDER BY id DESC LIMIT 1",
            [memory],
            |row| row.get(0),
        )
        .optional()?)
}

/// Says in each hit where its memory lives, when it is pinned.
pub(crate) fn attach(conn: &Connection, hits: &mut [Hit]) -> Result<()> {
    for hit in hits {
        hit.pinned = paper_of(conn, hit.id)?;
    }
    Ok(())
}

/// Every time one of `memories` was pinned, the oldest first.
pub(crate) fn events_of(conn: &Connection, memories: &[i64]) -> Result<Vec<PinEvent>> {
    let mut statement = conn.prepare(
        "SELECT id, memory, agent, at, detail FROM event WHERE action = 'pinned' AND memory = ?1",
    )?;
    let mut found: Vec<(i64, PinEvent)> = Vec::new();
    for memory in memories {
        let rows = statement
            .query_map([memory], |row| {
                Ok((
                    row.get(0)?,
                    PinEvent {
                        memory: row.get(1)?,
                        agent: row.get(2)?,
                        at: row.get(3)?,
                        paper: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    },
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        found.extend(rows);
    }
    found.sort_by_key(|(id, _)| *id);
    Ok(found.into_iter().map(|(_, event)| event).collect())
}

impl Store {
    /// Pins the memory `number` of `caller` to `paper`. Pinning a memory again changes its paper.
    ///
    /// # Errors
    /// Returns an error, and writes nothing, when the paper is not allowed, the caller is a worker, the memory is
    /// not seen, is not current, is of another agent, or already lives in that paper.
    pub fn pin_memory(&mut self, caller: &str, number: i64, paper: &str) -> Result<Pinned> {
        check_paper(paper)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let agent = crate::agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        chain::require_writer(&agent, "pin")?;
        let row = chain::find(&tx, &agent, number)?;
        if row.state == "superseded" {
            let now = chain::today(&tx, number)?;
            return Err(Error::Refused(format!(
                "memory #{number} is superseded; pin the one that counts today: kioku pin {now} {}",
                shell_word(paper)
            )));
        }
        if row.state != "current" {
            return Err(Error::Refused(format!(
                "memory #{number} is {}; only a current memory is pinned",
                row.state
            )));
        }
        if row.owner != caller {
            return Err(Error::Refused(format!(
                "memory #{number} is owned by {}; only its owner pins it; to pin a copy of your own, adopt it with `kioku adopt {number}` and pin the copy with `kioku pin <number of the copy> <paper>`",
                row.owner
            )));
        }
        let was = paper_of(&tx, number)?;
        if was.as_deref() == Some(paper) {
            return Err(Error::Refused(format!(
                "memory #{number} already lives in that paper; give another paper to change it"
            )));
        }
        tx.execute(
            "INSERT INTO pin (memory, paper, agent) VALUES (?1, ?2, ?3)",
            (number, paper, caller),
        )?;
        tx.commit()?;
        Ok(Pinned {
            id: number,
            paper: paper.to_owned(),
            was,
        })
    }
}
