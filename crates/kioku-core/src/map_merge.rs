//! Merging a thing into another one, which only the owner does: the thing that goes passes its cables, its mentions and its aliases to the
//! thing that stays, keeps its name as an alias of that one and is marked as merged. Nothing is deleted. It is all written in one
//! transaction, or nothing is.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_find::FoundThing;
use crate::map_merge_steps::{Pair, refused, write};
use crate::map_name::{ThingRef, read_ref};
use crate::map_owner::{Ask, Order, find_one, place_of};
use crate::map_reach::DrawerClass;
use crate::relocate::writer;
use crate::render::escape_line;
use rusqlite::{Connection, TransactionBehavior};

/// A thing as the answer of a merge or a move says it: the name as stored, its kind and its drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Joined {
    /// The name as it is stored.
    pub name: String,
    /// The kind, when it has one.
    pub kind: Option<String>,
    /// The drawer it lives in.
    pub drawer: String,
}

impl From<&FoundThing> for Joined {
    fn from(thing: &FoundThing) -> Self {
        Self {
            name: thing.name.clone(),
            kind: thing.kind.clone(),
            drawer: thing.drawer.clone(),
        }
    }
}

/// A merge that was made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merged {
    /// The thing that went.
    pub gone: Joined,
    /// The thing that stayed.
    pub stays: Joined,
    /// The live cables that passed to the thing that stayed.
    pub cables: usize,
    /// The cables retired because they would have stayed with themselves.
    pub to_itself: usize,
    /// The cables retired because they would have repeated a live cable of the thing that stayed.
    pub repeated: usize,
    /// The mentions that passed.
    pub mentions: usize,
    /// The aliases that passed, with the one that keeps the name of the thing that went when it was written.
    pub aliases: usize,
    /// The mentions that stayed in the thing that went, live or retired.
    pub left: usize,
}

/// Finds the thing that one of the two names of a merge stands for.
fn pick(
    conn: &Connection,
    owner: &crate::agent::AgentInfo,
    written: &str,
    read: &ThingRef,
) -> Result<FoundThing> {
    let place = place_of(conn, owner, read.drawer.as_deref())?;
    find_one(
        conn,
        owner,
        &Ask {
            order: Order::Merge,
            written,
            name: &read.thing,
            place: &place,
        },
    )
}

/// What two things that were found may not be: the same one, or a personal one with another one that is not in its drawer.
fn check_pair(gone: &FoundThing, stays: &FoundThing, written: (&str, &str)) -> Result<()> {
    if gone.id == stays.id {
        return Err(Error::Refused(format!(
            "'{}' and '{}' are the same thing ({}, drawer {}): a thing is not merged into itself",
            escape_line(written.0),
            escape_line(written.1),
            escape_line(&gone.name),
            gone.drawer
        )));
    }
    let personal = |thing: &FoundThing| thing.class == DrawerClass::Personal;
    if (personal(gone) || personal(stays)) && gone.drawer != stays.drawer {
        let inside = if personal(gone) { gone } else { stays };
        return Err(Error::Refused(format!(
            "what is personal does not cross: '{}' is in drawer personal and is merged only with another thing of that drawer",
            escape_line(&inside.name)
        )));
    }
    Ok(())
}

impl Store {
    /// Merges the thing that `from` names into the thing that `into` names, in the name of the owner. Both names are read before either
    /// is looked for.
    ///
    /// # Errors
    /// A usage error for a name badly written; a refusal when a thing or a drawer is not there, when a thing was merged, when a name has
    /// several things, when both are the same or when a personal thing meets another drawer; and, when the database refuses a step, a
    /// refusal that says that nothing was merged.
    pub fn merge_things(&mut self, caller: Option<&str>, from: &str, into: &str) -> Result<Merged> {
        let (first, second) = (read_ref(from)?, read_ref(into)?);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let owner = writer(&tx, caller)?;
        let gone = pick(&tx, &owner, from, &first)?;
        let stays = pick(&tx, &owner, into, &second)?;
        check_pair(&gone, &stays, (from, into))?;
        let pair = Pair {
            gone: gone.id,
            stays: stays.id,
            gone_name: (&gone.name, &gone.plain),
            stays_plain: &stays.plain,
            owner: &owner.name,
        };
        let counts = write(&tx, &pair).map_err(|error| refused(error, "merged"))?;
        tx.commit()?;
        Ok(Merged {
            gone: Joined::from(&gone),
            stays: Joined::from(&stays),
            cables: counts.cables,
            to_itself: counts.to_itself,
            repeated: counts.repeated,
            mentions: counts.mentions,
            aliases: counts.aliases,
            left: counts.left,
        })
    }
}
