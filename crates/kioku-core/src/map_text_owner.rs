//! The owner applies the wiring of a saved memory to the memories already saved: the current memories of a drawer, or of
//! every drawer but the personal one, from a day on. Without writing it only counts what it would wire.

use crate::agent;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_text::{Catalog, TextThing, mention};
use crate::map_text_save::home;
use crate::memory::{DrawerChoice, choose_drawer};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// What the owner asked for.
#[derive(Clone, Copy, Debug)]
pub struct WireTextAsk<'a> {
    /// The drawer whose memories are wired, or `None` for every drawer but the personal one.
    pub drawer: Option<DrawerChoice<'a>>,
    /// The first day of the memories that count, as `YYYY-MM-DD`, or `None` for all of them.
    pub since: Option<&'a str>,
    /// Whether the mentions are written; without it they are only counted.
    pub write: bool,
}

/// What the wiring did, or would do.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WireTextDone {
    /// The drawer that was asked for, or `None` for every drawer.
    pub drawer: Option<String>,
    /// How many current memories were looked at.
    pub looked: usize,
    /// How many of them gained at least one mention.
    pub memories: usize,
    /// How many mentions were added.
    pub mentions: usize,
    /// Each thing that gained mentions, with how many, the most first.
    pub things: Vec<(TextThing, usize)>,
}

/// A memory to wire: its number, its drawer, the class of the drawer and its text.
type Row = (i64, String, String, String);

fn memories(conn: &Connection, drawer: Option<&str>, since: Option<&str>) -> Result<Vec<Row>> {
    let mut statement = conn.prepare(
        "SELECT m.id, m.drawer, d.class, m.title || char(10) || m.body FROM memory AS m JOIN drawer AS d ON d.id = m.drawer \
         WHERE m.state = 'current' AND d.class <> 'system' \
         AND ((?1 IS NULL AND d.class <> 'personal') OR m.drawer = ?1) \
         AND (?2 IS NULL OR m.created_at >= ?2) ORDER BY m.id",
    )?;
    let rows = statement
        .query_map((drawer, since), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn owner_name(conn: &Connection, caller: Option<&str>) -> Result<String> {
    if let Some(name) = caller {
        return Ok(name.to_owned());
    }
    conn.query_row("SELECT name FROM agent WHERE kind = 'owner'", [], |row| {
        row.get(0)
    })
    .optional()?
    .ok_or_else(|| Error::Storage("the house has no owner".to_owned()))
}

impl Store {
    /// Wires the memories already saved to the things their words name, in the name of the owner, as saving does: each
    /// memory to the things of its drawer and of `home`. A mention that exists, alive or retired, stays as it is. Without
    /// `write` nothing is written and the answer says what would be.
    ///
    /// # Errors
    /// Returns an error, and writes nothing, when the drawer is not known or the database refuses a mention.
    pub fn wire_text_all(
        &mut self,
        caller: Option<&str>,
        ask: &WireTextAsk<'_>,
    ) -> Result<WireTextDone> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let name = owner_name(&tx, caller)?;
        let owner = agent::load(&tx, &name)?
            .ok_or_else(|| Error::UnknownAgent(name.escape_debug().to_string()))?;
        let drawer = ask
            .drawer
            .map(|choice| choose_drawer(&tx, &owner, choice))
            .transpose()?;
        let home = home(&tx)?;
        let rows = memories(&tx, drawer.as_deref(), ask.since)?;
        let mut done = WireTextDone {
            drawer,
            looked: rows.len(),
            ..WireTextDone::default()
        };
        let mut catalogs: Vec<(String, Catalog)> = Vec::new();
        for (memory, drawer, class, text) in rows {
            if !catalogs.iter().any(|(id, _)| *id == drawer) {
                let personal = DrawerClass::from_stored(&class) == Some(DrawerClass::Personal);
                let viewer = MapViewer::new(&owner, personal);
                catalogs.push((
                    drawer.clone(),
                    Catalog::load(&tx, &viewer, &[&drawer, &home])?,
                ));
            }
            let Some((_, catalog)) = catalogs.iter().find(|(id, _)| *id == drawer) else {
                continue;
            };
            let mut gained = false;
            for thing in catalog.find(&text).named {
                let new = if ask.write {
                    mention(&tx, memory, thing.id, &name)?
                } else {
                    tx.query_row(
                        "SELECT NOT EXISTS (SELECT 1 FROM mention WHERE memory = ?1 AND thing = ?2)",
                        (memory, thing.id),
                        |row| row.get::<_, bool>(0),
                    )?
                };
                if new {
                    gained = true;
                    done.mentions = done.mentions.saturating_add(1);
                    match done.things.iter_mut().find(|(one, _)| one.id == thing.id) {
                        Some((_, count)) => *count = count.saturating_add(1),
                        None => done.things.push((thing, 1)),
                    }
                }
            }
            if gained {
                done.memories = done.memories.saturating_add(1);
            }
        }
        done.things.sort_by(|(one, many), (other, more)| {
            more.cmp(many).then_with(|| one.name.cmp(&other.name))
        });
        if ask.write {
            tx.commit()?;
        }
        Ok(done)
    }
}
