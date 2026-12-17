//! Reading the command that lists tasks from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::{TaskCommand, task};
use kioku_core::{Looking, Only};

const STATES: [&str; 5] = ["open", "active", "parked", "closed", "ready"];

pub(crate) fn list(parsed: &Parsed) -> Result<Command, Failure> {
    if parsed.flag("areas") {
        return crate::task_area_args::list_areas(parsed);
    }
    parsed.allow(
        &[
            "open",
            "active",
            "parked",
            "closed",
            "ready",
            "by",
            "drawer",
            "all",
            "limit",
            "ideas",
            "today",
            "old-decision",
            "for-owner",
            "no-live-children",
            "stale-decision",
            "parents",
        ],
        "list",
    )?;
    let only = only(parsed)?;
    parsed.exactly::<0>("list")?;
    let states: Vec<&'static str> = STATES
        .into_iter()
        .filter(|state| parsed.flag(state))
        .collect();
    if states.len() > 1 {
        return Err(Failure::usage(
            "choose one of --open, --active, --parked, --closed and --ready, not several",
        ));
    }
    let ready = parsed.flag("ready");
    if ready && parsed.flag("by") {
        return Err(Failure::usage(
            "--ready lists what nobody holds, so it does not go with --by\nhint: use --ready alone, or --by with --active or --parked",
        ));
    }
    if ready && (parsed.flag("ideas") || parsed.flag("today")) {
        return Err(Failure::usage(
            "--ready lists the tasks of work that wait for nothing, so it does not go with --ideas or --today",
        ));
    }
    let looking = looking(parsed, !states.is_empty())?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to list one drawer or --all to list every drawer, not both",
        ));
    }
    Ok(task(TaskCommand::List {
        drawer,
        all,
        state: states.first().copied(),
        by: parsed.one("by")?,
        looking,
        limit: parsed.limit(kioku_core::DEFAULT_LIST_LIMIT)?,
        old_decision: parsed.flag("old-decision"),
        only,
        parents: parsed.flag("parents"),
    }))
}

/// The filter that goes alone, when one is asked for: it does not go with a state, a holder, ideas, today, the other
/// filters or the old decisions.
fn only(parsed: &Parsed) -> Result<Only, Failure> {
    let asked: Vec<Only> = [
        ("for-owner", Only::ForOwner),
        ("no-live-children", Only::NoLiveChildren),
        ("stale-decision", Only::StaleDecision),
    ]
    .into_iter()
    .filter(|(flag, _)| parsed.flag(flag))
    .map(|(_, only)| only)
    .collect();
    let others = [
        "open",
        "active",
        "parked",
        "closed",
        "ready",
        "by",
        "ideas",
        "today",
        "old-decision",
    ];
    if asked.len() > 1 || (!asked.is_empty() && others.iter().any(|flag| parsed.flag(flag))) {
        return Err(Failure::usage(
            "--for-owner, --no-live-children and --stale-decision each go alone, or with --drawer, --all and --limit: not with another filter, a state, --by, --ideas or --today",
        ));
    }
    Ok(asked.first().copied().unwrap_or(Only::Nothing))
}

/// What a list is of: the work, only the ideas, or what was touched today, which goes alone or with the place.
fn looking(parsed: &Parsed, has_state: bool) -> Result<Looking, Failure> {
    let (ideas, today) = (parsed.flag("ideas"), parsed.flag("today"));
    if today && (ideas || has_state || parsed.flag("by")) {
        return Err(Failure::usage(
            "--today goes alone, or with --drawer, --all and --limit: it does not go with --open, --active, --parked, --closed, --by or --ideas",
        ));
    }
    Ok(match (ideas, today) {
        (true, _) => Looking::Ideas,
        (_, true) => Looking::Today,
        _ => Looking::Work,
    })
}

/// Reads `kioku list --drawers`, which goes alone.
pub(crate) fn drawers(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.exactly::<0>("list")?;
    if parsed.options.len() > 1 {
        return Err(Failure::usage(
            "--drawers lists every drawer with its work and goes alone: leave out the other options",
        ));
    }
    Ok(Command::ListDrawers)
}
