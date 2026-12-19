//! Resolving source project names into existing Kioku drawers during import.

use crate::agent::AgentInfo;
use crate::drawer;
use crate::error::{Error, Result};
use crate::import::ImportItem;
use crate::memory::check_may_write;
use crate::names;
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension};

pub(crate) fn item_label(item: &ImportItem, pos: usize) -> String {
    let origin = escape_line(&item.origin);
    match item.source_line {
        Some(line) => format!("line {line} (record #{pos}, origin '{origin}')"),
        None => format!("record #{pos} (origin '{origin}')"),
    }
}

pub(crate) fn with_item_context(item: &ImportItem, pos: usize, error: Error) -> Error {
    let label = item_label(item, pos);
    match error {
        Error::Usage(msg) => Error::Usage(format!("{label}: {msg}")),
        Error::Refused(msg) => Error::Refused(format!("{label}: {msg}")),
        other => other,
    }
}

fn has_path_syntax(project: &str) -> bool {
    project.contains("..") || project.contains('/') || project.contains('\\')
}

/// Returns the lowercase drawer id for `project` when it is already a valid Kioku drawer name
/// (1..=64 `[a-z0-9_-]`, no leading `-`, no path syntax such as `..`, `/`, `\`), so creating that
/// drawer will make `lookup_project_drawer` match `project` on the next run. Returns `None` otherwise.
#[must_use]
pub fn suggest_drawer_id(project: &str) -> Option<String> {
    let trimmed = project.trim();
    if trimmed.is_empty() || has_path_syntax(trimmed) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if names::check_drawer(&lower).is_ok() {
        Some(lower)
    } else {
        None
    }
}

pub(crate) fn lookup_project_drawer(
    conn: &Connection,
    agent: &AgentInfo,
    project: &str,
) -> Result<Option<String>> {
    let trimmed = project.trim();
    if trimmed.is_empty() || has_path_syntax(trimmed) {
        return Ok(None);
    }
    let mut candidates = vec![trimmed.to_owned()];
    let lower = trimmed.to_ascii_lowercase();
    if lower != trimmed {
        candidates.push(lower);
    }
    for token in candidates {
        if let Some(id) = drawer::lookup(conn, &token)?
            && agent.sees(&id)
        {
            let class = crate::chain::class_of(conn, &id)?;
            check_may_write(agent, &id, &class)?;
            return Ok(Some(id));
        }
    }
    Ok(None)
}

pub(crate) fn database_now(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?,
    )
}

pub(crate) fn already_present(conn: &Connection, origin: &str) -> Result<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM memory
             WHERE origin = ?1
               AND (via = 'import' OR origin GLOB 'engram:*')
             LIMIT 1",
            [origin],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

pub(crate) fn home_drawer_id(conn: &Connection) -> Result<String> {
    conn.query_row(
        "SELECT id FROM drawer WHERE class = 'home' LIMIT 1",
        [],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| drawer::unknown("home"))
}

pub(crate) fn resolve_home(conn: &Connection, agent: &AgentInfo) -> Result<String> {
    let id = home_drawer_id(conn)?;
    if !agent.sees(&id) {
        return Err(drawer::unknown_for(conn, agent, &id));
    }
    check_may_write(agent, &id, "home")?;
    Ok(id)
}

pub(crate) fn route_project(
    conn: &Connection,
    info: &AgentInfo,
    forced: Option<&str>,
    project: Option<&str>,
    to_home: bool,
    unmapped: &mut std::collections::BTreeMap<String, usize>,
) -> Result<Option<String>> {
    if let Some(id) = forced {
        return Ok(Some(id.to_owned()));
    }
    let Some(name) = project.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(Some(resolve_home(conn, info)?));
    };
    if let Some(found) = lookup_project_drawer(conn, info, name)? {
        return Ok(Some(found));
    }
    if to_home {
        return Ok(Some(resolve_home(conn, info)?));
    }
    let entry = unmapped.entry(name.to_owned()).or_insert(0);
    *entry = entry.saturating_add(1);
    Ok(None)
}
