//! Searching memories by words with the full-text index.

use crate::connection::Store;
use crate::error::Result;
use crate::hops::{self, Hop};
use crate::pin;
use crate::search_common::{self, CommonFound};
use crate::search_jots::{self, JotHit};
pub use crate::search_names::Named;
pub use crate::search_neighbours::Neighbour;
use crate::search_personal;
use crate::search_tasks;
use crate::search_terms::expression;
pub use crate::search_terms::{MAX_TERM_LETTERS, MAX_TERMS, PREFIX_LETTERS, Terms, terms};
use crate::search_things;
pub use crate::search_things::{CableKind, ThingBlock};
use crate::task_line::TaskLine;
use crate::{search_names, search_neighbours};

/// How many memories a search shows when the caller does not say.
pub const DEFAULT_LIMIT: usize = 5;
/// The most memories a search may show.
pub const MAX_LIMIT: usize = 1_000;
/// How many letters of a body are read from the database for the common areas; the answer shows fewer.
pub const BODY_LETTERS: usize = 600;
/// How many letters of the bodies a search prints in all; a memory that does not fit comes as its title.
pub const WHOLE_LETTERS: usize = 6_000;
/// How many letters of the body of the first memory a search always prints.
pub const FIRST_LETTERS: usize = 3_000;

/// Where a search looks.
#[derive(Clone, Copy, Debug)]
pub enum Scope<'a> {
    /// The drawer of the folder the caller is in: the path relative to the house, or `None` outside of it.
    Here(Option<&'a str>),
    /// The drawer asked for by id or alias.
    Drawer(&'a str),
    /// Every drawer but the personal one and the internal one.
    All,
}

/// A search to run.
#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    /// The groups to look for, as `terms` returns them: a word, or words joined by signs, which are looked for as a
    /// phrase.
    pub terms: &'a [String],
    /// Where to look.
    pub scope: Scope<'a>,
    /// The task to look in; when there is one, `scope` is not used.
    pub task: Option<&'a str>,
    /// How many memories to return at most.
    pub limit: usize,
}

/// What a search looked in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Searched {
    /// One drawer, asked for by the caller.
    Drawer {
        /// The id of the drawer.
        id: String,
    },
    /// Every drawer but the personal one and the internal one, with the match of a memory of the drawer of the folder
    /// the caller is in counting a quarter better.
    House {
        /// The id of the drawer of the folder, the one that weighs more.
        first: String,
    },
    /// Every drawer but the personal one and the internal one.
    Everywhere,
    /// One task, in whatever drawer it lives.
    Task {
        /// The id of the task.
        id: String,
    },
}

impl Searched {
    /// The two values every query takes for the place searched: 0 and nothing for every drawer, 1 and the id for one
    /// drawer, 2 and the id for one task.
    pub(crate) fn bind(&self) -> (i64, &str) {
        match self {
            Self::Everywhere | Self::House { .. } => (0, ""),
            Self::Drawer { id } => (1, id),
            Self::Task { id } => (2, id),
        }
    }
}

/// A memory found by a search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hit {
    /// The number of the memory.
    pub id: i64,
    /// The type.
    pub kind: String,
    /// The id of the drawer.
    pub drawer: String,
    /// The agent that owns the memory.
    pub owner: String,
    /// `current`, `superseded` or `archived`.
    pub state: String,
    /// When it was saved, in UTC.
    pub created_at: String,
    /// The title, as written.
    pub title: String,
    /// The start of the body, as written.
    pub body: String,
    /// Whether the body goes on after `body`.
    pub body_goes_on: bool,
    /// What lies one hop away, at most five.
    pub hops: Vec<Hop>,
    /// How many more hops there are than `hops` holds.
    pub more_hops: usize,
    /// The things of the map the memory names that the caller sees, at most `search_names::MAX_NAMES`.
    pub names: Vec<Named>,
    /// How many more things it names than `names` holds.
    pub more_names: usize,
    /// For a replaced memory, the memory that counts today.
    pub valid_today: Option<i64>,
    /// For a current memory of another agent, the corrections of it that the caller sees.
    pub corrected: Vec<crate::corrected::Correction>,
    /// The id of the task the memory lives in, if it does.
    pub task: Option<String>,
    /// The paper where the rule of the memory lives, when it is pinned.
    pub pinned: Option<String>,
}

/// The answer to a search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Found {
    /// Where it looked.
    pub searched: Searched,
    /// The things of the map that the words name, at most three, with their cables.
    pub things: Vec<ThingBlock>,
    /// The memories, best first, at most the limit.
    pub hits: Vec<Hit>,
    /// How many more memories match than are in `hits`.
    pub more: usize,
    /// The memories that do not match the words but name a thing of `things`, newest first.
    pub neighbours: Vec<Neighbour>,
    /// The unverified jots that match, apart from the memories, at most the limit.
    pub jots: Vec<JotHit>,
    /// How many more jots match than are in `jots`.
    pub more_jots: usize,
    /// The tasks that match, apart from the memories, at most the limit.
    pub tasks: Vec<TaskLine>,
    /// How many more tasks match than are in `tasks`.
    pub more_tasks: usize,
    /// The memories of the common areas of the drawer that match, apart from the rest.
    pub common: CommonFound,
    /// When nothing was found: how many memories, unverified jots and tasks of the personal drawer match, if the caller
    /// may read them and did not ask for that drawer; 0 otherwise.
    pub personal: usize,
}

