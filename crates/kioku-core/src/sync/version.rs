//! The versions of a part that changes. Each version follows the ones its node held when it was made, so a change made
//! after another one wins over it in every node; two versions that nothing follows were made apart, and they are a dispute.

use crate::error::{Error, Result};
use crate::sync::json::{Value, json};
use crate::sync::json_read;
use crate::sync::key::{digest, key};
use crate::sync::part::{Now, Part, events_seen};
use crate::sync::row::{self, RowKind};
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeSet;

/// One version of a part of an item.
#[derive(Clone, Debug)]
pub(crate) struct Version {
    /// Its key.
    pub(crate) gid: String,
    /// What the part is in it.
    pub(crate) value: Value,
    /// Who made the change.
    pub(crate) agent: String,
    /// When.
    pub(crate) at: String,
    /// The events of the item that its node knew, when it has no parents.
    pub(crate) saw: String,
    /// The versions it follows.
    pub(crate) parents: Vec<String>,
}

/// Every version of a part of an item.
pub(crate) fn load(conn: &Connection, item: &str, part: Part) -> Result<Vec<Version>> {
    let rows = conn
        .prepare_cached(
            "SELECT gid, value, agent, at, saw FROM sync_version WHERE item = ?1 AND part = ?2 ORDER BY gid",
        )?
        .query_map((item, part.as_str()), |row| {
            Ok((
                row.get::<_, String>(1)?,
                Version {
                    gid: row.get(0)?,
                    value: Value::Null,
                    agent: row.get(2)?,
                    at: row.get(3)?,
                    saw: row.get(4)?,
                    parents: Vec::new(),
                },
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut versions = Vec::new();
    for (value, mut version) in rows {
        version.value = json_read::parse(&value)
            .map_err(|error| Error::Storage(format!("a stored version is damaged: {error}")))?;
        version.parents = conn
            .prepare_cached("SELECT parent FROM sync_parent WHERE child = ?1 ORDER BY parent")?
            .query_map([&version.gid], |row| row.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        versions.push(version);
    }
    Ok(versions)
}

/// Whether the first version was made knowing less than the second one: both begin a line, as when a house is copied and
/// each copy says for the first time what it holds, and one knew every event that the other knew and more.
fn is_older_copy(one: &Version, other: &Version) -> bool {
    let of = |version: &Version| -> BTreeSet<String> {
        version.saw.split_whitespace().map(str::to_owned).collect()
    };
    let (less, more) = (of(one), of(other));
    one.parents.is_empty()
        && other.parents.is_empty()
        && !less.is_empty()
        && less.len() < more.len()
        && less.is_subset(&more)
}

/// The versions that nothing follows, the one that counts first: the newest, and the greatest key between two of one time,
/// so that every node picks the same.
pub(crate) fn heads(versions: &[Version]) -> Vec<&Version> {
    let followed: BTreeSet<&str> = versions
        .iter()
        .flat_map(|version| version.parents.iter().map(String::as_str))
        .collect();
    let mut heads: Vec<&Version> = versions
        .iter()
        .filter(|version| !followed.contains(version.gid.as_str()))
        .filter(|version| !versions.iter().any(|other| is_older_copy(version, other)))
        .collect();
    heads.sort_by(|a, b| (&b.at, &b.gid).cmp(&(&a.at, &a.gid)));
    heads
}

/// Writes a version that is not known yet, with its parents.
pub(crate) fn write(conn: &Connection, item: &str, part: Part, version: &Version) -> Result<()> {
    row::add(conn, RowKind::Version, &version.gid, &version.gid)?;
    conn.prepare_cached(
        "INSERT INTO sync_version (gid, item, part, value, agent, at, saw) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute((
        &version.gid,
        item,
        part.as_str(),
        version.value.to_string(),
        &version.agent,
        &version.at,
        &version.saw,
    ))?;
    for parent in &version.parents {
        conn.prepare_cached("INSERT INTO sync_parent (child, parent) VALUES (?1, ?2)")?
            .execute((&version.gid, parent))?;
    }
    Ok(())
}

/// Makes the version that says what this house holds now, after every version that nothing follows.
pub(crate) fn follow(
    conn: &Connection,
    item: &str,
    (part, local): (Part, &str),
    now: &Now,
) -> Result<()> {
    let versions = load(conn, item, part)?;
    let mut parents: Vec<String> = heads(&versions)
        .into_iter()
        .map(|head| head.gid.clone())
        .collect();
    parents.sort();
    let text =
        json!({ "item": item, "part": part.as_str(), "value": now.value, "parents": parents })
            .to_string();
    let gid = key(RowKind::Version.as_str(), &text);
    if !row::is_known(conn, &gid)? {
        let saw = if parents.is_empty() {
            events_seen(conn, part, local)?
        } else {
            String::new()
        };
        let version = Version {
            gid,
            value: now.value.clone(),
            agent: now.agent.clone(),
            at: now.at.clone(),
            saw,
            parents,
        };
        write(conn, item, part, &version)?;
    }
    mark(conn, item, part, &now.value, None)
}

/// Writes down what this house holds of a part, and why the version that counts is not whole in it when it is not.
pub(crate) fn mark(
    conn: &Connection,
    item: &str,
    part: Part,
    value: &Value,
    clash: Option<&str>,
) -> Result<()> {
    conn.prepare_cached(
        "INSERT INTO sync_applied (item, part, digest, clash) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT (item, part) DO UPDATE SET digest = excluded.digest, clash = excluded.clash",
    )?
    .execute((item, part.as_str(), digest(&value.to_string()), clash))?;
    Ok(())
}

/// Whether this house still holds what it held after the last look; `None` when it never looked.
pub(crate) fn is_as_marked(
    conn: &Connection,
    item: &str,
    part: Part,
    value: &Value,
) -> Result<Option<bool>> {
    let marked: Option<String> = conn
        .prepare_cached("SELECT digest FROM sync_applied WHERE item = ?1 AND part = ?2")?
        .query_row((item, part.as_str()), |row| row.get(0))
        .optional()?;
    Ok(marked.map(|marked| marked == digest(&value.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(gid: &str, at: &str, saw: &str, parents: &[&str]) -> Version {
        Version {
            gid: gid.to_owned(),
            value: Value::Null,
            agent: "ana".to_owned(),
            at: at.to_owned(),
            saw: saw.to_owned(),
            parents: parents.iter().map(|text| (*text).to_owned()).collect(),
        }
    }

    fn keys(versions: &[Version]) -> Vec<&str> {
        heads(versions)
            .into_iter()
            .map(|version| version.gid.as_str())
            .collect()
    }

    // a version that follows another one wins over it whatever the clocks say.
    #[test]
    fn what_follows_wins_whatever_its_hour() {
        let line = [version("a", "9", "", &[]), version("b", "1", "", &["a"])];
        assert_eq!(keys(&line), ["b"]);
    }

    // two versions made apart are both heads, the newest first, until one follows the two.
    #[test]
    fn two_made_apart_are_two_heads_until_one_follows_both() {
        let mut line = vec![
            version("a", "1", "", &[]),
            version("b", "2", "", &["a"]),
            version("c", "3", "", &["a"]),
        ];
        assert_eq!(keys(&line), ["c", "b"]);
        line.push(version("d", "2", "", &["b", "c"]));
        assert_eq!(keys(&line), ["d"]);
    }

    // the first version of an old copy of a house gives way to the one that knew all of its events and more; with an event
    // of its own it does not.
    #[test]
    fn an_old_copy_gives_way_unless_it_went_its_own_way() {
        let old = version("a", "9", "e1 e2", &[]);
        let new = version("b", "3", "e1 e2 e3", &[]);
        assert_eq!(keys(&[old, new.clone()]), ["b"]);
        let apart = version("c", "9", "e1 e4", &[]);
        assert_eq!(keys(&[apart, new]), ["c", "b"]);
    }
}
