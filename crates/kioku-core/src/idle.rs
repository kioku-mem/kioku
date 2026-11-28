//! Tasks that stopped moving: the live ones that were not touched for more than a number of days, and the question
//! about them, which is written once until the task moves.
//!
//! Ideas, and the parent that holds them, are not work: they are never listed or asked about.
//!
//! A task moves with anything that happens to it (it is opened, taken, parked, noted, reopened, edited, handed over or
//! moved) and with a memory saved in it. Asking about it does not move it. A jot does not move it either.

use crate::agent::{AgentInfo, AgentKind};
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::search::Scope;
use rusqlite::{Connection, TransactionBehavior};

/// How many days a task must be quiet when the caller does not say.
pub const DEFAULT_DAYS: i64 = 14;
/// The most days a caller may ask for.
pub const MAX_DAYS: i64 = 3650;
/// How many tasks a look shows when the caller does not say.
pub const DEFAULT_LIMIT: usize = 10;
/// The text of the event that records a question; the database accepts no other.
pub const QUESTION: &str = "quiet for a while: is this task dead? close it or leave a note";

const DAY_MILLISECONDS: i64 = 86_400_000;

/// A look at the quiet tasks.
#[derive(Clone, Copy, Debug)]
pub struct IdleTasks<'a> {
    /// Where to look.
    pub scope: Scope<'a>,
    /// A task is quiet when more than this many days passed since it moved.
    pub days: i64,
    /// Whether to write the question for each task that is shown.
    pub mark: bool,
    /// How many tasks to show at most.
    pub limit: usize,
}

/// A quiet task.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdleTask {
    /// The id of the task.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// Its title, as written.
    pub title: String,
    /// Its short name, when it has one.
    pub name: Option<String>,
    /// `open`, `active` or `parked`.
    pub state: String,
    /// The agent that holds it.
    pub holder: Option<String>,
    /// How many whole days it has been quiet.
    pub quiet_days: i64,
    /// When it was asked about already and nobody answered: how many whole days ago.
    pub asked_days: Option<i64>,
}

/// The quiet tasks a look found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Idled {
    /// The drawer that was looked at, or `None` for every drawer.
    pub drawer: Option<String>,
    /// How many tasks are quiet, also the ones that did not fit the limit.
    pub total: usize,
    /// The quiet tasks, the quietest first, up to the limit.
    pub tasks: Vec<IdleTask>,
}

/// Checks the number of days.
///
/// # Errors
/// Returns a usage error when it is not a whole number from 1 to 3650.
pub fn check_days(days: i64) -> Result<()> {
    if (1..=MAX_DAYS).contains(&days) {
        return Ok(());
    }
    Err(Error::Usage(format!(
        "--days must be a whole number from 1 to {MAX_DAYS}"
    )))
}

/// The milliseconds since 1970 that an expression holding a date of the database stands for.
fn millis(date: &str) -> String {
    format!(
        "(CAST(strftime('%s', {date}) AS INTEGER) * 1000 + CAST(substr({date}, 21, 3) AS INTEGER))"
    )
}

fn quiet_tasks_sql() -> String {
    format!(
        "SELECT id, drawer, title, state, holder, {now} - {moved}, \
         CASE WHEN asked IS NULL THEN NULL ELSE {now} - {asked} END, \
         asked IS NOT NULL AND asked > moved, name \
         FROM (SELECT t.id AS id, t.drawer AS drawer, t.title AS title, t.state AS state, t.holder AS holder, t.name AS name, \
             max(t.created_at, \
                 coalesce((SELECT max(e.at) FROM event AS e WHERE e.task = t.id AND e.action <> 'asked'), t.created_at), \
                 coalesce((SELECT max(m.created_at) FROM memory AS m WHERE m.task = t.id), t.created_at)) AS moved, \
             (SELECT max(e.at) FROM event AS e WHERE e.task = t.id AND e.action = 'asked') AS asked \
             FROM task AS t WHERE t.state <> 'closed' AND t.idea = 0 \
             AND (?2 IS NOT NULL OR t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system'))) \
             AND (?2 IS NULL OR t.drawer = ?2) \
             AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) \
                  OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1))) \
         WHERE {now} - {moved} > ?4 \
         AND (NOT (asked IS NOT NULL AND asked > moved) OR {now} - {asked} > ?4) \
         ORDER BY moved, id",
        now = millis("?3"),
        moved = millis("moved"),
        asked = millis("asked"),
    )
}

