//! Drawers: where each memory falls. The list is closed and only the owner changes it.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::names;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// A drawer as the owner sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawerInfo {
    /// The id of the drawer.
    pub id: String,
    /// The long name.
    pub name: String,
    /// The class: `home`, `repo` or `personal`.
    pub class: String,
    /// The path relative to the house, when the drawer has one.
    pub path: Option<String>,
    /// The aliases of the drawer, in order.
    pub aliases: Vec<String>,
}

pub(crate) fn lookup(conn: &Connection, token: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM drawer WHERE class <> 'system' AND (id = ?1 \
             OR id = (SELECT drawer FROM drawer_alias WHERE alias = ?1))",
            [token],
            |row| row.get(0),
        )
        .optional()?)
}

/// Finds a drawer by its exact id or alias. The internal drawer is never found.
pub(crate) fn resolve(conn: &Connection, token: &str) -> Result<String> {
    lookup(conn, token)?.ok_or_else(|| unknown(token))
}

/// Finds a drawer by its exact id or alias for an agent. A drawer that the agent does not see, because it is tied to
/// other drawers, is answered exactly like a drawer that does not exist.
pub(crate) fn resolve_for(conn: &Connection, agent: &AgentInfo, token: &str) -> Result<String> {
    match lookup(conn, token)? {
        Some(id) if agent.sees(&id) => Ok(id),
        _ => Err(unknown_for(conn, agent, token)),
    }
}

/// The remedy part of a personal-drawer refusal: regular agents receive the exact owner command with their name,
/// while workers are never offered it because a worker cannot be allowed in the personal drawer.
pub(crate) fn personal_remedy(agent: &AgentInfo) -> String {
    if agent.kind == crate::agent::AgentKind::Worker {
        "a worker cannot be allowed in the personal drawer".to_owned()
    } else {
        format!(
            "ask the owner to run 'kioku admin agent allow {} --personal'",
            agent.name
        )
    }
}

/// Refuses an agent that does not have permission to read the personal drawer.
pub(crate) fn check_may_read(agent: &AgentInfo, class: &str) -> Result<()> {
    if class == "personal" && !agent.personal {
        return Err(Error::Refused(format!(
            "only the owner and agents allowed in the personal drawer can read it; {}",
            personal_remedy(agent)
        )));
    }
    Ok(())
}

/// Finds a drawer by its exact id or alias for reading by `agent`, also refusing the personal drawer when the agent
/// has no personal permission.
pub(crate) fn resolve_for_read(
    conn: &Connection,
    agent: &AgentInfo,
    token: &str,
) -> Result<String> {
    let id = resolve_for(conn, agent, token)?;
    check_may_read(agent, &crate::chain::class_of(conn, &id)?)?;
    Ok(id)
}

/// The refusal for a drawer name that is not known, or that the caller may not know.
pub(crate) fn unknown(token: &str) -> Error {
    Error::Refused(format!(
        "unknown drawer '{}': there is no drawer with that name or alias; drawers are never guessed or created by name, ask the owner to add it",
        token.escape_debug()
    ))
}

/// The refusal for a drawer that does not exist for `agent`, with the ids of the drawers the agent sees, which are
/// the ones that `kioku list --drawers` shows it.
pub(crate) fn unknown_for(conn: &Connection, agent: &AgentInfo, token: &str) -> Error {
    match seen_by(conn, agent) {
        Ok(ids) => Error::Refused(format!(
            "{}; the drawers you see: {}",
            unknown(token),
            ids.join(", ")
        )),
        Err(error) => error,
    }
}

/// The ids of the drawers `agent` sees, in the order of `kioku list --drawers`: the house, the drawers of the
/// repositories by id, and the personal drawer last.
fn seen_by(conn: &Connection, agent: &AgentInfo) -> Result<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT id FROM drawer WHERE class <> 'system' \
         ORDER BY CASE class WHEN 'home' THEN 0 WHEN 'personal' THEN 2 ELSE 1 END, id",
    )?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(ids.into_iter().filter(|id| agent.sees(id)).collect())
}

