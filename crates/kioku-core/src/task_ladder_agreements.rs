//! The agreements that hold where the ladder stands: the ones of the rung first and then the ones of the live tasks above
//! it. They belong to the task, so every session that works on it finds them, also after its chat was summarized.

use crate::agent::AgentInfo;
use crate::error::Result;
use crate::task_agreement::{is_agreement, key_of};
use crate::task_ladder::{climb, seen};
use rusqlite::Connection;

/// The most agreements that a ladder shows; the rest are counted.
pub const AGREEMENTS_SHOWN: usize = 10;

/// An agreement that holds in the rung.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LadderAgreement {
    /// The number of its memory.
    pub number: i64,
    /// The task it belongs to.
    pub task: String,
    /// Its key.
    pub key: String,
    /// What was agreed.
    pub text: String,
}

/// The agreements of `rung` and of what is above it, the nearest and then the newest first, and how many there are.
pub(crate) fn read(
    conn: &Connection,
    agent: &AgentInfo,
    rung: &str,
) -> Result<(Vec<LadderAgreement>, usize)> {
    let mut all = conn
        .prepare(&format!(
            "WITH RECURSIVE {} SELECT m.id, m.task, m.title, m.body \
             FROM up JOIN task AS t ON t.id = up.id JOIN memory AS m ON m.task = t.id \
             WHERE t.state <> 'closed' AND m.state = 'current' AND m.kind <> 'decision' AND {} AND {} \
             ORDER BY up.depth, m.id DESC",
            climb(),
            is_agreement("m"),
            seen("m")
        ))?
        .query_map((rung, &agent.name), |row| {
            let title: String = row.get(2)?;
            Ok(LadderAgreement {
                number: row.get(0)?,
                task: row.get(1)?,
                key: key_of(&title).to_owned(),
                text: row.get(3)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total = all.len();
    all.truncate(AGREEMENTS_SHOWN);
    Ok((all, total))
}
