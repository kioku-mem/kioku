//! Houses of one owner that cross their memory with packages, for the tests of `kioku sync`.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::house::Temp;
use kioku_core::{AgentKind, DrawerChoice, Kind, NewMemory, Replacement, Store, SyncReport};
use rusqlite::Connection;
use std::error::Error;

pub type Outcome<T> = Result<T, Box<dyn Error>>;

/// One house, in its own folder and with its own database.
pub struct Node {
    pub temp: Temp,
    pub store: Store,
}

impl Node {
    /// A house of `owner` with the agents `ana` and `bo`.
    pub fn of(owner: &str) -> Outcome<Self> {
        let temp = Temp::new()?;
        let mut store = Store::create(temp.path(), owner)?;
        store.add_agent("ana", AgentKind::Agent, false, &[])?;
        store.add_agent("bo", AgentKind::Agent, false, &[])?;
        Ok(Self { temp, store })
    }

    /// A house that begins as a copy of this one, as when a folder is copied to another machine.
    pub fn copied(&self) -> Outcome<Self> {
        let temp = Temp::new()?;
        std::fs::create_dir_all(temp.path().join(".kioku"))?;
        self.sql("PRAGMA wal_checkpoint(TRUNCATE)").ok();
        self.temp
            .raw()?
            .execute("VACUUM INTO ?1", [temp.database().to_string_lossy()])?;
        let store =
            Store::open(&temp.path().join(".kioku")).or_else(|_| Store::open(temp.path()))?;
        Ok(Self { temp, store })
    }

    /// Writes in the database by hand, with its rules on.
    pub fn sql(&self, sql: &str) -> Outcome<()> {
        Ok(self.temp.raw()?.execute_batch(sql)?)
    }

    pub fn save(&mut self, title: &str, body: &str) -> Outcome<i64> {
        self.save_in("home", None, (title, body))
    }

    pub fn save_in(
        &mut self,
        drawer: &str,
        task: Option<&str>,
        (title, body): (&str, &str),
    ) -> Outcome<i64> {
        let drawer = if task.is_some() {
            DrawerChoice::Here(None)
        } else {
            DrawerChoice::Named(drawer)
        };
        Ok(self
            .store
            .save(
                "ana",
                &NewMemory {
                    drawer,
                    kind: Kind::Lesson,
                    title,
                    body,
                    commit: None,
                    origin: None,
                    task,
                    allow_alike: true,
                },
            )?
            .id)
    }

    pub fn replace(&mut self, numbers: &[i64], title: &str) -> Outcome<i64> {
        Ok(self
            .store
            .supersede(
                "ana",
                &Replacement {
                    numbers,
                    kind: None,
                    reason: "it changed",
                    title,
                    body: &format!("The text of {title}"),
                    commit: None,
                },
            )?
            .id)
    }

    pub fn id(&self) -> Outcome<String> {
        Ok(self.store.sync_status("pat")?.node)
    }

    /// The names of the open disputes.
    pub fn disputes(&self) -> Outcome<Vec<String>> {
        Ok(self
            .store
            .sync_status("pat")?
            .disputes
            .into_iter()
            .map(|dispute| dispute.key)
            .collect())
    }

    /// The first column of a query, in the order of its text.
    pub fn column(&self, sql: &str) -> Outcome<Vec<String>> {
        column(&self.temp.raw()?, sql)
    }

    /// What the house holds, said without the numbers that each house gives, to tell whether two houses hold the same.
    pub fn holds(&self) -> Outcome<Vec<String>> {
        let conn = self.temp.raw()?;
        let mut all = Vec::new();
        for sql in HOLDS {
            all.extend(column(&conn, sql)?);
        }
        Ok(all)
    }
}

fn column(conn: &Connection, sql: &str) -> Outcome<Vec<String>> {
    let mut found = conn
        .prepare(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    found.sort();
    Ok(found)
}

const HOLDS: [&str; 9] = [
    "SELECT 'memory ' || concat_ws('|', m.drawer, m.kind, m.title, m.body, m.state, m.owner, m.created_at, m.via, (SELECT title FROM task WHERE id = m.task)) FROM memory AS m",
    "SELECT 'replaced ' || a.title || '>' || b.title || '|' || s.at || s.reason FROM supersession AS s JOIN memory AS a ON a.id = s.old JOIN memory AS b ON b.id = s.new",
    "SELECT 'fork ' || a.title || '>' || b.title FROM sync_fork AS s JOIN memory AS a ON a.id = s.old JOIN memory AS b ON b.id = s.new",
    "SELECT 'task ' || concat_ws('|', t.drawer, t.title, t.why, t.description, t.name, t.done_when, t.area, t.idea, t.debt, t.state, t.holder, t.result, t.close_reason, t.proof, t.stuck, t.created_by, t.created_at, (SELECT title FROM task WHERE id = t.parent)) FROM task AS t",
    "SELECT 'after ' || a.title || '>' || b.title FROM task_after AS o JOIN task AS a ON a.id = o.task JOIN task AS b ON b.id = o.earlier",
    "SELECT 'note ' || concat_ws('|', t.title, n.author, n.text, n.parking, n.created_at) FROM task_note AS n JOIN task AS t ON t.id = n.task",
    "SELECT 'step ' || concat_ws('|', t.title, s.agent, s.action, s.note, s.result, s.at) FROM task_step AS s JOIN task AS t ON t.id = s.task",
    "SELECT 'jot ' || concat_ws('|', author, text, state, reviewed_by, created_at) FROM jot",
    "SELECT 'event ' || concat_ws('|', e.at, e.agent, e.action, m.title, t.title) FROM event AS e LEFT JOIN memory AS m ON m.id = e.memory LEFT JOIN task AS t ON t.id = e.task WHERE e.memory IS NOT NULL OR e.task IS NOT NULL",
];

/// Exports from one node what the other has not received, and imports it there.
pub fn cross(from: &mut Node, to: &mut Node) -> Outcome<SyncReport> {
    let id = from.id()?;
    let since = to
        .store
        .sync_status("pat")?
        .peers
        .into_iter()
        .find(|peer| peer.node == id)
        .map(|peer| peer.received);
    let package = from.store.sync_export("pat", since.as_deref())?;
    Ok(to.store.sync_import("pat", &package.text)?)
}

/// How many new rows an import brought.
pub fn new_rows(report: &SyncReport) -> usize {
    report.rows.iter().map(|row| row.count).sum()
}
