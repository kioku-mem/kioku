//! Describing a drawer: up to three short lines about what it holds, with who wrote them and when.

use crate::agent::{AgentInfo, AgentKind};
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::memory::{self, DrawerChoice};
use rusqlite::{Connection, TransactionBehavior};

/// The most lines of a description.
pub const MAX_LINES: usize = 3;
/// The most letters of a line of a description, counted as letters and not as bytes.
pub const MAX_LINE_LETTERS: usize = 120;

/// What describing a drawer did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Described {
    /// The id of the drawer.
    pub drawer: String,
    /// How many lines the description has.
    pub lines: usize,
}

/// What a drawer says about itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Description {
    /// The id of the drawer.
    pub drawer: String,
    /// The description, or `None` when the drawer has none.
    pub text: Option<String>,
    /// Who wrote it.
    pub by: Option<String>,
    /// When it was written, as a date and time.
    pub at: Option<String>,
}

/// Checks a text to be a description and returns it without the line breaks around it, and how many lines it has.
fn check(text: &str) -> Result<(&str, usize)> {
    let text = text.trim_matches(['\n', '\r']);
    if text.trim().is_empty() {
        return Err(Error::Usage(
            "a description is blank; write up to 3 short lines about what the drawer holds"
                .to_owned(),
        ));
    }
    if text.contains('\0') {
        return Err(Error::Usage(
            "the text cannot hold a NUL character".to_owned(),
        ));
    }
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() > MAX_LINES {
        return Err(Error::Refused(format!(
            "a description has at most {MAX_LINES} lines and this one has {}; say it shorter",
            lines.len()
        )));
    }
    if let Some((number, line)) = lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.chars().count() > MAX_LINE_LETTERS)
    {
        return Err(Error::Refused(format!(
            "a line of a description has at most {MAX_LINE_LETTERS} letters and line {} has {}; say it shorter",
            number.saturating_add(1),
            line.chars().count()
        )));
    }
    Ok((text, lines.len()))
}

/// The drawer asked for, when the agent may reach it.
fn reach(conn: &Connection, agent: &AgentInfo, choice: DrawerChoice<'_>) -> Result<String> {
    let id = memory::choose_drawer(conn, choice)?;
    if !agent.drawers.is_empty() && !agent.drawers.contains(&id) {
        return Err(match choice {
            DrawerChoice::Named(token) => drawer::unknown(token),
            DrawerChoice::Here(_) => Error::Refused(format!(
                "agent '{}' is tied to other drawers and cannot describe here; pass --drawer <id>",
                agent.name
            )),
        });
    }
    Ok(id)
}

impl Store {
    /// Writes the description of a drawer, in place of the one it had. Nothing else of the drawer changes.
    ///
    /// # Errors
    /// Returns a usage error for a blank text, and a refusal for a text of more than three lines or with a line of
    /// more than 120 letters, a worker, a drawer the caller does not reach, and the personal drawer when the
    /// caller may not write in it.
    pub fn describe_drawer(
        &mut self,
        caller: &str,
        choice: DrawerChoice<'_>,
        text: &str,
    ) -> Result<Described> {
        let (text, lines) = check(text)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let agent = crate::agent::load(&tx, caller)?
            .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
        if agent.kind == AgentKind::Worker {
            return Err(Error::Refused(
                "a worker reads descriptions and does not write them; leave a note with `kioku jot` and put it in your report instead"
                    .to_owned(),
            ));
        }
        let id = reach(&tx, &agent, choice)?;
        if id == "personal" && !agent.personal {
            return Err(Error::Refused(
                "only the owner and the agents the owner allowed describe the personal drawer"
                    .to_owned(),
            ));
        }
        tx.execute(
            "UPDATE drawer SET description = ?1, description_by = ?2, \
             description_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?3",
            (text, caller, &id),
        )?;
        tx.commit()?;
        Ok(Described { drawer: id, lines })
    }

    /// Reads the description of a drawer the caller reaches.
    ///
    /// # Errors
    /// Returns a refusal for a drawer that does not exist or that the caller does not reach.
    pub fn drawer_description(
        &self,
        caller: &str,
        choice: DrawerChoice<'_>,
    ) -> Result<Description> {
        let agent = self.agent(caller)?;
        let id = reach(&self.conn, &agent, choice)?;
        let (text, by, at) = self.conn.query_row(
            "SELECT description, description_by, description_at FROM drawer WHERE id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(Description {
            drawer: id,
            text,
            by,
            at,
        })
    }
}
