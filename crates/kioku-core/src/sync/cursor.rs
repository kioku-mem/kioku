//! The cursor of an export: how far a node had got in the list of what it knows, and the start of the key it had there.
//! The key is what tells a house that was put back from an old copy: its numbers go on, but they are other rows.

use crate::error::{Error, Result};
use crate::sync::key::is_hex;
use rusqlite::{Connection, OptionalExtension};
use std::fmt;

/// How many digits of the key a cursor carries.
const MARK_DIGITS: usize = 8;

/// A place in the list of what a node knows.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Cursor {
    /// The number of the last row it covers; 0 before the first one.
    pub(crate) seq: i64,
    /// The first digits of the key of that row; empty before the first one.
    mark: String,
}

impl fmt::Display for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.seq == 0 {
            write!(f, "0")
        } else {
            write!(f, "{}-{}", self.seq, self.mark)
        }
    }
}

impl Cursor {
    /// Reads a cursor as an export or `kioku sync status` prints it.
    pub(crate) fn parse(text: &str) -> Result<Self> {
        if text == "0" {
            return Ok(Self::default());
        }
        text.split_once('-')
            .and_then(|(seq, mark)| {
                let seq = seq.parse::<i64>().ok().filter(|seq| *seq > 0)?;
                is_hex(mark, MARK_DIGITS).then(|| Self {
                    seq,
                    mark: mark.to_owned(),
                })
            })
            .ok_or_else(|| {
                Error::Usage(format!(
                    "'{}' is not a cursor: it is 0, or what an export or `kioku sync status` printed, for example 120-0a1b2c3d",
                    text.escape_debug()
                ))
            })
    }

    /// The end of the list of this node.
    pub(crate) fn newest(conn: &Connection) -> Result<Self> {
        Ok(conn
            .query_row(
                "SELECT seq, substr(gid, 1, ?1) FROM sync_row ORDER BY seq DESC LIMIT 1",
                [i64::try_from(MARK_DIGITS).unwrap_or_default()],
                |row| {
                    Ok(Self {
                        seq: row.get(0)?,
                        mark: row.get(1)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default())
    }

    /// Whether this node was once at this cursor.
    pub(crate) fn is_of(&self, conn: &Connection) -> Result<bool> {
        if self.seq == 0 {
            return Ok(true);
        }
        let gid: Option<String> = conn
            .query_row(
                "SELECT gid FROM sync_row WHERE seq = ?1",
                [self.seq],
                |row| row.get(0),
            )
            .optional()?;
        Ok(gid.is_some_and(|gid| gid.starts_with(&self.mark)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_reads_what_it_prints() {
        for text in ["0", "7-0a1b2c3d"] {
            assert_eq!(
                Cursor::parse(text).ok().map(|found| found.to_string()),
                Some(text.to_owned())
            );
        }
    }

    #[test]
    fn a_text_that_is_not_a_cursor_is_a_usage_error() {
        for text in [
            "",
            "7",
            "-1-0a1b2c3d",
            "0-0a1b2c3d",
            "7-0A1B2C3D",
            "7-0a1b",
            "x; ls",
        ] {
            assert!(
                matches!(Cursor::parse(text), Err(Error::Usage(_))),
                "{text}"
            );
        }
    }
}
