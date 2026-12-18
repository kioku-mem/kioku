//! `kioku admin install --yes`: writes the plan that `admin_install` made, as one run that is all or nothing. The order is
//! the one of the design: the refusals that need no write, the lock, the house, the copy and the write of each file, and the
//! manifest last. When anything fails after the first write, the files are put back and what the run made is taken away.

use crate::admin::say;
use crate::admin_install::Planned;
use crate::failure::Failure;
use crate::install_check::folders;
use crate::install_file::{Judged, Target, Verdict, shown};
use crate::install_house::{House, Settled, settle};
use crate::install_journal::Journal;
use crate::install_manifest::{Facts, load, merged, path_in, write};
use crate::install_modes::Wanted;
use crate::install_report::{Said, text};
use crate::install_rows::Row;
use crate::install_server::{Ran, Server, add, record, undo_add};
use crate::install_state::{State, folder_of};
use crate::install_write::{Cause, Written, file};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What the plan gave to the run.
pub(crate) struct Ask<'a> {
    pub(crate) house: House,
    /// The mode of the run and the agent of each platform.
    pub(crate) wanted: &'a Wanted,
    /// The agents of the run, each with whether the house has it.
    pub(crate) agents: &'a [(String, bool)],
    /// The path of the house and the path of the executable, as the lines of the settings write them.
    pub(crate) texts: (&'a str, &'a str),
    /// The home folder of the user.
    pub(crate) user: &'a Path,
    pub(crate) shown: (&'a [Planned], &'a [Row]),
    pub(crate) notes: Vec<String>,
    /// What the manifest says of the package of the run, when it has one.
    pub(crate) package: Option<Value>,
    /// The names of the requirements of the package that the run put.
    pub(crate) put: Vec<String>,
    /// The ids of the questions of the package that the run was given an answer to, when it has a package.
    pub(crate) answered: Option<Vec<String>>,
}

/// A file that the plan says to make or to change, with the platform it belongs to.
type Item<'a> = (&'a str, &'a Target, &'a Judged);

/// What a run left.
#[derive(Default)]
struct Done {
    written: Vec<Written>,
    /// What the run did when it had Claude Code add the server.
    ran: Option<Ran>,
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

/// The steps, in order. What was made goes in `journal`, what was done about the house in `settled` and the platform whose
/// write stopped the run in `at`, so that a failure can undo the first and say the others.
fn steps(
    (house, agents): (House, &[(String, bool)]),
    (user, facts, planned): (&Path, &Facts<'_>, &[Planned]),
    (journal, settled, at): (&mut Journal, &mut Settled, &mut Option<(String, Cause)>),
) -> Result<Done, Failure> {
    let todo = to_write(planned);
    let adds: Vec<(&str, &Server)> = (planned.iter())
        .filter_map(|platform| {
            platform
                .command
                .as_ref()
                .map(|server| (platform.name, server))
        })
        .filter(|(_, server)| !server.added)
        .collect();
    let mut state = if todo.is_empty() && adds.is_empty() && facts.put.is_empty() {
        None
    } else {
        Some(State::take(user, journal)?)
    };
    let old = match &state {
        Some(held) => load(held.dir())?,
        None => None,
    };
    settle(house, agents, settled)?;
    let Some(held) = state.as_mut() else {
        return Ok(Done::default());
    };
    let mut written = Vec::new();
    for (platform, target, judged) in todo {
        let one = file(platform, (target, judged), (held, journal)).map_err(|halt| {
            *at = Some((platform.to_owned(), halt.cause));
            halt.failure
        })?;
        written.push(one);
    }
    let records: Vec<Value> = written.iter().map(|done| done.record.clone()).collect();
    let (mut commands, mut ran, mut put_server) = (Vec::new(), None, None);
    for (platform, server) in adds {
        let Some(program) = &server.program else {
            continue;
        };
        let config = server.config.as_deref();
        let copy =
            add(&server.value, (program, config), user, (held, journal)).inspect_err(|_| {
                *at = Some((platform.to_owned(), Cause::Other));
            })?;
        ran = Some(Ran { copy });
        put_server = Some((program.as_path(), config));
        commands.push(record(&server.value, program, config));
    }
    let manifest = merged(old.as_ref(), facts, (records, commands));
    let path = write(held.dir(), &manifest).map_err(|mut failure| {
        if let Some(added) = put_server {
            undo_add(added, user, (&mut failure, journal));
        }
        failure
    })?;
    Ok(Done {
        written,
        ran,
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
    user: &'a Path,
}

/// The agents that a run registered, as a phrase: `the agent x` or `the agents x, y`.
fn registered(names: &[String]) -> String {
    let plural = if names.len() == 1 { "" } else { "s" };
    format!("the agent{plural} {}", names.join(", "))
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
    let home = left.home;
    let added = &left.settled.added;
    match (left.settled.opened, added.is_empty()) {
        (true, false) => hints.push(format!(
            "this run opened the house in {home} and registered {}, and they stay",
            registered(added)
        )),
        (true, true) => hints.push(format!("this run opened the house in {home}, and it stays")),
        (false, false) => hints.push(format!(
            "this run registered {} in the house in {home}, and it stays",
            registered(added)
        )),
        (false, true) => {}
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

/// A run that stopped: the refusal of `admin install`, with its paths, and what a text in plain words says of it.
pub(crate) struct Stopped {
    pub(crate) failure: Failure,
    /// The platform whose write stopped the run, and why; none when the run stopped anywhere else.
    pub(crate) at: Option<(String, Cause)>,
    /// The run had written something.
    pub(crate) touched: bool,
    /// The files that could not be put back.
    pub(crate) stuck: Vec<PathBuf>,
}

impl From<Failure> for Stopped {
    fn from(failure: Failure) -> Self {
        Self {
            failure,
            at: None,
            touched: false,
            stuck: Vec::new(),
        }
    }
}

/// Writes the plan.
///
/// # Errors
/// Returns the refusal of a check that needs no write, or the cause of the first step that failed, after everything that the
/// run made has been taken away.
pub(crate) fn install(ask: Ask<'_>, out: &mut dyn Write) -> Result<(), Failure> {
    write_plan(ask, out).map_err(|stopped| stopped.failure)
}

/// Writes the plan, and says where and why a run stopped.
///
/// # Errors
/// Returns the run that stopped: before any write, or after everything that it made has been taken away.
pub(crate) fn write_plan(ask: Ask<'_>, out: &mut dyn Write) -> Result<(), Stopped> {
    let Ask {
        house,
        wanted,
        agents,
        texts: (home, exe),
        user,
        shown: (planned, rows),
        notes,
        package,
        put,
        answered,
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
        mode: wanted.mode.as_str(),
        agents: wanted.pairs(),
        package,
        put,
        answered,
    };
    let (mut journal, mut settled, mut at) = (Journal::default(), Settled::default(), None);
    let run = steps(
        (house, agents),
        (user, &facts, planned),
        (&mut journal, &mut settled, &mut at),
    );
    match run {
        Ok(done) => {
            let said = Said {
                wanted,
                house: home,
                owner: owner.as_deref(),
                settled: &settled,
                notes,
                ran: done.ran.as_ref(),
                manifest: done.manifest.as_deref(),
            };
            Ok(say(out, &text(said, (planned, rows), &done.written))?)
        }
        Err(failure) => {
            let touched = journal.touched();
            let left = Left {
                touched,
                stuck: journal.undo(),
                settled: &settled,
                home,
                user,
            };
            Err(Stopped {
                failure: explain(failure, &left),
                at,
                touched,
                stuck: left.stuck,
            })
        }
    }
}
