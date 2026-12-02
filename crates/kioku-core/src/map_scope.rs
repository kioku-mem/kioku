//! Where `kioku thing` looks for a name: the drawer of the folder, the drawer that was asked for or every drawer, and `home` after
//! a single drawer. A drawer that the caller does not see is refused as one that does not exist.

use crate::agent::AgentInfo;
use crate::drawer;
use crate::error::{Error, Result};
use crate::map_find::drawer_class;
use crate::map_reach::{DrawerClass, DrawerPlace, MapViewer};
use crate::map_reject::{drawers_named, unknown_drawer};
use crate::search::Scope;
use rusqlite::Connection;

/// The places a name is looked for.
pub(crate) struct Looking {
    /// The drawers of each step, in the order the steps are tried; the search stops at the first step that finds something.
    pub(crate) steps: Vec<Vec<String>>,
    /// Whether the personal drawer was asked for, which only `--drawer personal` does.
    pub(crate) asked_personal: bool,
    /// Whether the caller said where to look, with `--drawer` or `--all`.
    pub(crate) explicit: bool,
    /// Whether every drawer is looked at.
    pub(crate) everywhere: bool,
}

impl Looking {
    /// The drawers of every step.
    pub(crate) fn drawers(&self) -> impl Iterator<Item = &str> {
        self.steps.iter().flatten().map(String::as_str)
    }

    /// What is said of where the search looked.
    pub(crate) fn said(&self) -> String {
        if self.everywhere {
            return "every drawer you see".to_owned();
        }
        let mut steps = self.steps.iter().filter_map(|step| step.first());
        let first = steps.next().map_or("", String::as_str);
        match steps.next() {
            Some(second) => format!("drawer {first} or {second}"),
            None => format!("drawer {first}"),
        }
    }
}

fn home_of(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT id FROM drawer WHERE class = 'home'", [], |row| {
            row.get(0)
        })?,
    )
}

/// A single drawer, and `home` behind it when the caller sees `home` and the drawer is not `home`.
fn single(
    conn: &Connection,
    agent: &AgentInfo,
    chosen: (String, DrawerClass),
    explicit: bool,
) -> Result<Looking> {
    let (id, class) = chosen;
    let asked_personal = class == DrawerClass::Personal;
    let viewer = MapViewer::new(agent, asked_personal);
    let home = home_of(conn)?;
    let sees_home = viewer.sees(DrawerPlace {
        drawer: &home,
        class: DrawerClass::Home,
    });
    let mut steps = Vec::new();
    let behind = id != home && sees_home;
    steps.push(vec![id]);
    if behind {
        steps.push(vec![home]);
    }
    Ok(Looking {
        steps,
        asked_personal,
        explicit,
        everywhere: false,
    })
}

fn named(conn: &Connection, agent: &AgentInfo, token: &str) -> Result<Looking> {
    let found = match drawer::lookup(conn, token)? {
        Some(id) => drawer_class(conn, &id)?.map(|class| (id, class)),
        None => None,
    };
    let seen = found.filter(|(id, class)| {
        MapViewer::new(agent, *class == DrawerClass::Personal).sees(DrawerPlace {
            drawer: id,
            class: *class,
        })
    });
    match seen {
        Some(chosen) => single(conn, agent, chosen, true),
        None => Err(unknown_drawer(conn, &MapViewer::new(agent, false), token)?),
    }
}

fn here(conn: &Connection, agent: &AgentInfo, path: Option<&str>) -> Result<Looking> {
    let id: Option<String> = match path {
        Some(path) => drawer::by_path(conn, path)?,
        None => None,
    };
    let Some(id) = id else {
        return Err(Error::Refused(
            "cannot tell which drawer this folder belongs to; pass --drawer <id> to look in one drawer or --all to look in every drawer"
                .to_owned(),
        ));
    };
    if !agent.drawers.is_empty() && !agent.drawers.contains(&id) {
        return Err(Error::Refused(format!(
            "agent '{}' is tied to other drawers and cannot look here; pass --drawer <id>",
            agent.name
        )));
    }
    let class = drawer_class(conn, &id)?.ok_or_else(|| {
        Error::Storage("a folder belongs to a drawer that does not exist".to_owned())
    })?;
    single(conn, agent, (id, class), false)
}

/// Works out the places to look for the scope that was asked.
///
/// # Errors
/// Returns a refusal for a drawer that does not exist or that the caller does not see, for a folder that belongs to no drawer or to
/// one that the caller is not tied to, and an error when the database cannot be read.
pub(crate) fn locate(conn: &Connection, agent: &AgentInfo, scope: Scope<'_>) -> Result<Looking> {
    match scope {
        Scope::All => {
            let viewer = MapViewer::new(agent, false);
            Ok(Looking {
                steps: vec![drawers_named(conn, &viewer)?],
                asked_personal: false,
                explicit: true,
                everywhere: true,
            })
        }
        Scope::Drawer(token) => named(conn, agent, token),
        Scope::Here(path) => here(conn, agent, path),
    }
}
