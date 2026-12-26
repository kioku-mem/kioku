//! Searching memories by where they came from.

use crate::connection::Store;
use crate::error::Result;
use crate::search::{BODY_LETTERS, Found, Scope, hit_from_row};

impl Store {
    /// Searches the memories whose origin is exactly `origin`, in any drawer unless one is asked for, but never in
    /// the personal drawer or the internal one, or only in the task `task` when there is one. The current memories
    /// come first, then the newest.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the drawer cannot be used.
    pub fn search_origin(
        &self,
        caller: &str,
        origin: &str,
        scope: Scope<'_>,
        task: Option<&str>,
        limit: usize,
    ) -> Result<Found> {
        let agent = self.agent(caller)?;
        let searched = self.search_target(&agent, scope, task)?;
        let (one, drawer_id) = searched.bind();
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let letters = i64::try_from(BODY_LETTERS).unwrap_or(i64::MAX);
        let mut statement = self.conn.prepare(
            "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, \
             substr(m.body, 1, ?6), length(m.body) > ?6, m.task \
             FROM memory AS m WHERE m.origin = ?1 \
             AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 WHEN 2 THEN m.task = ?3 \
                  ELSE m.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
             AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
                  OR m.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4)) \
             ORDER BY (m.state <> 'current'), m.id DESC LIMIT ?5",
        )?;
        let mut hits = statement
            .query_map(
                (origin, one, drawer_id, &agent.name, limit, letters),
                hit_from_row,
            )?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let total: i64 = self.conn.query_row(
            "SELECT count(*) FROM memory AS m WHERE m.origin = ?1 \
             AND (CASE ?2 WHEN 1 THEN m.drawer = ?3 WHEN 2 THEN m.task = ?3 \
                  ELSE m.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system')) END) \
             AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?4) \
                  OR m.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?4))",
            (origin, one, drawer_id, &agent.name),
            |row| row.get(0),
        )?;
        crate::hops::attach(&self.conn, &agent, &mut hits)?;
        crate::pin::attach(&self.conn, &mut hits)?;
        let shown = i64::try_from(hits.len()).unwrap_or(i64::MAX);
        let more = usize::try_from(total.saturating_sub(shown)).unwrap_or(0);
        Ok(Found {
            searched,
            archived: false,
            things: Vec::new(),
            hits,
            more,
            neighbours: Vec::new(),
            jots: Vec::new(),
            more_jots: 0,
            tasks: Vec::new(),
            more_tasks: 0,
            common: crate::search_common::CommonFound::default(),
            personal: 0,
        })
    }
}
