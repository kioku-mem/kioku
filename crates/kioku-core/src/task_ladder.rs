//! The ladder of a session: the work a task belongs to with its why, the steps next to the task and the decisions of
//! its line. Reading it writes nothing and shows one moment of the database.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::task;
use crate::task_ladder_agreements::{self, LadderAgreement};
use crate::task_ladder_decisions::{self, LadderDecision};
use rusqlite::{Connection, OptionalExtension};

/// The most steps of a work that are listed; the rest are counted.
pub const RUNGS_SHOWN: usize = 60;

/// What keeps the tasks of a query to the drawers the agent sees (`?2` is the agent): an agent tied to some drawers
/// does not see the others.
pub(crate) fn seen(alias: &str) -> String {
    format!(
        "(NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?2) \
         OR {alias}.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?2))"
    )
}

/// The tasks from `?1` up to the top of what the agent sees, with how far each one is from `?1`. Climbing stops at a
/// parent the agent does not see, so nothing of it is told, and below an area: an area is a topic and not a step, so
/// it is never part of the way up.
pub(crate) fn climb() -> String {
    format!(
        "up(id, depth) AS (SELECT ?1, 0 UNION ALL \
         SELECT t.id, up.depth + 1 FROM up JOIN task AS p ON p.id = up.id JOIN task AS t ON t.id = p.parent WHERE t.area = 0 AND {})",
        seen("t")
    )
}

/// A task as a line of the ladder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LadderTask {
    /// The id.
    pub id: String,
    /// The title.
    pub title: String,
    /// `open`, `active`, `parked` or `closed`.
    pub state: String,
    /// `done` or `abandoned` when closed.
    pub result: Option<String>,
    /// Who holds it, or who closed it.
    pub holder: Option<String>,
}

/// The ladder of a task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ladder {
    /// The task where the ladder stands.
    pub rung: String,
    /// The work: the highest task above the rung that the caller sees.
    pub work: LadderTask,
    /// Why the work exists.
    pub why: String,
    /// What the work describes, when it does.
    pub description: Option<String>,
    /// The short name and the id of the area the work hangs from, when it hangs from one that the caller sees.
    pub area: Option<(String, String)>,
    /// The id and title of the task whose children are listed, when there is anything to list.
    pub mother: Option<(String, String)>,
    /// The first children of the mother, the oldest first.
    pub rungs: Vec<LadderTask>,
    /// How many children the mother has that are not listed.
    pub more_rungs: usize,
    /// The rung, when it is one of the children that are not listed.
    pub apart: Option<LadderTask>,
    /// The agreements of the rung and of the live tasks above it.
    pub agreements: Vec<LadderAgreement>,
    /// How many more agreements they have.
    pub more_agreements: usize,
    /// The newest decisions of the line.
    pub decisions: Vec<LadderDecision>,
    /// How many more decisions the line has.
    pub more_decisions: usize,
    /// How many current memories of the line are neither decisions nor the agreements that hold in the rung.
    pub others: usize,
}

const TASK_COLUMNS: &str = "t.id, t.title, t.state, t.result, t.holder";

fn task_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LadderTask> {
    Ok(LadderTask {
        id: row.get(0)?,
        title: row.get(1)?,
        state: row.get(2)?,
        result: row.get(3)?,
        holder: row.get(4)?,
    })
}

fn read_task(conn: &Connection, id: &str) -> Result<(LadderTask, String, Option<String>)> {
    Ok(conn.query_row(
        &format!("SELECT {TASK_COLUMNS}, t.why, t.description FROM task AS t WHERE t.id = ?1"),
        [id],
        |row| Ok((task_from_row(row)?, row.get(5)?, row.get(6)?)),
    )?)
}

