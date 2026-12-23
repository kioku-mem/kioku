//! The drawers and the agents of the houses that cross. The home, the personal and the internal drawer are the same ones
//! in every house, whatever their ids; a drawer of work is the same one when its id, one of its other names or its path is.

use crate::drawer_describe;
use crate::error::{Error, Result};
use crate::sync::checks::not_a_worker;
use crate::sync::fields::Fields;
use crate::sync::json::{Value, json};
use rusqlite::{Connection, OptionalExtension};

/// The class of the drawers of work, the only class with more than one drawer.
const WORK: &str = "repo";
/// What goes before the class of a drawer that every house has once.
const SINGLE: &str = "@";

/// The word that names a drawer in a package.
pub(crate) fn word(conn: &Connection, id: &str) -> Result<String> {
    let class: String = conn
        .prepare_cached("SELECT class FROM drawer WHERE id = ?1")?
        .query_row([id], |row| row.get(0))?;
    Ok(if class == WORK {
        id.to_owned()
    } else {
        format!("{SINGLE}{class}")
    })
}

/// The drawer of this house that a word of a package names.
pub(crate) fn local(conn: &Connection, word: &str) -> Result<String> {
    let found: Option<String> = if let Some(class) = word.strip_prefix(SINGLE) {
        conn.prepare_cached("SELECT id FROM drawer WHERE class = ?1 AND class <> 'repo'")?
            .query_row([class], |row| row.get(0))
            .optional()?
    } else {
        conn.prepare_cached(
            "SELECT id FROM (SELECT id, 0 AS turn FROM drawer WHERE id = ?1 AND class = 'repo' \
             UNION ALL SELECT drawer, 1 FROM sync_drawer WHERE name = ?1) ORDER BY turn LIMIT 1",
        )?
        .query_row([word], |row| row.get(0))
        .optional()?
    };
    found.ok_or_else(|| {
        Error::Refused(format!(
            "the package names the drawer '{}', which it does not describe; nothing was imported",
            word.escape_debug()
        ))
    })
}

