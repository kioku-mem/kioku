//! Listing tasks: what is alive in a drawer, in the order of the work, or the tasks of one state.

use crate::agent::AgentInfo;
use crate::brief_decide::{NO_LIVE_CHILDREN, STALE_DECISION};
use crate::brief_owner::FOR_OWNER;
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::search::Scope;
use crate::task_area_list::AreaCard;
use crate::task_line::{TaskLine, line_from_row, select_lines};
use rusqlite::Connection;

/// How many tasks a list shows when the caller does not say.
pub const DEFAULT_LIST_LIMIT: usize = 30;

/// What a list is of.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Looking {
    /// The tasks of work; ideas and the parents of the ideas are left out.
    Work,
    /// Only the ideas.
    Ideas,
    /// The tasks of work touched today, whatever their state; today is the day of the clock in UTC.
    Today,
}

/// A filter that goes alone: the tasks the brief counts in one of its sections.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Only {
    /// No such filter.
    Nothing,
    /// The alive tasks that wait for the owner of the house.
    ForOwner,
    /// The alive tasks that have parts and no part alive.
    NoLiveChildren,
    /// The alive tasks that come from a memory that no longer counts, replaced, copied by another agent or archived.
    StaleDecision,
}

impl Only {
    fn condition(self) -> &'static str {
        match self {
            Self::Nothing => "",
            Self::ForOwner => FOR_OWNER,
            Self::NoLiveChildren => NO_LIVE_CHILDREN,
            Self::StaleDecision => STALE_DECISION,
        }
    }
}

/// A list to read.
#[derive(Clone, Copy, Debug)]
pub struct ListTasks<'a> {
    /// Where to look.
    pub scope: Scope<'a>,
    /// What the list is of.
    pub looking: Looking,
    /// `open`, `active`, `parked` or `closed`; without one, what is not closed; `ready` for the open tasks of work
    /// that wait for nothing.
    pub state: Option<&'a str>,
    /// Only the tasks that this agent holds.
    pub by: Option<&'a str>,
    /// How many tasks to return at most.
    pub limit: usize,
    /// Only the tasks that come from a memory that no longer counts.
    pub old_decision: bool,
    /// A filter that goes alone.
    pub only: Only,
    /// Whether each line says the parent of its task.
    pub parents: bool,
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
    /// The alive areas of the drawer, when the list is the plain one of a drawer: no state, no holder, no ideas and no
    /// old decisions; they are not tasks of the list.
    pub areas: Vec<AreaCard>,
}

pub(crate) const SCOPE: &str = "WHERE (?3 IS NOT NULL OR t.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system'))) \
     AND (?3 IS NULL OR t.drawer = ?3) \
     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1)) \
     AND (?2 IS NULL OR t.holder = ?2)";

/// The part of the filter that is the state: what is not closed, or the state asked for.
const STATE: &str = "(CASE WHEN ?4 IS NULL THEN t.state <> 'closed' ELSE t.state = ?4 END)";

/// A fact of the task with the date of today, or a memory saved in it today; the date is the UTC day of the clock.
const TOUCHED: &str = "(EXISTS (SELECT 1 FROM event AS e WHERE e.task = t.id AND substr(e.at, 1, 10) = strftime('%Y-%m-%d', 'now')) \
     OR EXISTS (SELECT 1 FROM memory AS m WHERE m.task = t.id AND substr(m.created_at, 1, 10) = strftime('%Y-%m-%d', 'now')))";

fn filter(looking: Looking) -> String {
    match looking {
        Looking::Work => format!("{SCOPE} AND t.idea = 0 AND t.area = 0 AND {STATE}"),
        Looking::Ideas => format!("{SCOPE} AND t.idea = 1 AND {STATE}"),
        Looking::Today => {
            format!(
                "{SCOPE} AND t.idea = 0 AND t.area = 0 AND (?4 IS NULL OR t.state = ?4) AND {TOUCHED}"
            )
        }
    }
}

/// What `--old-decision` adds to the filter: the task is pinned to a memory that no longer counts.
const OLD_DECISION: &str = " AND t.decision IN (SELECT id FROM memory WHERE state <> 'current')";

/// What `--ready` adds: nothing it goes after is alive, whether the caller sees it or not.
const NOTHING_TO_WAIT_FOR: &str = " AND NOT EXISTS (SELECT 1 FROM task_after AS a JOIN task AS e ON e.id = a.earlier \
     WHERE a.task = t.id AND e.state <> 'closed')";

const ORDER: &str = "ORDER BY CASE t.state WHEN 'active' THEN 0 WHEN 'parked' THEN 1 WHEN 'open' THEN 2 ELSE 3 END, \
     CASE WHEN t.state = 'closed' THEN -t.step ELSE 0 END, t.created_at, t.id LIMIT ?5";

/// The drawer a scope names for `agent`, or `None` for every drawer.
///
/// # Errors
/// Returns an error when the drawer is not known, the agent is tied to other drawers, or the folder is in none.
pub(crate) fn resolve_scope(
    conn: &Connection,
    agent: &AgentInfo,
    scope: Scope<'_>,
) -> Result<Option<String>> {
    let tied = |id: &str| agent.drawers.is_empty() || agent.drawers.iter().any(|d| d == id);
    Ok(match scope {
        Scope::All => None,
        Scope::Drawer(token) => Some(drawer::resolve_for(conn, agent, token)?),
        Scope::Here(path) => {
            let id = path
                .map(|path| drawer::by_path(conn, path))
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
    })
}

impl Store {
    /// Lists tasks for `caller`. Active ones come first, then parked and then open ones; closed ones come newest
    /// first. An agent tied to some drawers sees only those.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, the drawer cannot be used or the agent named is not
    /// registered.
    pub fn list_tasks(&self, caller: &str, list: &ListTasks<'_>) -> Result<Listed> {
        let agent = self.agent(caller)?;
        let drawer = resolve_scope(&self.conn, &agent, list.scope)?;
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
        let mut filter = filter(list.looking);
        if list.old_decision {
            filter.push_str(OLD_DECISION);
        }
        if ready {
            filter.push_str(NOTHING_TO_WAIT_FOR);
        }
        if list.only != Only::Nothing {
            filter.push_str(" AND ");
            filter.push_str(list.only.condition());
        }
        let mut statement = self
            .conn
            .prepare(&select_lines(&format!("{filter} {ORDER}")))?;
        let lines = statement
            .query_map((&agent.name, list.by, &drawer, state, limit), line_from_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let total: i64 = self.conn.query_row(
            &format!("SELECT count(*) FROM task AS t {filter}"),
            (&agent.name, list.by, &drawer, state),
            |row| row.get(0),
        )?;
        let more = usize::try_from(total)
            .unwrap_or(0)
            .saturating_sub(lines.len());
        let plain = list.looking == Looking::Work
            && list.state.is_none()
            && list.by.is_none()
            && !list.old_decision
            && list.only == Only::Nothing;
        let areas = match drawer.as_deref().filter(|_| plain) {
            Some(id) => crate::task_area_list::read(&self.conn, &agent.name, Some(id), false)?,
            None => Vec::new(),
        };
        Ok(Listed {
            drawer,
            lines,
            more,
            areas,
        })
    }
}
