//! `kioku admin sync`: brings up to date what `kioku admin install` wrote, when the program or the house is not where the
//! settings say it is. It reads the manifest of the installer and rewrites, in place, the entries that it wrote and that are
//! still as it wrote them; it leaves the ones that the user edited, writes again the ones that are missing and adds nothing
//! that was not installed. Without `--yes` it shows what it would do and writes nothing. It does not open the house.
//! `kioku admin install --mode` over an install is the same run with another agent for some platforms (`admin_modes`).

use crate::admin::say;
use crate::admin_detect::{Surroundings, check_caller, status_of};
use crate::admin_uninstall::named;
use crate::failure::Failure;
use crate::hookup_trust::{check_trusted, mcp_beside, path_text, running_executable};
use crate::install_agents::platforms;
use crate::install_check::{folders, who_runs};
use crate::install_house::House;
use crate::install_manifest::{Facts, path_in};
use crate::install_modes::Change;
use crate::install_state::folder_of;
use crate::session::locate_home;
use crate::sync_plan::{Program, make};
use crate::sync_report::{Lines, text};
use crate::sync_yes::{Ask, Synced, run as write};
use crate::uninstall_manifest::{Loaded, Record, open};
use crate::uninstall_yes::left_failure;
use std::path::{Path, PathBuf};

/// What the owner asked for.
#[derive(Debug, Eq, PartialEq)]
pub struct Request {
    /// The platforms to limit the run to, with commas between them.
    pub only: Option<String>,
    /// `--yes`: write what the preview shows, instead of only showing it.
    pub yes: bool,
}

/// The platforms of some records, each once.
fn names_of<'a>(records: impl Iterator<Item = &'a Record>) -> Vec<&'a str> {
    let mut names: Vec<&str> = Vec::new();
    for record in records {
        if !names.contains(&record.platform.as_str()) {
            names.push(&record.platform);
        }
    }
    names
}

/// The files of the manifest that the run takes: the ones of the platforms that `only` names, or all of them. A run that
/// leaves a platform out cannot change the program or the house, because the manifest has one of each.
fn chosen<'a>(
    loaded: &'a Loaded,
    only: &[String],
    (exe, home): (&str, &str),
) -> Result<Vec<&'a Record>, Failure> {
    let chosen = loaded.chosen(only);
    if chosen.is_empty() {
        let named = only.join(",");
        return Err(Failure::refused(format!(
            "{named} is not installed, so there is nothing to bring up to date\nhint: run `kioku admin install --only {named}`"
        )));
    }
    let part = names_of(chosen.iter().copied()).len() < names_of(loaded.records.iter()).len();
    if part && (exe != loaded.executable || home != loaded.house) {
        return Err(Failure::refused(
            "the program or the house is not the one that the manifest says, and --only leaves a platform out\nhint: run the command without --only, so that every platform points at the same program",
        ));
    }
    Ok(chosen)
}

/// The notes for the platforms of the machine that the run asks about, that are found and that the manifest does not have.
fn not_installed(loaded: &Loaded, only: &[String], around: &Surroundings) -> Vec<String> {
    let mut notes = Vec::new();
    for platform in platforms()
        .iter()
        .filter(|platform| platform.form.is_some())
    {
        let asked = only.is_empty() || only.iter().any(|name| name == platform.name);
        let there = loaded
            .records
            .iter()
            .any(|record| record.platform == platform.name);
        if asked && !there && status_of(platform, around).found() {
            notes.push(format!(
                "{0} found, not installed; run kioku admin install --only {0}",
                platform.name
            ));
        }
    }
    notes
}

/// Shows what a sync would do and, with `--yes`, does it.
///
/// # Errors
/// Returns a refusal for each check that fails, and for a manifest or a file that stops the run.
pub(crate) fn run(request: &Request, out: &mut dyn std::io::Write) -> Result<(), Failure> {
    check_caller()?;
    sync(request, (None, None), false, out).and_then(edited)
}

/// A run that left entries because the user edited them ends with a refusal that counts them, after it wrote the rest.
fn edited(synced: Synced) -> Result<(), Failure> {
    match synced.left {
        0 => Ok(()),
        left => Err(left_failure(left)),
    }
}

/// `kioku admin sync --yes` for every platform of the manifest, in the house `house`, for `kioku setup`, which says what
/// came of it in its own words.
///
/// # Errors
/// Returns a refusal for each check of a sync that fails.
pub(crate) fn follow(house: &Path, out: &mut dyn std::io::Write) -> Result<Synced, Failure> {
    let request = Request {
        only: None,
        yes: true,
    };
    sync(&request, (None, Some(house)), true, out)
}

