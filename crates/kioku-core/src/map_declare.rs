//! Declaring what a memory talks about: the things it names, the other names it gives them and the mention of each thing. It is
//! one transaction that takes the turn to write: when something fails nothing is written, and the good things are not either.

use crate::agent::{self, AgentInfo};
use crate::chain;
use crate::connection::Store;
use crate::error::{Error, Result};
use crate::map_alias::Given;
use crate::map_find::drawer_class;
use crate::map_name::{AliasSpec, ThingRef, kind_list};
use crate::map_reach::{DrawerClass, MapViewer};
use crate::map_resolve::{How, Mode, Resolved, Resolver};
use crate::memory;
use crate::render::escape_line;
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
    /// Whether a thing that is named with its kind is made in the drawer of the memory even when it exists in `home`.
    pub here: bool,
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
}

/// Whether a name that is not found may be made without a kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Bare {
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

impl Resolver<'_> {
    /// The thing a name stands for, made when it does not exist. `Ok(None)` means that a name with no kind was not found and the
    /// answer can wait for the aliases of the same order.
    fn settle(
        &self,
        thing: &ThingRef,
        here: bool,
        bare: Bare,
        wait: bool,
    ) -> Result<Option<Resolved>> {
        if let Some(found) = self.search(thing, Mode::Declare { here })? {
            return Ok(Some(found));
        }
        if thing.thing.kind.is_some() || bare == Bare::Makes {
            return self.create(&thing.thing).map(Some);
        }
        if wait {
            return Ok(None);
        }
        Err(Error::Refused(format!(
            "'{}' needs a kind: it is not a thing yet, so say it as <name>:<kind> (the kinds are: {})",
            escape_line(&thing.thing.name),
            kind_list()
        )))
    }

    fn mention(&self, memory: i64, thing: i64) -> Result<()> {
        let present = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM mention WHERE memory = ?1 AND thing = ?2)",
            (memory, thing),
            |row| row.get::<_, bool>(0),
        )?;
        if !present {
            self.conn.execute(
                "INSERT INTO mention (memory, thing, agent) VALUES (?1, ?2, ?3)",
                (memory, thing, &self.agent.name),
            )?;
        }
        Ok(())
    }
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
    let wait = !request.aliases.is_empty() && bare == Bare::Asks;
    let mut settled: Vec<(usize, Resolved)> = Vec::new();
    let mut waiting = Vec::new();
    for (index, thing) in request.things.iter().enumerate() {
        match resolver.settle(thing, request.here, bare, wait)? {
            Some(found) => settled.push((index, found)),
            None => waiting.push((index, thing)),
        }
    }
    let mut aliases = Vec::new();
    for spec in request.aliases {
        aliases.push(resolver.give_alias(request.memory, spec)?);
    }
    for (index, thing) in waiting {
        if let Some(found) = resolver.settle(thing, request.here, bare, false)? {
            settled.push((index, found));
        }
    }
    settled.sort_by_key(|(index, _)| *index);
    let mut things: Vec<WiredThing> = Vec::new();
    let mut ids: Vec<i64> = Vec::new();
    for (_, found) in settled {
        if ids.contains(&found.id) {
            continue;
        }
        ids.push(found.id);
        resolver.mention(request.memory, found.id)?;
        things.push(WiredThing {
            name: found.name,
            kind: found.kind,
            drawer: found.drawer,
            how: found.how,
            via: found.via,
        });
    }
    Ok(Wired {
        memory: request.memory,
        drawer,
        things,
        aliases,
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
            here: false,
        };
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let wired = declare(&tx, caller, &request, Bare::Makes)?;
        tx.commit()?;
        Ok(wired)
    }
}
