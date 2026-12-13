//! Where a search looks: one task, one drawer, the drawer of the folder and then the rest of the house, or the whole
//! house.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::drawer;
use crate::error::Result;
use crate::search::{Scope, Searched};
use crate::task;

fn may_see(agent: &AgentInfo, drawer: &str) -> bool {
    agent.drawers.is_empty() || agent.drawers.iter().any(|tied| tied == drawer)
}

impl Store {
    /// The place a search looks in. The folder of the caller gives its drawer first and then the rest of the house; a
    /// folder with no drawer, or with one that a tied caller does not see, gives the whole house.
    pub(crate) fn search_target(
        &self,
        agent: &AgentInfo,
        scope: Scope<'_>,
        task: Option<&str>,
    ) -> Result<Searched> {
        if let Some(token) = task {
            let row = task::find(&self.conn, agent, token)?;
            return Ok(Searched::Task { id: row.id });
        }
        match scope {
            Scope::All => Ok(Searched::Everywhere),
            Scope::Drawer(token) => {
                let id = drawer::resolve_for(&self.conn, agent, token)?;
                Ok(Searched::Drawer { id })
            }
            Scope::Here(path) => {
                let id = path
                    .map(|path| drawer::by_path(&self.conn, path))
                    .transpose()?
                    .flatten();
                Ok(match id {
                    Some(first) if may_see(agent, &first) => Searched::House { first },
                    _ => Searched::Everywhere,
                })
            }
        }
    }
}
