//! Common areas: the owner marks an area as common to the drawers under a folder of the house, or to one drawer, and
//! takes the mark away. Which drawers an area is common to is worked out when it is read; a mark writes nothing else.

use crate::connection::Store;
use crate::drawer;
use crate::drawer_folder::{Given, parse};
use crate::error::{Error, Result};
use crate::render::escape_line;
use crate::task_owner::owner_name;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// Where a mark points, as a person typed it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommonTarget<'a> {
    /// A folder of the house, relative to it or absolute inside it.
    Folder(&'a str),
    /// A drawer, by its id or an alias.
    Drawer(&'a str),
}

/// Where a mark points, as it is stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommonPlace {
    /// A clean folder, relative to the house.
    Folder(String),
    /// The id of a drawer.
    Drawer(String),
}

/// A mark that was put or taken away, with the drawers the area is common to afterwards.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommonMark {
    /// The id of the area.
    pub area: String,
    /// What it points at.
    pub place: CommonPlace,
    /// The ids of the drawers the area is common to now, by id.
    pub enters: Vec<String>,
}

/// An area with at least one mark, as the list of marks tells it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarkedArea {
    /// The id of the area.
    pub id: String,
    /// Its short name.
    pub name: String,
    /// The drawer it lives in.
    pub drawer: String,
    /// The folders it is common to, in order.
    pub folders: Vec<String>,
    /// The drawers it is common to, by id.
    pub drawers: Vec<String>,
    /// The drawers it is common to now, by id.
    pub enters: Vec<String>,
}

/// The pairs of an area and a drawer to which the area is common now: the area is alive, the drawer is not its own, a
/// mark reaches the drawer (by the drawer, or by a folder above its root), and neither lives in the personal or the
/// internal drawer. `t` is the area and `d` the drawer.
pub(crate) const COMMON_PAIR: &str = "t.area = 1 AND t.state <> 'closed' AND d.id <> t.drawer \
     AND d.class NOT IN ('personal', 'system') \
     AND (SELECT class FROM drawer WHERE id = t.drawer) NOT IN ('personal', 'system') \
     AND EXISTS (SELECT 1 FROM common_area AS c WHERE c.area = t.id AND (c.drawer = d.id \
         OR (c.folder IS NOT NULL AND d.path IS NOT NULL AND substr(d.path, 1, length(c.folder) + 1) = c.folder || '/')))";

