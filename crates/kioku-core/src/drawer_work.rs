//! The drawers with their alive work of the first level.

use crate::connection::Store;
use crate::drawer::DrawerInfo;
use crate::error::Result;
use crate::task_line::{TaskLine, line_from_row, select_lines};

/// How many tasks of a drawer are shown.
pub const TASKS_PER_DRAWER: usize = 5;

/// A drawer with its alive work of the first level.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawerWork {
    /// The drawer.
    pub drawer: DrawerInfo,
    /// Its open, active and parked tasks that have no parent, up to the limit.
    pub tasks: Vec<TaskLine>,
    /// How many more there are than the limit let through.
    pub more: usize,
}

const FIRST_LEVEL: &str = "WHERE t.drawer = ?1 AND t.parent IS NULL AND t.state <> 'closed'";

const ORDER: &str = "ORDER BY CASE t.state WHEN 'active' THEN 0 WHEN 'parked' THEN 1 ELSE 2 END, t.created_at, t.id LIMIT ?2";

impl Store {
    /// Lists the drawers, the house first, the ones of a repository by id and the personal one last, each with
    /// its alive tasks of the first level. The personal drawer comes with no tasks. The internal drawer never
    /// comes, and an agent tied to some drawers sees only those.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered or the database cannot be read.
    pub fn list_drawers(&self, caller: &str) -> Result<Vec<DrawerWork>> {
        let agent = self.agent(caller)?;
        let mut statement = self
            .conn
            .prepare(&select_lines(&format!("{FIRST_LEVEL} {ORDER}")))?;
        let limit = i64::try_from(TASKS_PER_DRAWER).unwrap_or(i64::MAX);
        let mut work = Vec::new();
        for drawer in self.drawers()? {
            if !agent.drawers.is_empty() && !agent.drawers.contains(&drawer.id) {
                continue;
            }
            if drawer.class == "personal" {
                work.push(DrawerWork {
                    drawer,
                    tasks: Vec::new(),
                    more: 0,
                });
                continue;
            }
            let tasks = statement
                .query_map((&drawer.id, limit), line_from_row)?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let total: i64 = self.conn.query_row(
                &format!("SELECT count(*) FROM task AS t {FIRST_LEVEL}"),
                [&drawer.id],
                |row| row.get(0),
            )?;
            let more = usize::try_from(total)
                .unwrap_or(0)
                .saturating_sub(tasks.len());
            work.push(DrawerWork {
                drawer,
                tasks,
                more,
            });
        }
        Ok(work)
    }
}
