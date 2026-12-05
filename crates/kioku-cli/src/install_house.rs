//! The house and the agent that `kioku admin install` shows a plan for: a house that is there, or the place where one would
//! open, and the agent that every platform would start. Nothing here opens a house that is not there.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_file::shown;
use crate::session::{current_dir, locate_home};
use kioku_core::{AgentKind, Store, names};
use std::path::{Path, PathBuf};

/// The agent of the simple mode when none is given.
const DEFAULT_AGENT: &str = "assistant";

/// The house that the plan is for.
pub(crate) enum House {
    /// A house that is there, with the owner as the caller.
    Exists { home: PathBuf, store: Store },
    /// A place where the run would open one, with its owner.
    Opens { home: PathBuf, owner: String },
}

impl House {
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Exists { home, .. } | Self::Opens { home, .. } => home,
        }
    }
}

fn not_valid(what: &str, name: &str) -> Failure {
    Failure::refused(format!(
        "{what} name '{}' is not valid: use 1 to 64 lowercase letters, digits, '-' or '_', with no leading '-'",
        plain(name)
    ))
}

/// The folder of `--home`, which has to be there.
fn folder(given: &str) -> Result<PathBuf, Failure> {
    let missing = || {
        Failure::refused(format!(
            "--home {} is not a folder that exists\nhint: make the folder first; the installer does not make it",
            plain(given)
        ))
    };
    let home = std::fs::canonicalize(current_dir()?.join(given)).map_err(|_| missing())?;
    if home.is_dir() {
        Ok(home)
    } else {
        Err(missing())
    }
}

fn exists_in(home: &Path) -> Failure {
    Failure::refused(format!("a house already exists in {}", shown(home)))
}

/// Finds the house, or the place where one would open. A house that is there is the one of the caller, who has to be its
/// owner; nobody can say who the owner is while there is none. `--home` and `--owner` are for opening one, so they are
/// refused when there is one.
pub(crate) fn find_house(
    (home, owner): (Option<&str>, Option<&str>),
    caller: Option<&str>,
) -> Result<House, Failure> {
    if let Ok(found) = locate_home() {
        if home.is_some() || owner.is_some() {
            return Err(exists_in(&found));
        }
        let store = Store::open(&found)?;
        store.require_owner(caller)?;
        return Ok(House::Exists { home: found, store });
    }
    let Some(given) = home else {
        return Err(Failure::refused(
            "there is no house here and --home does not say where to open one\nhint: give --home <folder> and --owner <name>, or work inside a house",
        ));
    };
    let Some(owner) = owner else {
        return Err(Failure::refused(
            "--owner is needed to open a house; the name is never guessed",
        ));
    };
    names::check_agent(owner).map_err(|_| not_valid("owner", owner))?;
    let found = folder(given)?;
    if found.join(kioku_core::home::MARK_DIR).is_dir() {
        return Err(exists_in(&found));
    }
    Ok(House::Opens {
        home: found,
        owner: owner.to_owned(),
    })
}

/// What a run did about the house.
#[derive(Default)]
pub(crate) struct Settled {
    /// The house was opened by this run.
    pub(crate) opened: bool,
    /// The agent was registered by this run.
    pub(crate) added: bool,
}

/// Opens the house that the plan said would open, with the same code as `kioku admin init`, and registers the agent that is
/// not registered yet, with the same code as `kioku admin agent add`. `done` says how far it got when it stops.
pub(crate) fn settle(
    house: House,
    (agent, registered): (&str, bool),
    done: &mut Settled,
) -> Result<(), Failure> {
    let mut store = match house {
        House::Exists { store, .. } => store,
        House::Opens { home, owner } => {
            let store = Store::create(&home, &owner)?;
            done.opened = true;
            store
        }
    };
    if !registered {
        store.add_agent(agent, AgentKind::Agent, false, &[])?;
        done.added = true;
    }
    Ok(())
}

/// The agent of every platform, and whether the house knows it already. It cannot be the owner: a setting must not hand the
/// orders of the owner to a model.
pub(crate) fn find_agent(given: Option<&str>, house: &House) -> Result<(String, bool), Failure> {
    let name = given.unwrap_or(DEFAULT_AGENT);
    names::check_agent(name).map_err(|_| not_valid("agent", name))?;
    let known = match house {
        House::Exists { store, .. } => store
            .agents()?
            .into_iter()
            .find(|agent| agent.name == name)
            .map(|agent| agent.kind),
        House::Opens { owner, .. } => (owner == name).then_some(AgentKind::Owner),
    };
    match known {
        Some(AgentKind::Owner) => Err(Failure::refused(format!(
            "agent '{}' is the owner of the house; a platform has to start an agent that is not the owner\nhint: give another name with --agent",
            plain(name)
        ))),
        known => Ok((name.to_owned(), known.is_some())),
    }
}
