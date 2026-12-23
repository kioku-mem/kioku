//! The house and the agent that `kioku admin install` shows a plan for: a house that is there, or the place where one would
//! open, and the agent that every platform would start. Nothing here opens a house that is not there.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_file::shown;
use crate::session::{HOME_VAR, current_dir};
use kioku_core::{AgentKind, Store, names};
use std::path::{Path, PathBuf};

/// The agent of the simple mode when none is given.
pub(crate) const DEFAULT_AGENT: &str = "assistant";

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

/// Refuses to open a house for who calls with the name of an agent, also with the one of its owner to be: nobody has said yet
/// who the owner is, so whoever opens the house would rule in it.
pub(crate) fn opens_as_the_person(caller: Option<&str>) -> Result<(), Failure> {
    match caller {
        None => Ok(()),
        Some(_) => Err(Failure::refused(
            "only the owner can open a house, from a terminal and with KIOKU_AGENT unset; an agent works in a house that is there",
        )),
    }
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

/// Whether a folder holds a house.
pub(crate) fn has_house(folder: &Path) -> bool {
    folder.join(kioku_core::home::MARK_DIR).is_dir()
}

/// A house that is there, for its owner: the caller has to be the owner, and `--owner`, when it is given, has to be the
/// name of the owner.
pub(crate) fn existing(
    found: PathBuf,
    owner: Option<&str>,
    caller: Option<&str>,
) -> Result<House, Failure> {
    let store = Store::open(&found)?;
    store.require_owner(caller)?;
    if let Some(said) = owner {
        let holder = store
            .agents()?
            .into_iter()
            .find(|agent| agent.kind == AgentKind::Owner)
            .map(|agent| agent.name);
        if holder.as_deref() != Some(said) {
            let hint =
                holder.map_or_else(String::new, |name| format!(", or say the owner: {name}"));
            return Err(Failure::refused(format!(
                "--owner {} is not the owner of the house in {}\nhint: leave --owner out{hint}",
                plain(said),
                shown(&found)
            )));
        }
    }
    Ok(House::Exists { home: found, store })
}

/// The house of the folder where the command runs, when `--home` is not there or names the same one; a refusal when it
/// names another folder.
fn here(found: PathBuf, home: Option<&str>) -> Result<PathBuf, Failure> {
    let Some(given) = home else {
        return Ok(found);
    };
    let same = folder(given)
        .is_ok_and(|named| std::fs::canonicalize(&found).is_ok_and(|real| real == named));
    if same {
        Ok(found)
    } else {
        Err(Failure::refused(format!(
            "--home {} is not the house of this folder, which is {}\nhint: leave --home out, or run the command from outside the house",
            plain(given),
            shown(&found)
        )))
    }
}

/// Finds the house, or the place where one would open. A house that is there is the one of the caller, who has to be its
/// owner: it is found from the folder where the command runs or by `--home`, and `--owner`, if it is given, has to be that
/// owner. Nobody can say who the owner is while there is no house, so a house is opened only with `--home` and `--owner`.
pub(crate) fn find_house(
    (home, owner): (Option<&str>, Option<&str>),
    caller: Option<&str>,
) -> Result<House, Failure> {
    // The house kept in the home folder of the user is not the house of a folder outside it: taking it here would refuse
    // every `--home` that opens or names another house.
    let var = std::env::var_os(HOME_VAR);
    let near = current_dir().ok().and_then(|cwd| {
        kioku_core::home::locate_near(var.as_deref(), &cwd)
            .ok()
            .flatten()
    });
    if let Some(found) = near {
        return existing(here(found, home)?, owner, caller);
    }
    let Some(given) = home else {
        return Err(Failure::refused(
            "there is no house here and --home does not say where to open one\nhint: give --home <folder> and --owner <name>, or work inside a house",
        ));
    };
    if let Ok(named) = folder(given)
        && has_house(&named)
    {
        return existing(named, owner, caller);
    }
    opens_as_the_person(caller)?;
    let Some(owner) = owner else {
        return Err(Failure::refused(
            "--owner is needed to open a house; the name is never guessed",
        ));
    };
    names::check_agent(owner).map_err(|_| not_valid("owner", owner))?;
    Ok(House::Opens {
        home: folder(given)?,
        owner: owner.to_owned(),
    })
}

/// What a run did about the house.
#[derive(Default)]
pub(crate) struct Settled {
    /// The house was opened by this run.
    pub(crate) opened: bool,
    /// The agents that this run registered, in the order it did.
    pub(crate) added: Vec<String>,
}

/// Opens the house that the plan said would open, with the same code as `kioku admin init`, and registers the agents that are
/// not registered yet (each one is a name and whether the house has it), with the same code as `kioku admin agent add`. `done`
/// says how far it got when it stops.
pub(crate) fn settle(
    house: House,
    agents: &[(String, bool)],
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
    for (agent, registered) in agents {
        if !registered {
            store.add_agent(agent, AgentKind::Agent, false, &[])?;
            done.added.push(agent.clone());
        }
    }
    Ok(())
}

/// The agent `name` of a platform, and whether the house knows it already. It cannot be the owner: a setting must not hand the
/// orders of the owner to a model. `option` is what the way forward names when the name is not allowed.
pub(crate) fn named(name: &str, house: &House, option: &str) -> Result<(String, bool), Failure> {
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
            "agent '{}' is the owner of the house; a platform has to start an agent that is not the owner\nhint: give another name with {option}",
            plain(name)
        ))),
        known => Ok((name.to_owned(), known.is_some())),
    }
}

