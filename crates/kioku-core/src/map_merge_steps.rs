//! The writes of a merge, in the order that the rules of the database ask: the thing that goes is marked first, the things that follow
//! it are changed wave by wave, the cables that would be left with themselves or repeated are retired, the rest of the cables, the
//! mentions and the aliases pass to the thing that stays, and the name of the thing that goes is kept as an alias of the other one.

use crate::error::Error;
use rusqlite::{Connection, ErrorCode, Params};

/// The hour of the database, which the rules of the database want computed in the very statement that writes it.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// The two things of a merge, by number and plain form, and the owner who merges.
pub(crate) struct Pair<'a> {
    /// The thing that goes.
    pub(crate) gone: i64,
    /// The thing that stays.
    pub(crate) stays: i64,
    /// The name of the thing that goes, as stored, and its plain form.
    pub(crate) gone_name: (&'a str, &'a str),
    /// The plain form of the name of the thing that stays.
    pub(crate) stays_plain: &'a str,
    /// The owner.
    pub(crate) owner: &'a str,
}

/// What a merge did, by count.
#[derive(Debug, Default)]
pub(crate) struct Counts {
    /// The live cables that passed.
    pub(crate) cables: usize,
    /// The cables retired because they would have stayed with themselves.
    pub(crate) to_itself: usize,
    /// The cables retired because they would have repeated a live one.
    pub(crate) repeated: usize,
    /// The mentions that passed.
    pub(crate) mentions: usize,
    /// The aliases that passed, with the one of the name of the thing that went when it was written.
    pub(crate) aliases: usize,
    /// The mentions that stayed in the thing that went.
    pub(crate) left: usize,
}

/// The refusal that says that nothing was done when the database refused a write; any other error is as it is everywhere.
pub(crate) fn refused(error: rusqlite::Error, done: &str) -> Error {
    if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) {
        Error::Refused(format!(
            "nothing was {done}: the database refused it: {error}"
        ))
    } else {
        Error::from(error)
    }
}

fn count(conn: &Connection, sql: &str, params: impl Params) -> rusqlite::Result<usize> {
    let number: i64 = conn.query_row(sql, params, |row| row.get(0))?;
    Ok(usize::try_from(number).unwrap_or(0))
}

/// Marks the thing that goes and makes the things that followed it follow the one that stays, with no chain left.
fn mark(conn: &Connection, pair: &Pair<'_>) -> rusqlite::Result<()> {
    conn.execute(
        &format!(
            "UPDATE thing SET merged_at = {NOW}, merged_by = ?1, merged_into = ?2 WHERE id = ?3"
        ),
        (pair.owner, pair.stays, pair.gone),
    )?;
    conn.execute(
        "UPDATE thing SET merged_into = ?1 WHERE merged_into = ?2",
        (pair.stays, pair.gone),
    )?;
    loop {
        let changed = conn.execute(
            "UPDATE thing SET merged_into = ?1 WHERE merged_into IN (SELECT id FROM thing WHERE merged_into = ?1)",
            [pair.stays],
        )?;
        if changed == 0 {
            return Ok(());
        }
    }
}

/// Retires the live cables that would stay with themselves and the ones that would repeat a live cable of the other thing; gives
/// how many of each.
fn retire(conn: &Connection, pair: &Pair<'_>) -> rusqlite::Result<(usize, usize)> {
    let to_itself = conn.execute(
        &format!(
            "UPDATE cable SET retired_at = {NOW}, retired_by = ?3 WHERE retired_at IS NULL \
             AND ((from_thing = ?1 AND to_thing = ?2) OR (from_thing = ?2 AND to_thing = ?1))"
        ),
        (pair.gone, pair.stays, pair.owner),
    )?;
    let repeated = conn.execute(
        &format!(
            "UPDATE cable SET retired_at = {NOW}, retired_by = ?3 \
             WHERE retired_at IS NULL AND (from_thing = ?1 OR to_thing = ?1) AND EXISTS (\
                 SELECT 1 FROM cable AS o WHERE o.retired_at IS NULL AND o.id <> cable.id \
                 AND o.from_thing = CASE WHEN cable.from_thing = ?1 THEN ?2 ELSE cable.from_thing END \
                 AND o.to_thing = CASE WHEN cable.to_thing = ?1 THEN ?2 ELSE cable.to_thing END \
                 AND o.kind = cable.kind AND o.state = cable.state AND o.agent = cable.agent \
                 AND o.memory IS cable.memory AND o.paper IS cable.paper)"
        ),
        (pair.gone, pair.stays, pair.owner),
    )?;
    Ok((to_itself, repeated))
}