/// Reads a search hit from a row of ten columns: number, type, drawer, owner, state, date, title, the start of
/// the body, whether the body goes on, and the task.
pub(crate) fn hit_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Hit> {
    Ok(Hit {
        id: row.get(0)?,
        kind: row.get(1)?,
        drawer: row.get(2)?,
        owner: row.get(3)?,
        state: row.get(4)?,
        created_at: row.get(5)?,
        title: row.get(6)?,
        body: row.get(7)?,
        body_goes_on: row.get(8)?,
        task: row.get(9)?,
        hops: Vec::new(),
        more_hops: 0,
        names: Vec::new(),
        more_names: 0,
        valid_today: None,
        corrected: Vec::new(),
        pinned: None,
    })
}

macro_rules! matching {
    () => {
        "FROM memory_fts JOIN memory AS m ON m.id = memory_fts.rowid \
         WHERE memory_fts MATCH ?1 \
         AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 WHEN 2 THEN m.task = ?3 \
              ELSE m.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
              OR m.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4))"
    };
}

impl Store {
    /// Searches the memories for `caller`. Every registered agent reads what everyone saved, except an agent
    /// tied to some drawers, who does not see the others. The current ones come first; then the best match, with the
    /// title weighing three times the body and the match of a memory of the drawer of the folder, when the search
    /// starts there, counting a quarter better (its score times 1.25); then the newest. The things the words name, the
    /// things each memory names and the memories the map connects come with them.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the drawer cannot be used.
    pub fn search(&self, caller: &str, request: &Search<'_>) -> Result<Found> {
        let agent = self.agent(caller)?;
        let searched = self.search_target(&agent, request.scope, request.task)?;
        let (one, drawer_id) = searched.bind();
        let expression = expression(request.terms, self.search_tokenizer()?);
        let limit = i64::try_from(request.limit).unwrap_or(i64::MAX);
        let letters = i64::try_from(WHOLE_LETTERS).unwrap_or(i64::MAX);
        let first = match &searched {
            Searched::House { first } => first.as_str(),
            _ => "",
        };
        let mut statement = self.conn.prepare(concat!(
            "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, \
             substr(m.body, 1, ?6), length(m.body) > ?6, m.task ",
            matching!(),
            " ORDER BY (m.state <> 'current'), \
             bm25(memory_fts, 3.0, 1.0) * (CASE WHEN m.drawer = ?7 THEN 1.25 ELSE 1.0 END), m.id DESC LIMIT ?5"
        ))?;
        let mut hits = statement
            .query_map(
                (
                    &expression,
                    one,
                    drawer_id,
                    &agent.name,
                    limit,
                    letters,
                    first,
                ),
                hit_from_row,
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let total: i64 = self.conn.query_row(
            concat!("SELECT count(*) ", matching!()),
            (&expression, one, drawer_id, &agent.name),
            |row| row.get(0),
        )?;
        hops::attach(&self.conn, &agent, &mut hits)?;
        crate::corrected::attach(&self.conn, &agent, &mut hits)?;
        pin::attach(&self.conn, &mut hits)?;
        search_names::attach(&self.conn, &agent, &mut hits)?;
        let things = search_things::find(&self.conn, &agent, &searched, request.terms)?;
        let neighbours =
            search_neighbours::find(&self.conn, &agent, &searched, &things, &expression)?;
        let shown = i64::try_from(hits.len()).unwrap_or(i64::MAX);
        let more = usize::try_from(total.saturating_sub(shown)).unwrap_or(0);
        let (jots, more_jots) =
            search_jots::find(&self.conn, &agent, &searched, &expression, limit)?;
        let (tasks, more_tasks) =
            search_tasks::find(&self.conn, &agent, &searched, &expression, limit)?;
        let common = search_common::find(&self.conn, &agent, &searched, &expression, &hits)?;
        let personal = if hits.is_empty()
            && jots.is_empty()
            && tasks.is_empty()
            && common.hits.is_empty()
            && things.is_empty()
            && !matches!(searched, Searched::Task { .. })
        {
            search_personal::count(&self.conn, &agent, &searched, &expression)?
        } else {
            0
        };
        Ok(Found {
            searched,
            things,
            hits,
            more,
            neighbours,
            jots,
            more_jots,
            tasks,
            more_tasks,
            common,
            personal,
        })
    }
}