/// Shows a change of mode and, with `--yes`, makes it: a sync that writes the agent of `change` in each platform, in the house
/// that the owner of the run gave.
///
/// # Errors
/// Returns a refusal for each check of a sync that fails.
pub(crate) fn switch(
    yes: bool,
    changing: (Change, House),
    out: &mut dyn std::io::Write,
) -> Result<(), Failure> {
    let request = Request { only: None, yes };
    sync(&request, (Some(changing), None), false, out).and_then(edited)
}

fn no_home() -> Failure {
    let var = kioku_core::platform::USER_HOME_VAR;
    Failure::refused(format!(
        "{var} is not set to an absolute path, so the settings of the tools cannot be found"
    ))
}

/// The run, for a change of mode when `changing` has one, and for the house `given` when the caller knows it.
fn sync(
    request: &Request,
    (changing, given): (Option<(Change, House)>, Option<&Path>),
    skip_broken: bool,
    out: &mut dyn std::io::Write,
) -> Result<Synced, Failure> {
    if request.yes {
        who_runs()?;
    }
    let only = named(request.only.as_deref())?;
    let around = Surroundings::read()?;
    let user = around.home.clone().ok_or_else(no_home)?;
    let dir = folder_of(&user);
    let Some(loaded) = open(&dir)? else {
        return Err(Failure::refused(
            "nothing is installed, so there is nothing to bring up to date\nhint: run `kioku admin install` first",
        ));
    };
    let exe = running_executable()?;
    let mcp = mcp_beside(&exe)?;
    check_trusted(&exe, mcp.as_deref())?;
    let exe_text = path_text("the executable path", &exe)?;
    let mcp_text = mcp
        .as_deref()
        .map(|path| path_text("the kioku-mcp path", path))
        .transpose()?;
    let (change, house) = match changing {
        Some((change, house)) => (Some(change), Some(house)),
        None => (None, None),
    };
    let place = match (&house, given) {
        (Some(house), _) => house.path().to_path_buf(),
        (None, Some(given)) => given.to_path_buf(),
        (None, None) => locate_home().unwrap_or_else(|_| PathBuf::from(&loaded.house)),
    };
    let home = path_text("the house path", &place)?;
    let taken = chosen(&loaded, &only, (&exe_text, &home))?;
    let wanted = change.as_ref().map(|change| &change.wanted);
    let program = Program {
        exe: &exe_text,
        mcp: mcp_text.as_deref(),
        home: &home,
        user: &user,
        wanted,
    };
    let mut plan = make(&loaded, &taken, &program, skip_broken)?;
    if let Some(change) = &change {
        plan.notes.extend(change.notes.iter().cloned());
    }
    plan.notes.extend(not_installed(&loaded, &only, &around));
    let manifest = path_in(&dir);
    if !request.yes {
        let lines = Lines {
            manifest: &manifest,
            plan: &plan,
            written: None,
            change: change.as_ref(),
            added: &[],
            copy: None,
        };
        return say(out, &text(&lines)).map(|()| Synced::default());
    }
    let mut places: Vec<&Path> = plan
        .items
        .iter()
        .filter(|item| item.edit.bytes.is_some())
        .map(|item| item.record.path.as_path())
        .collect();
    if !places.is_empty() || (plan.server.is_some() && loaded.server.is_some()) {
        places.push(&manifest);
        folders(&places)?;
    }
    // An entry that the user edited still starts the old program, and `uninstall` and the next `sync` tell it from one that the
    // user took out by that program, so the manifest keeps it until nothing is left.
    let stays = plan.skipped || plan.items.iter().any(|item| !item.edit.left.is_empty());
    let agents = names_of(taken.iter().copied())
        .into_iter()
        .filter_map(|platform| {
            let agent = wanted
                .and_then(|wanted| wanted.of(platform))
                .or_else(|| loaded.agent_of(platform))?;
            Some((platform, agent))
        })
        .collect();
    let facts = Facts {
        house: if stays { &loaded.house } else { &home },
        executable: if stays { &loaded.executable } else { &exe_text },
        mode: wanted.map_or_else(|| loaded.mode(), |wanted| wanted.mode.as_str()),
        agents,
        package: None,
        put: Vec::new(),
        answered: None,
    };
    write(
        &Ask {
            user: &user,
            facts,
            plan: &plan,
            change: change.as_ref(),
            added: loaded.server.as_ref(),
        },
        house,
        out,
    )
}
