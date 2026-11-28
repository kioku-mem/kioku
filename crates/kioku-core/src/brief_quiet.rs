//! The quiet tasks as the brief tells them: the ones `kioku idle` picks, in its order, and the question written for
//! the ones that are shown. Reading comes first, from the snapshot of the brief; the question is written afterwards,
//! in one turn that looks again at which of them nobody asked yet.

use crate::agent::{AgentInfo, AgentKind};
use crate::brief::{Brief, Place};
use crate::brief_extra::{Pick, Quiet, Tail};
use crate::brief_layout::QUIET_ROWS;
use crate::brief_read::Look;
use crate::connection::Store;
use crate::error::Result;
use crate::idle::{self, DEFAULT_DAYS, IdleTask, QUESTION};
use rusqlite::{Connection, TransactionBehavior};

const CLOCK: &str = "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

fn pick(task: &IdleTask) -> Pick {
    Pick {
        id: task.id.clone(),
        drawer: task.drawer.clone(),
        title: task.title.clone(),
        who: None,
        text: task.quiet_days.to_string(),
    }
}

/// The quiet tasks as the caller is told them: with their lines when the caller writes, only counted when not.
pub(crate) fn read(conn: &Connection, agent: &AgentInfo, look: Look<'_>) -> Result<Quiet> {
    let now: String = conn.query_row(CLOCK, [], |row| row.get(0))?;
    let tasks = idle::read(conn, &agent.name, look.drawer, (&now, DEFAULT_DAYS))?;
    if agent.kind == AgentKind::Worker {
        return Ok(Quiet {
            total: tasks.len(),
            rows: Vec::new(),
            tail: Tail::CountOnly,
            by_another: false,
        });
    }
    Ok(Quiet {
        total: tasks.len(),
        rows: tasks.iter().take(QUIET_ROWS).map(pick).collect(),
        tail: Tail::Ask,
        by_another: false,
    })
}

impl Store {
    /// Writes the question for the quiet tasks the brief shows, the way `kioku idle` writes it, in one turn: it looks
    /// again, with the turn taken, at which of them nobody asked about yet, drops the ones another session asked, writes
    /// the rest and tells the brief what is left. When the turn cannot be taken or anything fails, nothing is written and
    /// the brief says so. A caller that does not write has nothing to write.
    pub fn ask_quiet(&mut self, caller: &str, brief: &mut Brief) {
        let quiet = &mut brief.extra.quiet;
        if quiet.tail != Tail::Ask || quiet.rows.is_empty() {
            return;
        }
        let drawer = match &brief.place {
            Place::Drawer(card) => Some(card.id.as_str()),
            _ => None,
        };
        match self.write_questions(caller, drawer, &quiet.rows) {
            Ok((total, rows)) => {
                quiet.by_another = rows.len() < quiet.rows.len();
                quiet.total = total;
                quiet.rows = rows;
            }
            Err(_) => quiet.tail = Tail::NotWritten,
        }
    }

    fn write_questions(
        &mut self,
        caller: &str,
        drawer: Option<&str>,
        shown: &[Pick],
    ) -> Result<(usize, Vec<Pick>)> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now: String = tx.query_row(CLOCK, [], |row| row.get(0))?;
        let current = idle::read(&tx, caller, drawer, (&now, DEFAULT_DAYS))?;
        let left: Vec<&IdleTask> = current
            .iter()
            .filter(|task| shown.iter().any(|one| one.id == task.id))
            .collect();
        for task in &left {
            tx.execute(
                "INSERT INTO event (agent, action, task, detail) VALUES (?1, 'asked', ?2, ?3)",
                (caller, &task.id, QUESTION),
            )?;
        }
        tx.commit()?;
        Ok((current.len(), left.into_iter().map(pick).collect()))
    }
}
