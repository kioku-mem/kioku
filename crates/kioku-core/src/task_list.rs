//! Listing tasks: what is alive in a drawer, in the order of the work, or the tasks of one state.

use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::search::Scope;
use crate::task_line::{TaskLine, line_from_row, select_lines};

/// How many tasks a list shows when the caller does not say.
pub const DEFAULT_LIST_LIMIT: usize = 30;

/// A list to read.
#[derive(Clone, Copy, Debug)]
pub struct ListTasks<'a> {
    /// Where to look.
    pub scope: Scope<'a>,
    /// `open`, `active`, `parked` or `closed`; without one, what is not closed; `ready` for the open tasks that wait
    /// for nothing.
    pub state: Option<&'a str>,
    /// Only the tasks that this agent holds.
    pub by: Option<&'a str>,
    /// How many tasks to return at most.
    pub limit: usize,
}

/// The tasks a list found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listed {
    /// The drawer that was read, or `None` for every drawer.
    pub drawer: Option<String>,
    /// The tasks, up to the limit.
    pub lines: Vec<TaskLine>,
    /// How many more there are than the limit let through.
    pub more: usize,
}

const FILTER: &str = "WHERE (?3 IS NOT NULL OR t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system'))) \
     AND (?3 IS NULL OR t.drawer = ?3) \
     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1)) \
     AND (?2 IS NULL OR t.holder = ?2) \
     AND (CASE WHEN ?4 IS NULL THEN t.state <> 'closed' ELSE t.state = ?4 END)";

/// What `--ready` adds: nothing it goes after is alive, whether the caller sees it or not.
const NOTHING_TO_WAIT_FOR: &str = " AND NOT EXISTS (SELECT 1 FROM task_after AS a JOIN task AS e ON e.id = a.earlier \
     WHERE a.task = t.id AND e.state <> 'closed')";

const ORDER: &str = "ORDER BY CASE t.state WHEN 'active' THEN 0 WHEN 'parked' THEN 1 WHEN 'open' THEN 2 ELSE 3 END, \
     CASE WHEN t.state = 'closed' THEN -t.step ELSE 0 END, t.created_at, t.id LIMIT ?5";

impl Store {
    /// Lists tasks for `caller`. Active ones come first, then parked and then open ones; closed ones come newest
    /// first. An agent tied to some drawers sees only those.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, the drawer cannot be used or the agent named is not
    /// registered.
    pub fn list_tasks(&self, caller: &str, list: &ListTasks<'_>) -> Result<Listed> {
        let agent = self.agent(caller)?;
        let tied = |id: &str| agent.drawers.is_empty() || agent.drawers.iter().any(|d| d == id);
        let drawer = match list.scope {
            Scope::All => None,
            Scope::Drawer(token) => {
                let id = drawer::resolve(&self.conn, token)?;
                if !tied(&id) {
                    return Err(drawer::unknown(token));
                }
                Some(id)
            }
            Scope::Here(path) => {
                let id = path
                    .map(|path| drawer::by_path(&self.conn, path))
                    .transpose()?
                    .flatten()
                    .ok_or_else(|| {
                        Error::Refused(
                            "cannot tell which drawer this folder belongs to; pass --drawer <id> to list one drawer or --all to list every drawer"
                                .to_owned(),
                        )
                    })?;
                if !tied(&id) {
                    return Err(Error::Refused(format!(
                        "agent '{}' is tied to other drawers and cannot list here; pass --drawer <id>",
                        agent.name
                    )));
                }
                Some(id)
            }
        };
        if let Some(by) = list.by {
            let names: Vec<String> = self.agents()?.into_iter().map(|a| a.name).collect();
            if !names.iter().any(|name| name == by) {
                return Err(Error::Refused(format!(
                    "there is no agent '{}'; the agents are: {}",
                    crate::render::escape_line(by),
                    names.join(", ")
                )));
            }
        }
        let limit = i64::try_from(list.limit).unwrap_or(i64::MAX);
        let ready = list.state == Some("ready");
        let state = if ready { Some("open") } else { list.state };
        let waiting = if ready { NOTHING_TO_WAIT_FOR } else { "" };
        let mut statement = self
            .conn
            .prepare(&select_lines(&format!("{FILTER}{waiting} {ORDER}")))?;
        let lines = statement
            .query_map((&agent.name, list.by, &drawer, state, limit), line_from_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let total: i64 = self.conn.query_row(
            &format!("SELECT count(*) FROM task AS t {FILTER}{waiting}"),
            (&agent.name, list.by, &drawer, state),
            |row| row.get(0),
        )?;
        let more = usize::try_from(total)
            .unwrap_or(0)
            .saturating_sub(lines.len());
        Ok(Listed {
            drawer,
            lines,
            more,
        })
    }
}
