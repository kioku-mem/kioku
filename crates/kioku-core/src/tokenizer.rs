//! The splitter of the search index: a setting of the house that the owner changes.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::guard;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

const CREATE_UNICODE61: &str = "CREATE VIRTUAL TABLE memory_fts USING fts5(title, body, content = 'memory', \
     content_rowid = 'id', tokenize = 'unicode61 remove_diacritics 2')";
const CREATE_TRIGRAM: &str = "CREATE VIRTUAL TABLE memory_fts USING fts5(title, body, content = 'memory', \
     content_rowid = 'id', tokenize = 'trigram remove_diacritics 1')";
const JOT_UNICODE61: &str = "CREATE VIRTUAL TABLE jot_fts USING fts5(text, content = 'jot', \
     content_rowid = 'id', tokenize = 'unicode61 remove_diacritics 2')";
const JOT_TRIGRAM: &str = "CREATE VIRTUAL TABLE jot_fts USING fts5(text, content = 'jot', \
     content_rowid = 'id', tokenize = 'trigram remove_diacritics 1')";
const TASK_UNICODE61: &str = "CREATE VIRTUAL TABLE task_fts USING fts5(title, why, notes, task UNINDEXED, \
     tokenize = 'unicode61 remove_diacritics 2')";
const TASK_TRIGRAM: &str = "CREATE VIRTUAL TABLE task_fts USING fts5(title, why, notes, task UNINDEXED, \
     tokenize = 'trigram remove_diacritics 1')";
const TASK_FILL: &str = "INSERT INTO task_fts (title, why, notes, task) \
     SELECT t.title, t.why, coalesce((SELECT group_concat(text, char(10)) \
     FROM (SELECT text FROM task_note WHERE task = t.id ORDER BY id)), ''), t.id FROM task AS t";

/// How the text of a memory is cut into the pieces that are searched.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tokenizer {
    /// Words, with capitals and accents ignored. It carries no language inside.
    Unicode61,
    /// Pieces of three letters, with capitals and accents ignored. It also finds a language without spaces.
    Trigram,
}

impl Tokenizer {
    /// Every splitter, in the order they are listed to people.
    pub const ALL: [Tokenizer; 2] = [Self::Unicode61, Self::Trigram];

    /// The word stored in the database and shown to people.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unicode61 => "unicode61",
            Self::Trigram => "trigram",
        }
    }

    /// Reads a splitter from its word.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|found| found.as_str() == text)
    }

    /// The list of splitters, ready to show in a message.
    #[must_use]
    pub fn list() -> String {
        Self::ALL.map(Self::as_str).join(" or ")
    }

    fn create_sql(self) -> &'static str {
        match self {
            Self::Unicode61 => CREATE_UNICODE61,
            Self::Trigram => CREATE_TRIGRAM,
        }
    }

    fn jot_sql(self) -> &'static str {
        match self {
            Self::Unicode61 => JOT_UNICODE61,
            Self::Trigram => JOT_TRIGRAM,
        }
    }

    fn task_sql(self) -> &'static str {
        match self {
            Self::Unicode61 => TASK_UNICODE61,
            Self::Trigram => TASK_TRIGRAM,
        }
    }
}

fn rebuild_task_index(conn: &Connection, tokenizer: Tokenizer) -> Result<()> {
    conn.execute_batch("DROP TABLE task_fts")?;
    conn.execute_batch(tokenizer.task_sql())?;
    conn.execute_batch(TASK_FILL)?;
    Ok(())
}

/// Makes the index of the tasks use the splitter of the house, as `align_jot_index` does for the jots.
pub(crate) fn align_task_index(conn: &Connection) -> Result<()> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'search_tokenizer'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match stored.as_deref().and_then(Tokenizer::parse) {
        Some(Tokenizer::Trigram) => rebuild_task_index(conn, Tokenizer::Trigram),
        _ => Ok(()),
    }
}

fn rebuild_jot_index(conn: &Connection, tokenizer: Tokenizer) -> Result<()> {
    conn.execute_batch("DROP TABLE jot_fts")?;
    conn.execute_batch(tokenizer.jot_sql())?;
    conn.execute("INSERT INTO jot_fts (jot_fts) VALUES ('rebuild')", [])?;
    Ok(())
}

/// Makes the index of the jots use the splitter of the house. A house made with the default splitter needs
/// nothing; one that changed it gets its jot index made again.
pub(crate) fn align_jot_index(conn: &Connection) -> Result<()> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'search_tokenizer'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match stored.as_deref().and_then(Tokenizer::parse) {
        Some(Tokenizer::Trigram) => rebuild_jot_index(conn, Tokenizer::Trigram),
        _ => Ok(()),
    }
}

impl Store {
    /// The splitter the house uses.
    ///
    /// # Errors
    /// Returns an error when the setting cannot be read or holds a splitter this program does not know.
    pub fn search_tokenizer(&self) -> Result<Tokenizer> {
        let stored: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'search_tokenizer'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        stored.as_deref().and_then(Tokenizer::parse).ok_or_else(|| {
            Error::Storage("the search splitter of this house is not set".to_owned())
        })
    }

    /// Changes the splitter and rebuilds the whole index in one transaction. Returns how many memories were
    /// indexed again. The owner check is the caller's.
    ///
    /// # Errors
    /// Returns an error when the index cannot be rebuilt; then the old index stays as it was.
    pub fn set_search_tokenizer(&mut self, tokenizer: Tokenizer) -> Result<i64> {
        guard::lift(&mut self.conn)?;
        let done = self.rebuild_index(tokenizer);
        let restored = guard::restore(&mut self.conn);
        let count = done?;
        restored?;
        Ok(count)
    }

    fn rebuild_index(&mut self, tokenizer: Tokenizer) -> Result<i64> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch("DROP TABLE memory_fts")?;
        tx.execute_batch(tokenizer.create_sql())?;
        tx.execute("INSERT INTO memory_fts (memory_fts) VALUES ('rebuild')", [])?;
        rebuild_jot_index(&tx, tokenizer)?;
        rebuild_task_index(&tx, tokenizer)?;
        tx.execute(
            "UPDATE meta SET value = ?1 WHERE key = 'search_tokenizer'",
            [tokenizer.as_str()],
        )?;
        let count = tx.query_row("SELECT count(*) FROM memory", [], |row| row.get(0))?;
        tx.commit()?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitters_are_read_from_their_word_and_nothing_else() {
        assert_eq!(Tokenizer::parse("unicode61"), Some(Tokenizer::Unicode61));
        assert_eq!(Tokenizer::parse("trigram"), Some(Tokenizer::Trigram));
        for other in [
            "",
            "Trigram",
            "porter",
            "klingon",
            "unicode61 remove_diacritics 0",
        ] {
            assert_eq!(Tokenizer::parse(other), None, "{other}");
        }
        assert_eq!(Tokenizer::list(), "unicode61 or trigram");
    }
}
