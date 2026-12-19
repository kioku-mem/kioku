//! Resolving source project names into existing Kioku drawers during import.

use crate::agent::AgentInfo;
use crate::drawer;
use crate::error::Result;
use crate::memory::check_may_write;
use crate::names;
use rusqlite::{Connection, OptionalExtension};

/// Turns an arbitrary project name into a clean Kioku drawer id (1..=64 `[a-z0-9_-]`, no leading `-`).
#[must_use]
pub fn suggest_drawer_id(project: &str) -> String {
    let mut slug = String::new();
    let mut last_sep = false;
    for ch in project.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' {
            slug.push(lower);
            last_sep = false;
        } else if !slug.is_empty() && !last_sep {
            slug.push('-');
            last_sep = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    while slug.starts_with('-') {
        slug.remove(0);
    }
    if slug.len() > names::NAME_MAX {
        slug.truncate(names::NAME_MAX);
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    if slug.is_empty() || names::check_drawer(&slug).is_err() {
        "project".to_owned()
    } else {
        slug
    }
}

pub(crate) fn lookup_project_drawer(
    conn: &Connection,
    agent: &AgentInfo,
    project: &str,
) -> Result<Option<String>> {
    let trimmed = project.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let slug = suggest_drawer_id(trimmed);
    let mut candidates = vec![trimmed.to_owned()];
    let lower = trimmed.to_ascii_lowercase();
    if lower != trimmed {
        candidates.push(lower);
    }
    if !candidates.iter().any(|c| c == &slug) {
        candidates.push(slug);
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
