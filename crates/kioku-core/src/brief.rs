//! The brief of a drawer: the first thing an agent reads when it comes in. It gathers what is alive, where the work
//! was left and what the repository of the drawer did last, reading only; the health and the words are told by
//! the caller.

use crate::agent::{self, AgentInfo};
use crate::brief_extra::Extra;
use crate::brief_layout::{ACTIVE_ROWS, COMMIT_ROWS, OPEN_ROWS, PARKED_ROWS};
use crate::brief_read::{Kind, Look, rows};
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::repo_log;
use crate::search::Scope;
use crate::{brief_areas, brief_decide, brief_last, brief_owner, brief_quiet};
use rusqlite::Connection;

/// A task as a row of the brief.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BriefRow {
    /// The id of the task.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// Its title, as written.
    pub title: String,
    /// The agent that holds it.
    pub holder: Option<String>,
    /// The UTC day it last moved, for an active or a parked task; empty for an open one.
    pub since: String,
    /// The note a parked task was left with.
    pub left: Option<String>,
    /// Whether a take parked it and nobody wrote a note on it: it has no note that says where it was left.
    pub by_take: bool,
}

/// The rows of one section and how many more the section had no room for.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Rows {
    /// The rows that fit.
    pub rows: Vec<BriefRow>,
    /// How many more there are.
    pub more: usize,
}

/// A commit of the repository of a drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Commit {
    /// The first seven letters of its hash.
    pub hash: String,
    /// Its subject, as written.
    pub subject: String,
}

/// What the brief says about the drawer it is of.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawerCard {
    /// The id of the drawer.
    pub id: String,
    /// Its long name.
    pub name: String,
    /// Its aliases, in order.
    pub aliases: Vec<String>,
    /// Its description, when it has one.
    pub description: Option<String>,
    /// The last commits of its repository, newest first.
    pub commits: Vec<Commit>,
}

/// Where the brief was opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Place {
    /// No drawer could be chosen.
    Outside,
    /// The personal drawer, which the brief never opens: it only says how to search it.
    Personal,
    /// One drawer.
    Drawer(DrawerCard),
    /// Every drawer the caller sees, without the personal one.
    Everywhere,
}

/// What a brief gathered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Brief {
    /// The name of the owner of the house, who is told when the health fails.
    pub owner: String,
    /// Where it was opened.
    pub place: Place,
    /// The active tasks.
    pub active: Rows,
    /// The parked tasks.
    pub parked: Rows,
    /// The open tasks.
    pub open: Rows,
    /// The sections that come after the rows of work.
    pub extra: Extra,
}

impl Brief {
    fn without_work(owner: String, place: Place) -> Self {
        Self {
            owner,
            place,
            active: Rows::default(),
            parked: Rows::default(),
            open: Rows::default(),
            extra: Extra::default(),
        }
    }
}

enum Target {
    Outside,
    One(String),
    All,
}

fn choose(conn: &Connection, agent: &AgentInfo, scope: Scope<'_>) -> Result<Target> {
    let tied = |id: &str| agent.drawers.is_empty() || agent.drawers.iter().any(|d| d == id);
    match scope {
        Scope::All => Ok(Target::All),
        Scope::Drawer(token) => Ok(Target::One(drawer::resolve_for(conn, agent, token)?)),
        Scope::Here(path) => {
            let id = path
                .map(|path| drawer::by_path(conn, path))
                .transpose()?
                .flatten();
            Ok(id
                .filter(|id| tied(id))
                .map_or(Target::Outside, Target::One))
        }
    }
}

fn is_personal(conn: &Connection, id: &str) -> Result<bool> {
    let class: String = conn.query_row("SELECT class FROM drawer WHERE id = ?1", [id], |row| {
        row.get(0)
    })?;
    Ok(class == "personal")
}

fn owner_name(conn: &Connection) -> Result<String> {
    Ok(conn.query_row(
        "SELECT name FROM agent WHERE kind = 'owner' ORDER BY name LIMIT 1",
        [],
        |row| row.get(0),
    )?)
}

fn card(store: &Store, conn: &Connection, id: &str) -> Result<DrawerCard> {
    let (name, description): (String, Option<String>) = conn.query_row(
        "SELECT name, description FROM drawer WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let aliases = conn
        .prepare("SELECT alias FROM drawer_alias WHERE drawer = ?1 ORDER BY alias")?
        .query_map([id], |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(DrawerCard {
        id: id.to_owned(),
        name,
        aliases,
        description,
        commits: repo_log::last_commits(conn, store.home(), id, COMMIT_ROWS),
    })
}

impl Store {
    /// Gathers the brief of the drawer that `scope` says, or of the whole house, as `caller` sees it. It only reads,
    /// from one snapshot of the database, and it takes no turn to write. When `scope` is the folder the caller is in
    /// and no drawer belongs to it (or the agent is tied to other drawers) the place is `Outside` and there is no work;
    /// the personal drawer is never read, whoever asks, and its place is `Personal`.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, or the drawer asked for does not exist or is not seen by the
    /// caller, or the database cannot be read.
    pub fn brief(&self, caller: &str, scope: Scope<'_>) -> Result<Brief> {
        let tx = self.conn.unchecked_transaction()?;
        let agent = agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        let owner = owner_name(&tx)?;
        let (place, drawer) = match choose(&tx, &agent, scope)? {
            Target::Outside => return Ok(Brief::without_work(owner, Place::Outside)),
            Target::One(id) if is_personal(&tx, &id)? => {
                return Ok(Brief::without_work(owner, Place::Personal));
            }
            Target::All => (Place::Everywhere, None),
            Target::One(id) => (Place::Drawer(card(self, &tx, &id)?), Some(id)),
        };
        let look = Look {
            caller: &agent.name,
            drawer: drawer.as_deref(),
        };
        let active = rows(&tx, look, Kind::Active, ACTIVE_ROWS)?;
        let parked = rows(&tx, look, Kind::Parked, PARKED_ROWS)?;
        let open = rows(&tx, look, Kind::Open, OPEN_ROWS)?;
        let shown: Vec<&str> = [&active, &parked, &open]
            .iter()
            .flat_map(|section| section.rows.iter().map(|row| row.id.as_str()))
            .collect();
        let (last, last_first) = brief_last::read(&tx, &agent.name, &shown)?;
        let extra = Extra {
            last,
            last_first,
            waiting: brief_owner::waiting(&tx, look)?,
            oks: brief_owner::oks(&tx, look)?,
            areas: brief_areas::read(&tx, look)?,
            mothers: brief_decide::mothers(&tx, look)?,
            stale: brief_decide::stale(&tx, look)?,
            quiet: brief_quiet::read(&tx, &agent, look)?,
        };
        Ok(Brief {
            owner,
            place,
            active,
            parked,
            open,
            extra,
        })
    }
}