/// The mother of the rung and the work above it, when the caller sees them.
fn above(conn: &Connection, agent: &AgentInfo, rung: &str) -> Result<(Option<String>, String)> {
    let mut statement = conn.prepare(&format!(
        "WITH RECURSIVE {} SELECT id, depth FROM up \
         WHERE depth = 1 OR depth = (SELECT max(depth) FROM up) ORDER BY depth",
        climb()
    ))?;
    let found = statement
        .query_map((rung, &agent.name), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mother = found
        .iter()
        .find(|(_, depth)| *depth == 1)
        .map(|(id, _)| id.clone());
    let work = found
        .last()
        .map_or_else(|| rung.to_owned(), |(id, _)| id.clone());
    Ok((mother, work))
}

/// The area that `work` hangs from, as its short name and its id, when the caller sees it.
fn area_of(conn: &Connection, agent: &AgentInfo, work: &str) -> Result<Option<(String, String)>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT p.name, p.id FROM task AS w JOIN task AS p ON p.id = w.parent \
                 WHERE w.id = ?1 AND p.area = 1 AND {}",
                seen("p")
            ),
            (work, &agent.name),
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    row.get(1)?,
                ))
            },
        )
        .optional()?)
}

/// The first children of a task that the caller sees, the oldest first, and how many more it has.
fn children(
    conn: &Connection,
    agent: &AgentInfo,
    mother: &str,
) -> Result<(Vec<LadderTask>, usize)> {
    let wanted = format!("t.parent = ?1 AND {}", seen("t"));
    let mut statement = conn.prepare(&format!(
        "SELECT {TASK_COLUMNS} FROM task AS t WHERE {wanted} ORDER BY t.created_at, t.rowid LIMIT {RUNGS_SHOWN}"
    ))?;
    let listed = statement
        .query_map((mother, &agent.name), task_from_row)?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM task AS t WHERE {wanted}"),
        (mother, &agent.name),
        |row| row.get(0),
    )?;
    let more = usize::try_from(total)
        .unwrap_or(0)
        .saturating_sub(listed.len());
    Ok((listed, more))
}

impl Store {
    /// Reads the ladder of a task for `caller`: its work, the steps next to it and the decisions of its line. It is
    /// read in one transaction, and nothing is written.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, when the task does not exist or is not seen by the caller,
    /// or when the task is an area, which has no ladder.
    pub fn ladder(&self, caller: &str, token: &str) -> Result<Ladder> {
        let agent = self.agent(caller)?;
        let tx = self.conn.unchecked_transaction()?;
        let row = task::find(&tx, &agent, token)?;
        if row.area {
            return Err(Error::Refused(format!(
                "task {id} is an area and not a step, so it has no ladder; see what hangs from it with `kioku show {id}`",
                id = row.id
            )));
        }
        let (mother, work_id) = above(&tx, &agent, &row.id)?;
        let (work, why, description) = read_task(&tx, &work_id)?;
        let area = area_of(&tx, &agent, &work_id)?;
        let parent = mother.unwrap_or_else(|| row.id.clone());
        let (rungs, more_rungs) = children(&tx, &agent, &parent)?;
        let apart = if parent == row.id || rungs.iter().any(|listed| listed.id == row.id) {
            None
        } else {
            Some(read_task(&tx, &row.id)?.0)
        };
        let mother = if rungs.is_empty() && more_rungs == 0 {
            None
        } else {
            let title = if parent == work.id {
                work.title.clone()
            } else {
                read_task(&tx, &parent)?.0.title
            };
            Some((parent, title))
        };
        let line = task_ladder_decisions::read(&tx, &agent, &row.id)?;
        let (agreements, held) = task_ladder_agreements::read(&tx, &agent, &row.id)?;
        Ok(Ladder {
            rung: row.id,
            work,
            why,
            description,
            area,
            mother,
            rungs,
            more_rungs,
            apart,
            more_agreements: held.saturating_sub(agreements.len()),
            agreements,
            decisions: line.decisions,
            more_decisions: line.more,
            others: line.others.saturating_sub(held),
        })
    }
}
