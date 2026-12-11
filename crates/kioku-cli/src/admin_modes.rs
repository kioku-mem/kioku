//! `kioku admin install --mode ...` over an install: the mode or an agent of the manifest is not the one that is asked for, so
//! the run is a sync with a new map of agents. The entries are written again in their place with the agent of their platform,
//! the agents that the house does not have are registered, and no memory, task or jot is touched. An agent that stops being
//! used stays registered, and a note says how many tasks it still holds.

use crate::admin_install::Request;
use crate::admin_sync::switch as sync;
use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_house::House;
use crate::install_modes::{Change, Wanted, find_agents};
use crate::uninstall_manifest::Loaded;

/// The notes about the agents of the manifest that the new map does not use any more and that hold tasks: the tasks stay with
/// them, and the owner hands them over.
fn holding(loaded: &Loaded, wanted: &Wanted, house: &House) -> Result<Vec<String>, Failure> {
    let House::Exists { store, .. } = house else {
        return Ok(Vec::new());
    };
    let kept = wanted.names();
    let mut notes: Vec<String> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for platform in loaded.platforms() {
        let Some(old) = loaded.agent_of(platform) else {
            continue;
        };
        if kept.contains(&old) || seen.contains(&old) {
            continue;
        }
        seen.push(old);
        let held = store.tasks_held(old)?;
        if held > 0 {
            let plural = if held == 1 { "" } else { "s" };
            notes.push(format!(
                "the agent {} keeps what it saved and still holds {held} task{plural}; `kioku edit <task> --for <agent>` hands one over",
                plain(old)
            ));
        }
    }
    Ok(notes)
}

/// Shows the change of mode and, with `--yes`, makes it.
///
/// # Errors
/// Returns a refusal when `--only` is given, when there is no house to register the agents in, when an agent cannot be used,
/// and for each check of a sync.
pub(crate) fn switch(
    request: &Request,
    (loaded, wanted): (&Loaded, Wanted),
    house: House,
    out: &mut dyn std::io::Write,
) -> Result<(), Failure> {
    if request.only.is_some() {
        return Err(Failure::refused(
            "a change of mode takes every platform that is installed, and --only leaves some out\nhint: run the command without --only",
        ));
    }
    if request.adopt {
        return Err(Failure::refused(
            "a change of mode does not adopt, and --adopt asks for it\nhint: run the command without --adopt, or run it without --mode to adopt",
        ));
    }
    if request.package.is_some() {
        return Err(Failure::refused(
            "a change of mode does not put a package, and --package asks for it\nhint: run the command without --package, or run it without --mode to put the package",
        ));
    }
    if !matches!(house, House::Exists { .. }) {
        return Err(Failure::refused(
            "there is no house to register the agents in, and a change of mode does not open one\nhint: run the command inside the house or with --home <folder of the house>",
        ));
    }
    let agents = find_agents(&wanted, &house)?;
    let change = Change {
        notes: holding(loaded, &wanted, &house)?,
        from: loaded.mode().to_owned(),
        agents,
        wanted,
    };
    sync(request.yes, (change, house), out)
}
