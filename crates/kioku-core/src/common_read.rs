//! Reading what is common to a drawer: the live areas of other drawers that the owner marked for it.

use crate::common_area::COMMON_PAIR;
use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::task_area_list::memories_under;
use rusqlite::Connection;

/// Where to read what is common.
#[derive(Clone, Copy, Debug)]
pub enum CommonScope<'a> {
    /// The drawer of the folder the caller is in, relative to the house.
    Here(Option<&'a str>),
    /// A drawer by its id or an alias.
    Drawer(&'a str),
}

/// An area that is common to a drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommonCard {
    /// The id of the area.
    pub id: String,
    /// Its short name.
    pub name: String,
    /// The drawer it lives in.
    pub drawer: String,
    /// The current memories that hang from it, in its drawer, at any level.
    pub memories: i64,
}

/// What is common to a drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommonSeen {
    /// The drawer that was read.
    pub drawer: String,
    /// The areas, by short name and then by id.
    pub areas: Vec<CommonCard>,
}

/// The areas common to `drawer`, by short name (capitals aside) and then by id. An agent tied to some drawers sees
/// only the areas that live in them; the personal drawer is never given anything.
pub(crate) fn areas_of(
    conn: &Connection,
    drawer: &str,
    tied: &[String],
) -> Result<Vec<CommonCard>> {
    let mut statement = conn.prepare(&format!(
        "SELECT t.id, coalesce(t.name, ''), t.drawer FROM task AS t, drawer AS d \
         WHERE d.id = ?1 AND {COMMON_PAIR} ORDER BY lower(t.name), t.id"
    ))?;
    let found = statement
        .query_map([drawer], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    found
        .into_iter()
        .filter(|(_, _, home)| tied.is_empty() || tied.contains(home))
        .map(|(id, name, home)| {
            Ok(CommonCard {
                memories: memories_under(conn, &id, &home)?,
                id,
                name,
                drawer: home,
            })
        })
        .collect()
}

impl Store {
    /// What is common to a drawer, for `caller`. A drawer the caller is tied away from is answered exactly like a
    /// drawer that does not exist.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, the drawer does not exist for it, or the folder is in no
    /// drawer.
    pub fn common_of(&self, caller: &str, scope: CommonScope<'_>) -> Result<CommonSeen> {
        let agent = self.agent(caller)?;
        let id = match scope {
            CommonScope::Drawer(token) => {
                let id = drawer::resolve(&self.conn, token)?;
                if !agent.sees(&id) {
                    return Err(drawer::unknown(token));
                }
                drawer::check_may_read(&agent, &crate::chain::class_of(&self.conn, &id)?)?;
                id
            }
            CommonScope::Here(path) => {
                let id = path
                    .map(|path| drawer::by_path(&self.conn, path))
                    .transpose()?
                    .flatten()
                    .ok_or_else(|| {
                        Error::Refused(
                            "cannot tell which drawer this folder belongs to; pass --drawer <id>"
                                .to_owned(),
                        )
                    })?;
                if !agent.sees(&id) {
                    return Err(Error::Refused(format!(
                        "agent '{}' is tied to other drawers and cannot read here; pass --drawer <id>",
                        agent.name
                    )));
                }
                id
            }
        };
        let areas = areas_of(&self.conn, &id, &agent.drawers)?;
        Ok(CommonSeen { drawer: id, areas })
    }
}