fn read(
    conn: &Connection,
    agent: &str,
    drawer: Option<&str>,
    (now, days): (&str, i64),
) -> Result<Vec<IdleTask>> {
    let limit_ms = days.saturating_mul(DAY_MILLISECONDS);
    let mut statement = conn.prepare(&quiet_tasks_sql())?;
    let tasks = statement
        .query_map((agent, drawer, now, limit_ms), |row| {
            let quiet: i64 = row.get(5)?;
            let asked: Option<i64> = row.get(6)?;
            let waiting: bool = row.get(7)?;
            Ok(IdleTask {
                id: row.get(0)?,
                drawer: row.get(1)?,
                title: row.get(2)?,
                state: row.get(3)?,
                holder: row.get(4)?,
                quiet_days: quiet.max(0) / DAY_MILLISECONDS,
                asked_days: asked
                    .filter(|_| waiting)
                    .map(|ago| ago.max(0) / DAY_MILLISECONDS),
                name: row.get(8)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(tasks)
}

pub(crate) fn target(
    conn: &Connection,
    agent: &AgentInfo,
    scope: Scope<'_>,
) -> Result<Option<String>> {
    let tied = |id: &str| agent.drawers.is_empty() || agent.drawers.iter().any(|d| d == id);
    match scope {
        Scope::All => Ok(None),
        Scope::Drawer(token) => {
            let id = drawer::resolve(conn, token)?;
            if !tied(&id) {
                return Err(drawer::unknown(token));
            }
            Ok(Some(id))
        }
        Scope::Here(path) => {
            let id = path
                .map(|path| drawer::by_path(conn, path))
                .transpose()?
                .flatten()
                .ok_or_else(|| {
                    Error::Refused(
                        "cannot tell which drawer this folder belongs to; pass --drawer <id> to look at one drawer or --all to look at every drawer"
                            .to_owned(),
                    )
                })?;
            if !tied(&id) {
                return Err(Error::Refused(format!(
                    "agent '{}' is tied to other drawers and cannot look here; pass --drawer <id>",
                    agent.name
                )));
            }
            Ok(Some(id))
        }
    }
}

impl Store {
    /// The hour as the database tells it: the one to give to `idle_tasks` when the look is real.
    ///
    /// # Errors
    /// Returns an error when the database cannot answer.
    pub fn clock(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
                row.get(0)
            })?)
    }

    /// Looks at the live tasks of the drawer or drawers in `request` that did not move for more than the days it
    /// says, as of `now`, and writes the question for each one that is shown unless the look is not marked. A task
    /// that was asked about comes back only when it moved and stood quiet again, or when the days passed again with
    /// no answer. An agent tied to some drawers sees only those. The personal drawer is looked at only when it is
    /// asked for by name.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or is a worker that asks to mark, the drawer cannot be
    /// used, the personal drawer is to be marked by an agent that may not write there, or the days are not allowed.
    pub fn idle_tasks(
        &mut self,
        caller: &str,
        request: &IdleTasks<'_>,
        now: &str,
    ) -> Result<Idled> {
        check_days(request.days)?;
        let agent = self.agent(caller)?;
        if request.mark && agent.kind == AgentKind::Worker {
            return Err(Error::Refused(
                "a worker only looks at the quiet tasks; add --no-mark".to_owned(),
            ));
        }
        let drawer = target(&self.conn, &agent, request.scope)?;
        if request.mark && !agent.personal {
            let class: Option<String> = drawer
                .as_deref()
                .map(|id| {
                    self.conn
                        .query_row("SELECT class FROM drawer WHERE id = ?1", [id], |row| {
                            row.get(0)
                        })
                })
                .transpose()?;
            if class.as_deref() == Some("personal") {
                return Err(Error::Refused(
                    "only the owner and the agents the owner allowed ask about tasks of the personal drawer; look without asking with --no-mark"
                        .to_owned(),
                ));
            }
        }
        let behavior = if request.mark {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        };
        let tx = self.conn.transaction_with_behavior(behavior)?;
        let mut tasks = read(&tx, &agent.name, drawer.as_deref(), (now, request.days))?;
        let total = tasks.len();
        tasks.truncate(request.limit);
        if request.mark {
            for task in &tasks {
                tx.execute(
                    "INSERT INTO event (agent, action, task, detail) VALUES (?1, 'asked', ?2, ?3)",
                    (&agent.name, &task.id, QUESTION),
                )?;
            }
        }
        tx.commit()?;
        Ok(Idled {
            drawer,
            total,
            tasks,
        })
    }
}
