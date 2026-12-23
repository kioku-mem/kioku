//! The package that goes from one node to another: lines of JSON, a first one that says who sends it and from where to
//! where it goes, one for each drawer, agent and row, and a last one with the count and the SHA-256 of all before it. The
//! same house and the same cursor give the same package, byte by byte.

use crate::error::{Error, Result};
use crate::sync::cursor::Cursor;
use crate::sync::drawers;
use crate::sync::fields::{Fields, bad_line};
use crate::sync::json::{Map, Value, json};
use crate::sync::json_read;
use crate::sync::kept::kept;
use crate::sync::key::{digest, is_key};
use crate::sync::read::content;
use crate::sync::row::RowKind;
use rusqlite::Connection;

/// The version of the format. A program refuses a package of a format it does not know.
pub(crate) const FORMAT: i64 = 1;

/// One row of a package.
pub(crate) struct Line {
    /// Its number in the package, for the messages.
    pub(crate) at: usize,
    /// What it is.
    pub(crate) kind: RowKind,
    /// Its key.
    pub(crate) gid: String,
    /// What it says.
    pub(crate) core: Value,
    /// What helps to bring it.
    pub(crate) extra: Value,
}

/// A package that was read whole and is as it was written.
pub(crate) struct Package {
    /// The node that sends it.
    pub(crate) node: String,
    /// The owner of its house.
    pub(crate) owner: String,
    /// The cursor it starts after.
    pub(crate) since: Cursor,
    /// The cursor it reaches.
    pub(crate) cursor: Cursor,
    /// Up to where the sender has received from each node.
    pub(crate) seen: Vec<(String, Cursor)>,
    /// The lines of drawers and agents, with their numbers.
    pub(crate) house: Vec<(usize, Value)>,
    /// The rows.
    pub(crate) lines: Vec<Line>,
}

/// The id of this node.
pub(crate) fn node_id(conn: &Connection) -> Result<String> {
    use rusqlite::OptionalExtension;
    conn.query_row("SELECT value FROM meta WHERE key = 'node_id'", [], |row| {
        row.get(0)
    })
    .optional()?
    .ok_or_else(|| {
        Error::Storage(
            "this house has no node id; give it one with `kioku sync new-node`".to_owned(),
        )
    })
}

fn header(conn: &Connection, since: &Cursor, cursor: &Cursor) -> Result<Value> {
    let mut seen = Map::default();
    let peers = conn
        .prepare("SELECT node, received FROM sync_peer ORDER BY node")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<std::result::Result<Vec<(String, String)>, _>>()?;
    for (node, received) in peers {
        seen.insert(node, Value::String(received));
    }
    Ok(json!({
        "kioku_sync": FORMAT,
        "node": node_id(conn)?,
        "owner": crate::task_owner::owner_name(conn)?,
        "since": since.to_string(),
        "cursor": cursor.to_string(),
        "seen": seen,
    }))
}