/// The owner of a house that `kioku setup` opens: the user of the system, from `USER` or else `LOGNAME` (`USERNAME` on
/// Windows), as `env` reads them, in the form of a name of Kioku. Letters are lowercased, any other letter becomes `-`,
/// the name is cut at the longest a name can be and loses the `-` at both ends; `owner` when nothing is left or when it
/// would collide with `DEFAULT_AGENT`.
pub(crate) fn system_owner(env: &dyn Fn(&str) -> Option<String>) -> String {
    let vars: &[&str] = if cfg!(windows) {
        &["USERNAME"]
    } else {
        &["USER", "LOGNAME"]
    };
    let user = vars
        .iter()
        .filter_map(|name| env(name))
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    let name: String = user
        .chars()
        .map(|letter| match letter.to_ascii_lowercase() {
            kept @ ('a'..='z' | '0'..='9' | '_' | '-') => kept,
            _ => '-',
        })
        .take(names::NAME_MAX)
        .collect();
    let name = name.trim_matches('-');
    if name.is_empty() || name == DEFAULT_AGENT {
        "owner".to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::system_owner;

    /// The variable that holds the user of the system.
    const USER: &str = if cfg!(windows) { "USERNAME" } else { "USER" };

    /// The owner taken from an environment that holds only `vars`.
    fn owner_of(vars: &[(&str, &str)]) -> String {
        system_owner(&|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    // the user of the system becomes a name of Kioku: lowercase, other letters as '-', none at the ends, at most 64.
    #[test]
    fn the_owner_is_the_user_of_the_system_as_a_name() {
        assert_eq!(owner_of(&[(USER, "ana")]), "ana");
        assert_eq!(owner_of(&[(USER, "John Smith")]), "john-smith");
        assert_eq!(owner_of(&[(USER, "-Ana.")]), "ana");
        assert_eq!(owner_of(&[(USER, &"b".repeat(70))]), "b".repeat(64));
    }

    // with no letter that a name can keep, with no user, or when the name matches the default agent, the owner is `owner`.
    #[test]
    fn with_nothing_to_keep_the_owner_is_owner() {
        assert_eq!(owner_of(&[(USER, "\u{e9}.\u{e8}")]), "owner");
        assert_eq!(owner_of(&[(USER, "")]), "owner");
        assert_eq!(owner_of(&[]), "owner");
        assert_eq!(owner_of(&[(USER, "assistant")]), "owner");
    }

    // on Linux and macOS, LOGNAME says the user when USER is not there or is empty.
    #[cfg(not(windows))]
    #[test]
    fn logname_stands_in_for_user() {
        assert_eq!(owner_of(&[("LOGNAME", "bo")]), "bo");
        assert_eq!(owner_of(&[("USER", ""), ("LOGNAME", "bo")]), "bo");
        assert_eq!(owner_of(&[("USER", "ana"), ("LOGNAME", "bo")]), "ana");
    }
}