fn texts(conn: &Connection, sql: &str, key: &str) -> Result<Vec<String>> {
    Ok(conn
        .prepare_cached(sql)?
        .query_map([key], |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?)
}

/// The lines of a package that say the drawers of work and the agents of this house.
pub(crate) fn lines(conn: &Connection) -> Result<Vec<Value>> {
    let mut lines = Vec::new();
    let drawers = conn
        .prepare("SELECT id, name, path, description, description_by, description_at FROM drawer WHERE class = 'repo' ORDER BY id")?
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                json!([
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?
                ]),
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for (id, name, path, description) in drawers {
        lines.push(json!({
            "t": "drawer",
            "name": name,
            "path": path,
            "described": description,
            "aliases": texts(conn, "SELECT alias FROM drawer_alias WHERE drawer = ?1 ORDER BY alias", &id)?,
            "folders": texts(conn, "SELECT path FROM drawer_folder WHERE drawer = ?1 ORDER BY path", &id)?,
            "also": texts(conn, "SELECT name FROM sync_drawer WHERE drawer = ?1 ORDER BY name", &id)?,
            "id": id,
        }));
    }
    let agents = conn
        .prepare("SELECT name, kind FROM agent WHERE kind <> 'owner' ORDER BY name")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
    for (name, kind) in agents {
        let mut tied = Vec::new();
        for drawer in texts(
            conn,
            "SELECT drawer FROM agent_drawer WHERE agent = ?1 ORDER BY drawer",
            &name,
        )? {
            tied.push(word(conn, &drawer)?);
        }
        lines.push(json!({ "t": "agent", "name": name, "kind": kind, "drawers": tied }));
    }
    Ok(lines)
}

/// The drawer of this house that is the one of the line: by its id, by a name another node gave it, by an alias or by its
/// path.
fn same(conn: &Connection, fields: &Fields<'_>) -> Result<Option<String>> {
    let id = fields.text("id")?;
    let class: Option<String> = conn
        .query_row("SELECT class FROM drawer WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    match class.as_deref() {
        Some(WORK) => return Ok(Some(id.to_owned())),
        Some(_) => {
            return Err(Error::Refused(format!(
                "the drawer '{id}' is a drawer of work in the other node and the {} drawer of this house; nothing was imported",
                class.unwrap_or_default()
            )));
        }
        None => {}
    }
    for name in std::iter::once(id).chain(fields.texts("also")?) {
        let found: Option<String> = conn
            .query_row(
                "SELECT id FROM (SELECT id, 0 AS turn FROM drawer WHERE id = ?1 AND class = 'repo' \
                 UNION ALL SELECT drawer, 1 FROM sync_drawer WHERE name = ?1 \
                 UNION ALL SELECT drawer, 2 FROM drawer_alias WHERE alias = ?1) ORDER BY turn LIMIT 1",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(conn
        .query_row(
            "SELECT id FROM drawer WHERE path = ?1 UNION ALL SELECT drawer FROM drawer_folder WHERE path = ?1 LIMIT 1",
            [fields.text("path")?],
            |row| row.get(0),
        )
        .optional()?)
}

fn free(conn: &Connection, sql: &str, value: &str) -> Result<bool> {
    let taken: bool = conn
        .prepare_cached(sql)?
        .query_row([value], |row| row.get(0))?;
    Ok(!taken)
}

/// Brings a drawer: it is made when this house does not have it. What this house already says of it stays.
fn drawer(conn: &Connection, fields: &Fields<'_>) -> Result<bool> {
    let id = fields.text("id")?;
    let found = same(conn, fields)?;
    let made = found.is_none();
    let here = if let Some(here) = found {
        here
    } else {
        conn.execute(
            "INSERT INTO drawer (id, name, class, path) VALUES (?1, ?2, 'repo', ?3)",
            (id, fields.text("name")?, fields.text("path")?),
        )?;
        id.to_owned()
    };
    for name in std::iter::once(id).chain(fields.texts("also")?) {
        if name != here {
            conn.execute(
                "INSERT INTO sync_drawer (name, drawer) VALUES (?1, ?2) ON CONFLICT (name) DO NOTHING",
                (name, &here),
            )?;
        }
    }
    for alias in fields.texts("aliases")? {
        if free(
            conn,
            "SELECT EXISTS (SELECT 1 FROM drawer WHERE id = ?1) OR EXISTS (SELECT 1 FROM drawer_alias WHERE alias = ?1)",
            alias,
        )? {
            conn.execute(
                "INSERT INTO drawer_alias (alias, drawer) VALUES (?1, ?2)",
                (alias, &here),
            )?;
        }
    }
    for path in fields.texts("folders")? {
        if free(
            conn,
            "SELECT EXISTS (SELECT 1 FROM drawer WHERE path = ?1) OR EXISTS (SELECT 1 FROM drawer_folder WHERE path = ?1)",
            path,
        )? {
            conn.execute(
                "INSERT INTO drawer_folder (drawer, path) VALUES (?1, ?2)",
                (&here, path),
            )?;
        }
    }
    Ok(made)
}

/// Writes the description of a drawer that has none here; it names an agent, so it comes after the agents.
fn describe(conn: &Connection, fields: &Fields<'_>) -> Result<()> {
    let described = fields.maybe_texts("described")?;
    if let [Some(text), by, at] = described.as_slice() {
        // It is read whole at the start of every session, so its limits hold for one that arrives too.
        drawer_describe::check(text).map_err(|error| fields.bad(&error.to_string()))?;
        if let Some(by) = by {
            not_a_worker(conn, fields, by)?;
        }
        conn.execute(
            "UPDATE drawer SET description = ?1, description_by = ?2, description_at = ?3 WHERE id = ?4 AND description IS NULL",
            (text, by, at, local(conn, fields.text("id")?)?),
        )?;
    }
    Ok(())
}

/// Brings an agent this house does not have, tied to the same drawers. The permission in the personal drawer does not
/// travel: the owner gives it in each house.
fn agent(conn: &Connection, fields: &Fields<'_>) -> Result<bool> {
    let (name, kind) = (fields.text("name")?, fields.text("kind")?);
    if !matches!(kind, "agent" | "worker") {
        return Err(fields.wrong("kind"));
    }
    crate::names::check_agent(name)?;
    let made = conn.execute(
        "INSERT INTO agent (name, kind) VALUES (?1, ?2) ON CONFLICT (name) DO NOTHING",
        (name, kind),
    )?;
    if made == 0 {
        return Ok(false);
    }
    for tied in fields.texts("drawers")? {
        conn.execute(
            "INSERT INTO agent_drawer (agent, drawer) VALUES (?1, ?2)",
            (name, local(conn, tied)?),
        )?;
    }
    Ok(true)
}

/// Brings the drawers and the agents of a package, and says the drawers and the agents that were made.
pub(crate) fn bring(
    conn: &Connection,
    lines: &[(usize, Value)],
) -> Result<(Vec<String>, Vec<String>)> {
    let of = |kind: &'static str| {
        lines
            .iter()
            .filter(move |(_, line)| line.get("t").and_then(Value::as_str) == Some(kind))
            .map(|(at, line)| Fields::of(line, *at))
    };
    let (mut drawers, mut agents) = (Vec::new(), Vec::new());
    for fields in of("drawer") {
        let fields = fields?;
        if drawer(conn, &fields)? {
            drawers.push(fields.text("id")?.to_owned());
        }
    }
    for fields in of("agent") {
        let fields = fields?;
        if agent(conn, &fields)? {
            agents.push(fields.text("name")?.to_owned());
        }
    }
    for fields in of("drawer") {
        describe(conn, &fields?)?;
    }
    Ok((drawers, agents))
}