/// Writes the package of what this node learned after `since`, but for the rows after the first number of `skip` and up to
/// the second one, which the other node has just sent.
pub(crate) fn write(
    conn: &Connection,
    since: &Cursor,
    skip: (i64, i64),
) -> Result<(String, usize)> {
    let cursor = Cursor::newest(conn)?;
    let mut text = format!("{}\n", header(conn, since, &cursor)?);
    for line in drawers::lines(conn)? {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    let rows = conn
        .prepare(
            "SELECT gid, kind, local FROM sync_row WHERE seq > ?1 AND NOT (seq > ?2 AND seq <= ?3) ORDER BY seq",
        )?
        .query_map((since.seq, skip.0, skip.1), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<std::result::Result<Vec<(String, String, String)>, _>>()?;
    for (gid, kind, local) in &rows {
        let kind = RowKind::parse(kind)
            .ok_or_else(|| Error::Storage(format!("the list of the sync has the kind '{kind}'")))?;
        let said = content(conn, kind, local)?;
        let core = kept(conn, gid)?.unwrap_or(said.core);
        let line = json!({ "t": kind.as_str(), "g": gid, "c": core, "x": said.extra });
        text.push_str(&line.to_string());
        text.push('\n');
    }
    let end =
        json!({ "end": i64::try_from(rows.len()).unwrap_or(i64::MAX), "sha256": digest(&text) });
    text.push_str(&end.to_string());
    text.push('\n');
    Ok((text, rows.len()))
}

fn damaged(why: &str) -> Error {
    Error::Refused(format!(
        "the package is cut or damaged: {why}; nothing was imported; export it again"
    ))
}

fn json_line(line: &str, at: usize) -> Result<Value> {
    json_read::parse(line).map_err(|error| bad_line(at, error))
}

/// The body of a package whose last line is the end of it and agrees with what is before.
fn checked(text: &str) -> Result<(&str, usize)> {
    if text.trim().is_empty() {
        return Err(Error::Refused(
            "the package is empty; nothing was imported".to_owned(),
        ));
    }
    let whole = text
        .strip_suffix('\n')
        .ok_or_else(|| damaged("its last line does not end"))?;
    let (body, last) = whole
        .rsplit_once('\n')
        .ok_or_else(|| damaged("it has a single line"))?;
    let end: Value = json_read::parse(last).map_err(|_| damaged("it has no last line"))?;
    let count = end
        .get("end")
        .and_then(Value::as_i64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(|| damaged("it has no last line"))?;
    let said = end.get("sha256").and_then(Value::as_str);
    // The sum is of the body with the end of its last line, which is there in the text.
    let summed = text.get(..=body.len()).unwrap_or_default();
    if said != Some(digest(summed).as_str()) {
        return Err(damaged("its SHA-256 is not the one it says"));
    }
    Ok((body, count))
}

fn row(value: &Value, kind: RowKind, at: usize) -> Result<Line> {
    let fields = Fields::of(value, at)?;
    let gid = fields.text("g")?;
    if !is_key(gid) {
        return Err(fields.wrong("g"));
    }
    Ok(Line {
        at,
        kind,
        gid: gid.to_owned(),
        core: fields.any("c").clone(),
        extra: fields.any("x").clone(),
    })
}

/// The node that a package says it comes from and the cursor it starts after, read from its first line alone.
pub(crate) fn origin(text: &str) -> Option<(String, Cursor)> {
    let head: Value = json_read::parse(text.lines().next()?).ok()?;
    let word = |name: &str| head.get(name).and_then(Value::as_str);
    Some((
        word("node")?.to_owned(),
        Cursor::parse(word("since")?).ok()?,
    ))
}

/// Reads a package whole and checks it before anything is written.
pub(crate) fn read(text: &str) -> Result<Package> {
    let (body, count) = checked(text)?;
    let mut lines = body
        .lines()
        .enumerate()
        .map(|(at, line)| (at.saturating_add(1), line));
    let (at, first) = lines
        .next()
        .ok_or_else(|| damaged("it has no first line"))?;
    let head = json_line(first, at)?;
    let fields = Fields::of(&head, at)?;
    let format = fields.number("kioku_sync")?;
    if format != FORMAT {
        return Err(Error::Refused(format!(
            "the package has format {format} and this program knows format {FORMAT}; bring both nodes to the same version of kioku"
        )));
    }
    let node = fields.text("node")?;
    if !is_key(node) {
        return Err(fields.wrong("node"));
    }
    let mut seen = Vec::new();
    for (node, cursor) in Fields::of(fields.any("seen"), at)?.entries() {
        let cursor = cursor.as_str().ok_or_else(|| fields.wrong("seen"))?;
        seen.push((node.clone(), Cursor::parse(cursor)?));
    }
    let mut package = Package {
        node: node.to_owned(),
        owner: fields.text("owner")?.to_owned(),
        since: Cursor::parse(fields.text("since")?)?,
        cursor: Cursor::parse(fields.text("cursor")?)?,
        seen,
        house: Vec::new(),
        lines: Vec::new(),
    };
    for (at, line) in lines {
        let value = json_line(line, at)?;
        let kind = Fields::of(&value, at)?.text("t")?.to_owned();
        if matches!(kind.as_str(), "drawer" | "agent") {
            package.house.push((at, value));
        } else {
            let kind = RowKind::parse(&kind).ok_or_else(|| {
                bad_line(at, &format!("it has the kind '{}'", kind.escape_debug()))
            })?;
            package.lines.push(row(&value, kind, at)?);
        }
    }
    if package.lines.len() != count {
        return Err(damaged("it does not have the rows it says"));
    }
    Ok(package)
}
