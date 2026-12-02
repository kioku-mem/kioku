//! Moving a thing to another drawer, which only the owner does: one row in the table of moves says who, from which drawer to which and
//! when, and the database changes the drawer of the thing. Its aliases, its cables, its mentions and the memories that talk about it
//! are not touched.

use crate::agent::AgentInfo;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_find::FoundThing;
use crate::map_merge::Joined;
use crate::map_merge_steps::refused;
use crate::map_name::read_name;
use crate::map_owner::{Ask, Order, Where, drawer_named, find_one};
use crate::map_reach::DrawerClass;
use crate::relocate::writer;
use crate::render::escape_line;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

/// What is asked of a move: the name as it was written and the two drawers as they were written.
#[derive(Clone, Copy, Debug)]
pub struct MoveAsk<'a> {
    /// The name of the thing, with its kind when one was written; an at sign in it is part of the name.
    pub name: &'a str,
    /// The drawer the thing is in, by its id or an alias.
    pub from: &'a str,
    /// The drawer it goes to, by its id or an alias.
    pub to: &'a str,
}

/// A move that was made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThingMoved {
    /// The thing, with the drawer it left.
    pub thing: Joined,
    /// The drawer it went to.
    pub to: String,
    /// All the aliases that the thing has.
    pub aliases: usize,
    /// All the cables that have the thing at an end, live or retired.
    pub cables: usize,
    /// All the mentions of the thing, live or retired.
    pub mentions: usize,
}

const MERGE_HINT: &str = "merge the two with `kioku admin thing merge`";

/// The two drawers of a move, both named before either is checked for being personal, and neither the same.
fn drawers(conn: &Connection, owner: &AgentInfo, ask: &MoveAsk<'_>) -> Result<(String, String)> {
    let (from, from_class) = drawer_named(conn, owner, ask.from)?;
    let (to, to_class) = drawer_named(conn, owner, ask.to)?;
    if from_class == DrawerClass::Personal || to_class == DrawerClass::Personal {
        return Err(Error::Refused(
            "what is personal does not cross: drawer personal is the personal drawer and its things are never moved to or from another drawer"
                .to_owned(),
        ));
    }
    if from == to {
        return Err(Error::Refused(format!(
            "--from and --to are the same drawer ({from}): there is nothing to move"
        )));
    }
    Ok((from, to))
}

fn kind_said(kind: Option<&str>) -> &str {
    kind.unwrap_or("no kind")
}

/// What the drawer it goes to does not allow: a thing with the same plain form and kind, merged or not, and a live thing with a kind
/// when the moved one has none, or the other way round.
fn destination_free(conn: &Connection, thing: &FoundThing, to: &str) -> Result<()> {
    let taken: Option<(String, Option<String>, Option<i64>)> = conn
        .query_row(
            "SELECT name, kind, merged_into FROM thing WHERE drawer = ?1 AND plain = ?2 AND ifnull(kind, '') = ifnull(?3, '') ORDER BY id LIMIT 1",
            (to, &thing.plain, &thing.kind),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    if let Some((name, kind, merged)) = taken {
        let name = escape_line(&name);
        let said = kind_said(kind.as_deref());
        return Err(Error::Refused(if merged.is_some() {
            format!(
                "drawer {to} already has a merged thing named '{name}' with the same kind ({said}): it keeps that name; merge into the one that stays instead"
            )
        } else {
            format!(
                "drawer {to} already has a thing named '{name}' with the same kind ({said}): {MERGE_HINT}"
            )
        }));
    }
    let other: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT name, kind FROM thing WHERE drawer = ?1 AND plain = ?2 AND merged_into IS NULL AND (kind IS NULL) <> (?3 IS NULL) ORDER BY id LIMIT 1",
            (to, &thing.plain, &thing.kind),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((name, kind)) = other {
        let with = if kind.is_some() { "with" } else { "without" };
        return Err(Error::Refused(format!(
            "drawer {to} has a thing named '{}' {with} a kind: one with a kind and one without cannot be told apart in a drawer; {MERGE_HINT}",
            escape_line(&name)
        )));
    }
    Ok(())
}

fn rows_of(conn: &Connection, sql: &str, thing: i64) -> Result<usize> {
    let number: i64 = conn.query_row(sql, [thing], |row| row.get(0))?;
    Ok(usize::try_from(number).unwrap_or(0))
}

impl Store {
    /// Moves the thing that `ask.name` names in the drawer `ask.from` to the drawer `ask.to`, in the name of the owner. The name is read
    /// before any drawer is looked at, and both drawers before what is personal.
    ///
    /// # Errors
    /// A usage error for a name badly written; a refusal for a drawer that is not there, for what is personal, for the same drawer, for
    /// a thing that is not in the drawer it leaves, was merged or has several in that name, for a destination where the name and kind
    /// are taken or a kind and no kind would meet; and, when the database refuses the row, a refusal that says that nothing was moved.
    pub fn move_thing(&mut self, caller: Option<&str>, ask: &MoveAsk<'_>) -> Result<ThingMoved> {
        let name = read_name(ask.name)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let owner = writer(&tx, caller)?;
        let (from, to) = drawers(&tx, &owner, ask)?;
        let place = Where {
            said: format!("drawer {from}"),
            drawers: vec![from.clone()],
            personal: false,
        };
        let thing = find_one(
            &tx,
            &owner,
            &Ask {
                order: Order::Move,
                written: ask.name,
                name: &name,
                place: &place,
            },
        )?;
        destination_free(&tx, &thing, &to)?;
        tx.execute(
            "INSERT INTO thing_move (thing, from_drawer, to_drawer, agent) VALUES (?1, ?2, ?3, ?4)",
            (thing.id, &from, &to, &owner.name),
        )
        .map_err(|error| refused(error, "moved"))?;
        let aliases = rows_of(
            &tx,
            "SELECT count(*) FROM thing_alias WHERE thing = ?1",
            thing.id,
        )?;
        let cables = rows_of(
            &tx,
            "SELECT count(*) FROM cable WHERE from_thing = ?1 OR to_thing = ?1",
            thing.id,
        )?;
        let mentions = rows_of(
            &tx,
            "SELECT count(*) FROM mention WHERE thing = ?1",
            thing.id,
        )?;
        tx.commit()?;
        Ok(ThingMoved {
            thing: Joined::from(&thing),
            to,
            aliases,
            cables,
            mentions,
        })
    }
}