/// Finds the drawer whose root or extra folder is exactly `path`.
pub(crate) fn by_path(conn: &Connection, path: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM drawer WHERE path = ?1 \
             UNION ALL SELECT drawer FROM drawer_folder WHERE path = ?1",
            [path],
            |row| row.get(0),
        )
        .optional()?)
}

/// Refuses the personal drawer, which takes neither a long name nor an alias.
pub(crate) fn refuse_personal(conn: &Connection, id: &str) -> Result<()> {
    if crate::chain::class_of(conn, id)? == "personal" {
        return Err(Error::Refused(
            "the personal drawer is not named and takes no alias: it is always called personal"
                .to_owned(),
        ));
    }
    Ok(())
}

/// Refuses a name that is the id or an alias of a drawer, and says which drawer has it.
pub(crate) fn refuse_taken(conn: &Connection, name: &str) -> Result<()> {
    let owner: Option<String> = conn
        .query_row(
            "SELECT id FROM drawer WHERE id = ?1 \
             UNION ALL SELECT drawer FROM drawer_alias WHERE alias = ?1",
            [name],
            |row| row.get(0),
        )
        .optional()?;
    match owner {
        None => Ok(()),
        Some(owner) => Err(Error::Refused(format!(
            "the name '{name}' already belongs to the drawer '{owner}'; a drawer name or alias is never shared"
        ))),
    }
}

impl Store {
    /// Adds a drawer for the folder `path` of the house.
    ///
    /// # Errors
    /// Returns an error when the id or the path is not clean, or is already taken.
    pub fn add_drawer(&mut self, id: &str, path: &str, name: Option<&str>) -> Result<()> {
        names::check_drawer(id)?;
        names::check_path(path)?;
        let long = name.unwrap_or(id);
        crate::drawer_name::check_long_name(long)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        refuse_taken(&tx, id)?;
        if let Some(owner) = by_path(&tx, path)? {
            return Err(Error::Refused(format!(
                "the path '{path}' already belongs to the drawer '{owner}'"
            )));
        }
        tx.execute(
            "INSERT INTO drawer (id, name, class, path) VALUES (?1, ?2, 'repo', ?3)",
            (id, long, path),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Gives a drawer another name that also works wherever a drawer is asked for.
    ///
    /// # Errors
    /// Returns an error when the drawer does not exist or the alias is not allowed or is taken.
    pub fn add_alias(&mut self, drawer: &str, alias: &str) -> Result<()> {
        names::check_drawer(alias)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id = resolve(&tx, drawer)?;
        refuse_personal(&tx, &id)?;
        refuse_taken(&tx, alias)?;
        tx.execute(
            "INSERT INTO drawer_alias (alias, drawer) VALUES (?1, ?2)",
            (alias, id),
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Lists the drawers, without the internal one.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn drawers(&self) -> Result<Vec<DrawerInfo>> {
        let mut statement = self.conn.prepare(
            "SELECT id, name, class, path FROM drawer WHERE class <> 'system' \
             ORDER BY CASE class WHEN 'home' THEN 0 WHEN 'personal' THEN 2 ELSE 1 END, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(DrawerInfo {
                id: row.get(0)?,
                name: row.get(1)?,
                class: row.get(2)?,
                path: row.get(3)?,
                aliases: Vec::new(),
            })
        })?;
        let mut drawers = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        let mut aliases = self
            .conn
            .prepare("SELECT alias FROM drawer_alias WHERE drawer = ?1 ORDER BY alias")?;
        for drawer in &mut drawers {
            drawer.aliases = aliases
                .query_map([&drawer.id], |row| row.get(0))?
                .collect::<std::result::Result<Vec<String>, _>>()?;
        }
        Ok(drawers)
    }
}
