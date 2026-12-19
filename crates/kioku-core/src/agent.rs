//! Agents: who calls. The program believes what the launcher says, and the owner keeps the list.

use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::names;
use rusqlite::{OptionalExtension, TransactionBehavior};

/// The class of an agent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgentKind {
    /// The one person of the house. It is born with the house.
    Owner,
    /// A regular agent that reads everything and writes its own memories.
    Agent,
    /// An agent that only reads and leaves notes.
    Worker,
}

impl AgentKind {
    /// The word stored in the database and shown to people.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Agent => "agent",
            Self::Worker => "worker",
        }
    }

    fn from_stored(text: &str) -> Self {
        match text {
            "owner" => Self::Owner,
            "worker" => Self::Worker,
            _ => Self::Agent,
        }
    }
}

/// Whether changing an agent's personal-drawer permission changed the stored state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PersonalChange {
    /// The permission changed to the requested state.
    Changed,
    /// The agent was already in the requested state.
    Already,
}

/// An agent as stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentInfo {
    /// The name of the agent.
    pub name: String,
    /// The class of the agent.
    pub kind: AgentKind,
    /// Whether the agent may write in the personal drawer.
    pub personal: bool,
    /// The drawers the agent is tied to; empty means all of them.
    pub drawers: Vec<String>,
}

impl AgentInfo {
    /// Whether the agent sees `drawer`: an agent tied to no drawer sees every one.
    pub(crate) fn sees(&self, drawer: &str) -> bool {
        self.drawers.is_empty() || self.drawers.iter().any(|tied| tied == drawer)
    }
}

/// The agent called `name`, or `UnknownAgent` when no agent has that name.
pub(crate) fn require(conn: &rusqlite::Connection, name: &str) -> Result<AgentInfo> {
    load(conn, name)?.ok_or_else(|| Error::UnknownAgent(name.escape_debug().to_string()))
}

pub(crate) fn load(conn: &rusqlite::Connection, name: &str) -> Result<Option<AgentInfo>> {
    let row: Option<(String, String, bool)> = conn
        .query_row(
            "SELECT name, kind, personal FROM agent WHERE name = ?1",
            [name],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((name, kind, personal)) = row else {
        return Ok(None);
    };
    let drawers = conn
        .prepare("SELECT drawer FROM agent_drawer WHERE agent = ?1 ORDER BY drawer")?
        .query_map([&name], |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(Some(AgentInfo {
        name,
        kind: AgentKind::from_stored(&kind),
        personal,
        drawers,
    }))
}

impl Store {
    /// Finds a registered agent.
    ///
    /// # Errors
    /// Returns `UnknownAgent` when the name is not registered.
    pub fn agent(&self, name: &str) -> Result<AgentInfo> {
        require(&self.conn, name)
    }

    /// Lists the agents, owner first.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn agents(&self) -> Result<Vec<AgentInfo>> {
        let names = self
            .conn
            .prepare("SELECT name FROM agent ORDER BY kind <> 'owner', name")?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut agents = Vec::new();
        for name in names {
            agents.push(self.agent(&name)?);
        }
        Ok(agents)
    }

    /// Counts the tasks that an agent holds: the ones it has taken and that are not closed.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn tasks_held(&self, name: &str) -> Result<u64> {
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM task WHERE holder = ?1 AND state IN ('active', 'parked')",
            [name],
            |row| row.get(0),
        )?;
        Ok(u64::try_from(count).unwrap_or_default())
    }

    /// Checks that whoever calls an owner command is the owner, or nobody (a person at the terminal).
    ///
    /// # Errors
    /// Returns `NotOwner` for another agent, and `UnknownAgent` for a name that is not registered.
    pub fn require_owner(&self, caller: Option<&str>) -> Result<()> {
        match caller {
            None => Ok(()),
            Some(name) if self.agent(name)?.kind == AgentKind::Owner => Ok(()),
            Some(_) => Err(Error::NotOwner),
        }
    }

    /// Registers an agent, optionally tied to some drawers and allowed in the personal drawer.
    ///
    /// # Errors
    /// Returns an error when the name is not allowed or is taken, or a drawer does not exist.
    pub fn add_agent(
        &mut self,
        name: &str,
        kind: AgentKind,
        personal: bool,
        drawers: &[String],
    ) -> Result<()> {
        names::check_agent(name)?;
        if kind == AgentKind::Owner {
            return Err(Error::Usage(
                "the owner is named when the house is opened".to_owned(),
            ));
        }
        if kind == AgentKind::Worker && personal {
            return Err(Error::Refused(
                "a worker cannot be allowed in the personal drawer".to_owned(),
            ));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if load(&tx, name)?.is_some() {
            return Err(Error::Refused(format!("agent '{name}' already exists")));
        }
        let mut ids = Vec::new();
        for token in drawers {
            ids.push(drawer::resolve(&tx, token)?);
        }
        tx.execute(
            "INSERT INTO agent (name, kind, personal) VALUES (?1, ?2, ?3)",
            (name, kind.as_str(), personal),
        )?;
        for id in ids {
            tx.execute(
                "INSERT OR IGNORE INTO agent_drawer (agent, drawer) VALUES (?1, ?2)",
                (name, id),
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Gives or revokes permission in the personal drawer for an existing agent.
    ///
    /// # Errors
    /// Returns an error when the agent does not exist, when allowing a worker, or when revoking the owner.
    pub fn set_agent_personal(&mut self, name: &str, allowed: bool) -> Result<PersonalChange> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some(info) = load(&tx, name)? else {
            return Err(Error::Refused(format!(
                "agent '{}' does not exist; list agents with `kioku admin agent list`",
                crate::render::escape_line(name)
            )));
        };
        if info.kind == AgentKind::Worker && allowed {
            return Err(Error::Refused(
                "a worker cannot be allowed in the personal drawer".to_owned(),
            ));
        }
        if info.kind == AgentKind::Owner && !allowed {
            return Err(Error::Refused(
                "the owner is always allowed in the personal drawer".to_owned(),
            ));
        }
        if info.personal == allowed {
            return Ok(PersonalChange::Already);
        }
        tx.execute(
            "UPDATE agent SET personal = ?1 WHERE name = ?2",
            (allowed, name),
        )?;
        tx.commit()?;
        Ok(PersonalChange::Changed)
    }
}
