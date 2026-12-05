//! `kioku admin install --yes`: writes the plan that `admin_install` made, as one run that is all or nothing. The order is
//! the one of the design: the refusals that need no write, the lock, the house, the copy and the write of each file, and the
//! manifest last. When anything fails after the first write, the files are put back and what the run made is taken away.

use crate::admin::say;
use crate::admin_install::{MCP_COMMAND, Planned};
use crate::failure::Failure;
use crate::install_check::folders;
use crate::install_file::{Judged, Target, Verdict, shown};
use crate::install_house::{House, Settled, settle};
use crate::install_journal::Journal;
use crate::install_manifest::{Facts, load, merged, path_in, write};
use crate::install_report::{Said, text};
use crate::install_rows::Row;
use crate::install_state::{State, folder_of};
use crate::install_write::{Written, file};
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What the plan gave to the run.
pub(crate) struct Ask<'a> {
    pub(crate) house: House,
    pub(crate) agent: &'a str,
    pub(crate) registered: bool,
    /// The path of the house and the path of the executable, as the lines of the settings write them.
    pub(crate) texts: (&'a str, &'a str),
    /// The home folder of the user.
    pub(crate) user: &'a Path,
    pub(crate) shown: (&'a [Planned], &'a [Row]),
    pub(crate) notes: Vec<String>,
}

/// A file that the plan says to make or to change, with the platform it belongs to.
type Item<'a> = (&'a str, &'a Target, &'a Judged);

/// What a run left.
#[derive(Default)]
struct Done {
    written: Vec<Written>,
    manifest: Option<PathBuf>,
}

/// The files of the plan that have something to write.
fn to_write(planned: &[Planned]) -> Vec<Item<'_>> {
    planned
        .iter()
        .flat_map(|platform| {
            platform
                .files
                .iter()
                .map(move |(target, judged)| (platform.name, target, judged))
        })
        .filter(|(_, _, judged)| matches!(judged.verdict, Verdict::Create | Verdict::Update))
        .collect()
}

/// The steps, in order. What was made goes in `journal` and what was done about the house in `settled`, so that a failure can
/// undo the first and say the second.
fn steps(
    (house, agent, registered): (House, &str, bool),
    (user, facts, planned): (&Path, &Facts<'_>, &[Planned]),
    (journal, settled): (&mut Journal, &mut Settled),
) -> Result<Done, Failure> {
    let todo = to_write(planned);
    let mut state = if todo.is_empty() {
        None
    } else {
        Some(State::take(user, journal)?)
    };
    let old = match &state {
        Some(held) => load(held.dir())?,
        None => None,
    };
    settle(house, (agent, registered), settled)?;
    let Some(held) = state.as_mut() else {
        return Ok(Done::default());
    };
    let mut written = Vec::new();
    for (platform, target, judged) in todo {
        written.push(file(platform, (target, judged), (held, journal))?);
    }
    let records: Vec<Value> = written.iter().map(|done| done.record.clone()).collect();
    let by_hand = MCP_COMMAND.trim_start_matches("command ");
    let commands: Vec<Value> = planned
        .iter()
        .filter(|platform| platform.command.is_some())
        .map(|_| json!({"command": by_hand, "status": "to run by hand"}))
        .collect();
    let manifest = merged(old.as_ref(), facts, (records, commands));
    let path = write(held.dir(), &manifest)?;
    Ok(Done {
        written,
        manifest: Some(path),
    })
}

/// What a run that stopped says besides its cause: whether the files are back, and what stays of the house.
struct Left<'a> {
    /// The run had written something.
    touched: bool,
    /// The files that could not be put back.
    stuck: Vec<PathBuf>,
    settled: &'a Settled,
    home: &'a str,
    agent: &'a str,
    user: &'a Path,
}

/// The refusal of a run that stopped, with the files that were put back and what stays.
fn explain(failure: Failure, left: &Left<'_>) -> Failure {
    let mut hints: Vec<String> = Vec::new();
    if !left.stuck.is_empty() {
        let list: Vec<String> = left.stuck.iter().map(|path| shown(path)).collect();
        hints.push(format!(
            "these files could not be put back, copy each one from the folder of the copies, {}: {}",
            shown(&folder_of(left.user).join("backups")),
            list.join(", ")
        ));
    } else if left.touched {
        hints.push("everything that this run wrote was put back".to_owned());
    }
    let (home, agent) = (left.home, left.agent);
    match (left.settled.opened, left.settled.added) {
        (true, true) => hints.push(format!(
            "this run opened the house in {home} and registered the agent {agent}, and they stay"
        )),
        (true, false) => hints.push(format!("this run opened the house in {home}, and it stays")),
        (false, true) => hints.push(format!(
            "this run registered the agent {agent} in the house in {home}, and it stays"
        )),
        (false, false) => {}
    }
    let message = hints.iter().fold(failure.message, |text, hint| {
        format!("{text}\nhint: {hint}")
    });
    Failure {
        message,
        code: failure.code,
        whole: failure.whole,
    }
}

/// Writes the plan.
///
/// # Errors
/// Returns the refusal of a check that needs no write, or the cause of the first step that failed, after everything that the
/// run made has been taken away.
pub(crate) fn install(ask: Ask<'_>, out: &mut dyn Write) -> Result<(), Failure> {
    let Ask {
        house,
        agent,
        registered,
        texts: (home, exe),
        user,
        shown: (planned, rows),
        notes,
    } = ask;
    let owner = match &house {
        House::Opens { owner, .. } => Some(owner.clone()),
        House::Exists { .. } => None,
    };
    let todo = to_write(planned);
    let mut places: Vec<PathBuf> = todo
        .iter()
        .map(|(_, target, _)| target.path.clone())
        .collect();
    if !todo.is_empty() {
        places.push(path_in(&folder_of(user)));
        folders(&places.iter().map(PathBuf::as_path).collect::<Vec<_>>())?;
        load(&folder_of(user))?;
    }
    let facts = Facts {
        house: home,
        executable: exe,
        agent,
        platforms: planned.iter().map(|platform| platform.name).collect(),
    };
    let (mut journal, mut settled) = (Journal::default(), Settled::default());
    let run = steps(
        (house, agent, registered),
        (user, &facts, planned),
        (&mut journal, &mut settled),
    );
    match run {
        Ok(done) => {
            let said = Said {
                agent,
                house: home,
                owner: owner.as_deref(),
                settled: &settled,
                notes,
                manifest: done.manifest.as_deref(),
            };
            say(out, &text(said, (planned, rows), &done.written))
        }
        Err(failure) => {
            let touched = journal.touched();
            let left = Left {
                touched,
                stuck: journal.undo(),
                settled: &settled,
                home,
                agent,
                user,
            };
            Err(explain(failure, &left))
        }
    }
}
