//! Declaring what a memory talks about: the things it names, the other names it gives them, the cables it says and the
//! ones it retires, and the mention of each thing. It is
//! one transaction that takes the turn to write: when something fails nothing is written, and the good things are not either.
//! The order is done in steps (`map_steps`): the things with a kind, the aliases, the other things, and then the mentions.

use crate::agent::{self, AgentInfo};
use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_alias::Given;
use crate::map_cable::WiredCable;
use crate::map_cable_text::{CableSpec, RetireSpec};
use crate::map_cap::check_phrases;
use crate::map_find::drawer_class;
use crate::map_name::{AliasSpec, ThingRef};
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_resolve::{How, Resolver};
use crate::map_retire::RetiredCable;
use crate::map_steps as steps;
use crate::map_stop as stop;
use crate::memory;
use rusqlite::{Connection, TransactionBehavior};

/// What a memory is said to talk about.
#[derive(Clone, Copy, Debug)]
pub struct WireRequest<'a> {
    /// The number of the memory.
    pub memory: i64,
    /// The things it names, as they were written.
    pub things: &'a [ThingRef],
    /// The other names it gives to things.
    pub aliases: &'a [AliasSpec],
    /// The cables it says.
    pub cables: &'a [CableSpec],
    /// The unions whose cables it retires.
    pub retires: &'a [RetireSpec],
    /// Whether a thing that is named with its kind is made in the drawer of the memory even when it exists in `home`.
    pub here: bool,
    /// Whether the order is repeated after it stopped for similar things: the things are made anyway.
    pub new: bool,
}

/// A thing that was named.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WiredThing {
    /// Its name as it is stored.
    pub name: String,
    /// Its kind.
    pub kind: Option<String>,
    /// Its drawer.
    pub drawer: String,
    /// What was done with it.
    pub how: How,
    /// The alias by which it was found, if it was found by one.
    pub via: Option<String>,
}

/// What a declaration did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wired {
    /// The number of the memory.
    pub memory: i64,
    /// The drawer of the memory, the one that the answers do not repeat on each thing.
    pub drawer: String,
    /// The things named, each once, in the order they were first named.
    pub things: Vec<WiredThing>,
    /// The aliases, in the order they were given.
    pub aliases: Vec<Given>,
    /// The cables retired, by union in the order they were written.
    pub retired: Vec<RetiredCable>,
    /// The cables said, in the order they were written.
    pub cables: Vec<WiredCable>,
    /// The things whose mention was retired because only a cable that was retired held it, as the answers write them.
    pub mentions_retired: Vec<String>,
}

/// Whether a name that is not found may be made without a kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Bare {
    /// The command asks for the kind (`wire`).
    Asks,
    /// The thing is made without a kind (`save --thing`).
    Makes,
}

fn memory_drawer(
    conn: &Connection,
    agent: &AgentInfo,
    number: i64,
) -> Result<(String, DrawerClass)> {
    chain::require_writer(agent, "wire")?;
    let row = chain::find(conn, agent, number)?;
    let class = chain::class_of(conn, &row.drawer)?;
    if class == "system" {
        return Err(chain::missing(number));
    }
    if row.state != "current" {
        return Err(chain::not_current(conn, &row)?);
    }
    if class == "personal" && !agent.personal {
        return Err(Error::Refused(format!(
            "memory #{number} is in the personal drawer: only the owner and the agents the owner allowed there declare what it says"
        )));
    }
    memory::check_may_write(agent, &row.drawer, &class)?;
    let class = drawer_class(conn, &row.drawer)?
        .ok_or_else(|| Error::Storage("a memory is in a drawer that does not exist".to_owned()))?;
    Ok((row.drawer, class))
}

fn declare(
    conn: &Connection,
    caller: &str,
    request: &WireRequest<'_>,
    bare: Bare,
) -> Result<Wired> {
    let agent = agent::load(conn, caller)?
        .ok_or_else(|| Error::UnknownAgent(caller.escape_debug().to_string()))?;
    let (drawer, class) = memory_drawer(conn, &agent, request.memory)?;
    check_phrases(conn, request.memory, (request.cables, request.retires))?;
    let home: String = conn.query_row("SELECT id FROM drawer WHERE class = 'home'", [], |row| {
        row.get(0)
    })?;
    let resolver = Resolver {
        conn,
        agent: &agent,
        viewer: MapViewer::new(&agent, class == DrawerClass::Personal),
        drawer: &drawer,
        class,
        home,
    };
    let until = stop::before(conn)?;
    let steps::Resolution {
        settled,
        aliases,
        cabling,
        failures,
    } = steps::resolve(&resolver, request, bare)?;
    let blocks = if bare == Bare::Asks {
        resolver.alike_to_new(request.here, until, &settled)?
    } else {
        Vec::new()
    };
    stop::decide(request.memory, request.new, failures.first(), &blocks)?;
    let cabling = cabling
        .ok_or_else(|| Error::Storage("an order that was refused was not stopped".to_owned()))?;
    let named = steps::one_each(&resolver, settled)?;
    for (id, _) in &named {
        resolver.mention(request.memory, *id)?;
    }
    let things = named.into_iter().map(|(_, thing)| thing).collect();
    let cabled = resolver.cabling_mentions(request.memory, cabling)?;
    Ok(Wired {
        memory: request.memory,
        drawer,
        things,
        aliases,
        retired: cabled.retired,
        cables: cabled.cables,
        mentions_retired: cabled.mentions_retired,
    })
}

impl Store {
    /// Says what a memory talks about: makes the things it names that do not exist, gives the aliases and records the mention of
    /// each thing, in the name of `caller`.
    ///
    /// # Errors
    /// Returns an error, and writes nothing, when the caller is not registered, is a worker or may not write in the drawer of the
    /// memory, when the memory is not usable, or when a name or an alias is refused.
    pub fn wire(&mut self, caller: &str, request: &WireRequest<'_>) -> Result<Wired> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let wired = declare(&tx, caller, request, Bare::Asks)?;
        tx.commit()?;
        Ok(wired)
    }

    /// Notes the things that a memory just saved talks about, with the same rules as `wire`; a thing that does not exist and has
    /// no kind is made without one.
    ///
    /// # Errors
    /// The errors of `wire`.
    pub fn note_things(&mut self, caller: &str, memory: i64, things: &[ThingRef]) -> Result<Wired> {
        let request = WireRequest {
            memory,
            things,
            aliases: &[],
            cables: &[],
            retires: &[],
            here: false,
            new: false,
        };
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let wired = declare(&tx, caller, &request, Bare::Makes)?;
        tx.commit()?;
        Ok(wired)
    }
}