/// The drawers an area is common to now, by id.
pub(crate) fn enters(conn: &Connection, area: &str) -> Result<Vec<String>> {
    let mut statement = conn.prepare(&format!(
        "SELECT d.id FROM task AS t, drawer AS d WHERE t.id = ?1 AND {COMMON_PAIR} ORDER BY d.id"
    ))?;
    let found = statement
        .query_map([area], |row| row.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(found)
}

struct AreaRow {
    drawer: String,
    state: String,
    area: bool,
}

fn area_row(conn: &Connection, id: &str) -> Result<AreaRow> {
    let found = conn
        .query_row(
            "SELECT drawer, state, area FROM task WHERE id = ?1",
            [id],
            |row| {
                Ok(AreaRow {
                    drawer: row.get(0)?,
                    state: row.get(1)?,
                    area: row.get(2)?,
                })
            },
        )
        .optional()?;
    found.ok_or_else(|| {
        Error::Refused(format!(
            "there is no task '{}'; `kioku list --areas --all` lists the areas",
            escape_line(id)
        ))
    })
}

fn refuse_not_markable(conn: &Connection, id: &str, row: &AreaRow) -> Result<()> {
    if !row.area {
        return Err(Error::Refused(format!(
            "the task {id} is not an area: only an area is common; mark the area it hangs from, or open an area with `kioku open --area <title> --name <name> --why <why>`"
        )));
    }
    if row.state == "closed" {
        return Err(Error::Refused(format!(
            "the area {id} is closed and a closed area is common to nobody: reopen it with `kioku reopen {id} --reason <why>` and mark it then"
        )));
    }
    let class: String = conn.query_row(
        "SELECT class FROM drawer WHERE id = ?1",
        [&row.drawer],
        |found| found.get(0),
    )?;
    if class == "personal" || class == "system" {
        return Err(Error::Refused(format!(
            "the area {id} lives in a personal or internal drawer: what is personal never becomes common; keep it there"
        )));
    }
    Ok(())
}

/// Reads where a mark points. A folder that is the house itself, or outside it, is read for a removal as a folder that
/// is not marked; for a new mark it is refused.
fn place(
    store_home: &std::path::Path,
    tx: &Connection,
    target: CommonTarget<'_>,
    putting: bool,
) -> Result<CommonPlace> {
    match target {
        CommonTarget::Drawer(token) => Ok(CommonPlace::Drawer(drawer::resolve(tx, token)?)),
        CommonTarget::Folder(given) => Ok(CommonPlace::Folder(match parse(store_home, given)? {
            Given::Below(path) => path,
            Given::Root if putting => {
                return Err(Error::Refused(
                    "the house itself is not a folder to mark: it would reach every drawer; give a folder below it, or use --drawer <drawer> for one drawer".to_owned(),
                ));
            }
            Given::Root => ".".to_owned(),
            Given::Outside if putting => {
                return Err(Error::Refused(format!(
                    "the folder '{}' is outside the house: give a folder inside it",
                    escape_line(given)
                )));
            }
            Given::Outside => given.to_owned(),
        })),
    }
}

fn shown(place: &CommonPlace) -> String {
    match place {
        CommonPlace::Folder(path) => format!("folder '{}'", escape_line(path)),
        CommonPlace::Drawer(id) => format!("drawer {id}"),
    }
}

fn columns(place: &CommonPlace) -> (Option<&str>, Option<&str>) {
    match place {
        CommonPlace::Folder(path) => (Some(path), None),
        CommonPlace::Drawer(id) => (None, Some(id)),
    }
}

impl Store {
    /// Marks an area as common to a folder of the house or to a drawer. Only the owner does it; the caller is checked by
    /// the command.
    ///
    /// # Errors
    /// Returns an error when the task does not exist, is not an area, is closed or lives in the personal or the internal
    /// drawer, when the target is the personal drawer, the drawer of the area, a drawer that does not exist, the house
    /// itself or a folder outside it, or when the area already has that mark.
    pub fn mark_common(&mut self, area: &str, target: CommonTarget<'_>) -> Result<CommonMark> {
        let home = self.home.clone();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let given = place(&home, &tx, target, true)?;
        let row = area_row(&tx, area)?;
        refuse_not_markable(&tx, area, &row)?;
        if let CommonPlace::Drawer(id) = &given {
            let class: String =
                tx.query_row("SELECT class FROM drawer WHERE id = ?1", [id], |found| {
                    found.get(0)
                })?;
            if class == "personal" {
                return Err(Error::Refused(
                    "the personal drawer is never common: what is common stays out of what is personal; mark a drawer of work or a folder".to_owned(),
                ));
            }
            if *id == row.drawer {
                return Err(Error::Refused(format!(
                    "the area {area} lives in the drawer {id}, its own drawer: what it holds is already there; mark another drawer or a folder"
                )));
            }
        }
        let (folder, drawer) = columns(&given);
        let twice: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM common_area WHERE area = ?1 AND folder IS ?2 AND drawer IS ?3)",
            (area, folder, drawer),
            |found| found.get(0),
        )?;
        if twice {
            return Err(Error::Refused(format!(
                "the area {area} is already marked with {}; `kioku admin common` lists the marks",
                shown(&given)
            )));
        }
        let owner = owner_name(&tx)?;
        tx.execute(
            "INSERT INTO common_area (area, folder, drawer, agent) VALUES (?1, ?2, ?3, ?4)",
            (area, folder, drawer, &owner),
        )?;
        let reached = enters(&tx, area)?;
        tx.commit()?;
        Ok(CommonMark {
            area: area.to_owned(),
            place: given,
            enters: reached,
        })
    }

    /// Takes one mark away from an area; the other marks stay. An area that is closed has its marks taken away too.
    ///
    /// # Errors
    /// Returns an error when the task does not exist, the target is not readable, or the area has no such mark.
    pub fn unmark_common(&mut self, area: &str, target: CommonTarget<'_>) -> Result<CommonMark> {
        let home = self.home.clone();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let given = place(&home, &tx, target, false)?;
        area_row(&tx, area)?;
        let (folder, drawer) = columns(&given);
        let removed = tx.execute(
            "DELETE FROM common_area WHERE area = ?1 AND folder IS ?2 AND drawer IS ?3",
            (area, folder, drawer),
        )?;
        if removed == 0 {
            return Err(Error::Refused(format!(
                "nothing removed: the area {area} is not marked with {}; `kioku admin common` lists the marks",
                shown(&given)
            )));
        }
        let reached = enters(&tx, area)?;
        tx.commit()?;
        Ok(CommonMark {
            area: area.to_owned(),
            place: given,
            enters: reached,
        })
    }

    /// The areas that have at least one mark, by id, each with its marks and the drawers it is common to now.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn common_marks(&self) -> Result<Vec<MarkedArea>> {
        let mut statement = self.conn.prepare(
            "SELECT t.id, coalesce(t.name, ''), t.drawer FROM task AS t \
             WHERE EXISTS (SELECT 1 FROM common_area AS c WHERE c.area = t.id) ORDER BY t.id",
        )?;
        let areas = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<std::result::Result<Vec<(String, String, String)>, _>>()?;
        let mut folders = self.conn.prepare(
            "SELECT folder FROM common_area WHERE area = ?1 AND folder IS NOT NULL ORDER BY folder",
        )?;
        let mut drawers = self.conn.prepare(
            "SELECT drawer FROM common_area WHERE area = ?1 AND drawer IS NOT NULL ORDER BY drawer",
        )?;
        let mut listed = Vec::new();
        for (id, name, home) in areas {
            listed.push(MarkedArea {
                folders: folders
                    .query_map([&id], |row| row.get(0))?
                    .collect::<std::result::Result<_, _>>()?,
                drawers: drawers
                    .query_map([&id], |row| row.get(0))?
                    .collect::<std::result::Result<_, _>>()?,
                enters: enters(&self.conn, &id)?,
                id,
                name,
                drawer: home,
            });
        }
        Ok(listed)
    }
}