/// Passes every cable that has the thing that goes at an end, the live ones and the retired ones, except the ones that joined the two
/// things; gives how many live ones passed.
fn pass_cables(conn: &Connection, pair: &Pair<'_>) -> rusqlite::Result<usize> {
    const JOINED: &str = "NOT (from_thing IN (?1, ?2) AND to_thing IN (?1, ?2))";
    let live = count(
        conn,
        &format!(
            "SELECT count(*) FROM cable WHERE retired_at IS NULL AND (from_thing = ?1 OR to_thing = ?1) AND {JOINED}"
        ),
        (pair.gone, pair.stays),
    )?;
    conn.execute(
        &format!(
            "UPDATE cable SET from_thing = CASE WHEN from_thing = ?1 THEN ?2 ELSE from_thing END, \
             to_thing = CASE WHEN to_thing = ?1 THEN ?2 ELSE to_thing END \
             WHERE (from_thing = ?1 OR to_thing = ?1) AND {JOINED}"
        ),
        (pair.gone, pair.stays),
    )?;
    Ok(live)
}

/// Reconciles the mentions of both things by memory and passes the ones that the other thing does not have; gives how many passed and
/// how many stayed in the thing that goes. No mention is retired.
fn pass_mentions(conn: &Connection, pair: &Pair<'_>) -> rusqlite::Result<(usize, usize)> {
    let ends = (pair.gone, pair.stays);
    conn.execute(
        "UPDATE mention SET retired_at = NULL, retired_by = NULL, by_cable = \
         (SELECT x.by_cable FROM mention AS x WHERE x.thing = ?1 AND x.memory = mention.memory AND x.retired_at IS NULL) \
         WHERE thing = ?2 AND retired_at IS NOT NULL AND EXISTS \
         (SELECT 1 FROM mention AS x WHERE x.thing = ?1 AND x.memory = mention.memory AND x.retired_at IS NULL)",
        ends,
    )?;
    conn.execute(
        "UPDATE mention SET by_cable = 0 WHERE thing = ?2 AND by_cable = 1 AND retired_at IS NULL AND EXISTS \
         (SELECT 1 FROM mention AS x WHERE x.thing = ?1 AND x.memory = mention.memory AND x.retired_at IS NULL AND x.by_cable = 0)",
        ends,
    )?;
    let passed = conn.execute(
        "UPDATE mention SET thing = ?2 WHERE thing = ?1 AND NOT EXISTS \
         (SELECT 1 FROM mention AS y WHERE y.memory = mention.memory AND y.thing = ?2)",
        ends,
    )?;
    let left = count(
        conn,
        "SELECT count(*) FROM mention WHERE thing = ?1",
        [pair.gone],
    )?;
    Ok((passed, left))
}

/// Passes the aliases of the thing that goes, except the one that has the plain form of the name of either thing and the ones that the
/// other thing already has, and keeps the name of the thing that goes as an alias of the other one, with no memory and in the name of
/// the owner, unless it is called as the other one; gives how many were written or passed.
fn pass_aliases(conn: &Connection, pair: &Pair<'_>) -> rusqlite::Result<usize> {
    let (name, plain) = pair.gone_name;
    let mut passed = conn.execute(
        "UPDATE thing_alias SET thing = ?2 WHERE thing = ?1 AND plain <> ?3 AND plain <> ?4 AND NOT EXISTS \
         (SELECT 1 FROM thing_alias AS y WHERE y.thing = ?2 AND y.plain = thing_alias.plain)",
        (pair.gone, pair.stays, pair.stays_plain, plain),
    )?;
    if plain != pair.stays_plain {
        passed = passed.saturating_add(conn.execute(
            "INSERT OR IGNORE INTO thing_alias (thing, alias, plain, memory, agent) VALUES (?1, ?2, ?3, NULL, ?4)",
            (pair.stays, name, plain, pair.owner),
        )?);
    }
    Ok(passed)
}

/// Writes the whole merge; the caller keeps it all in one transaction.
///
/// # Errors
/// Returns the error of the database for the step that it refused.
pub(crate) fn write(conn: &Connection, pair: &Pair<'_>) -> rusqlite::Result<Counts> {
    mark(conn, pair)?;
    let (to_itself, repeated) = retire(conn, pair)?;
    let cables = pass_cables(conn, pair)?;
    let (mentions, left) = pass_mentions(conn, pair)?;
    let aliases = pass_aliases(conn, pair)?;
    Ok(Counts {
        cables,
        to_itself,
        repeated,
        mentions,
        aliases,
        left,
    })
}
