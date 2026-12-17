//! `kioku admin uninstall`: takes away what `kioku admin install` put in the settings of the tools, and only that. Without
//! `--yes` it shows what it would do and writes nothing. It reads the manifest of the installer and never opens the house, so
//! it works when the house is gone; the memory, the agents and the copies of the files are not touched.

use crate::admin::say;
use crate::admin_detect::{check_caller, platforms};
use crate::admin_hookup::unknown_platform;
use crate::failure::Failure;
use crate::install_check::{folders, who_runs};
use crate::install_manifest::path_in;
use crate::install_state::folder_of;
use crate::uninstall_manifest::open;
use crate::uninstall_named::plans_of;
use crate::uninstall_plan::would_go;
use crate::uninstall_report::{BY_HAND, Lines, text};
use crate::uninstall_yes::{NOTHING, run as write};
use std::path::{Path, PathBuf};

/// What the owner asked for.
#[derive(Debug, Eq, PartialEq)]
pub struct Request {
    /// The platforms to limit the run to, with commas between them.
    pub only: Option<String>,
    /// `--yes`: write what the preview shows, instead of only showing it.
    pub yes: bool,
}

/// The platforms that `--only` names, each one a platform that the installer knows.
pub(crate) fn named(only: Option<&str>) -> Result<Vec<String>, Failure> {
    let words: Vec<&str> = only.map_or_else(Vec::new, |text| text.split(',').collect());
    for word in &words {
        if !platforms().iter().any(|platform| platform.name == *word) {
            return Err(unknown_platform(word));
        }
    }
    Ok(words.into_iter().map(str::to_owned).collect())
}

/// Shows what an uninstall would do and, with `--yes`, does it.
///
/// # Errors
/// Returns a refusal for each check of the order of work that fails, and for a manifest or a file that stops the run.
pub(crate) fn run(request: &Request, out: &mut dyn std::io::Write) -> Result<(), Failure> {
    check_caller()?;
    if request.yes {
        who_runs()?;
    }
    let only = named(request.only.as_deref())?;
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute());
    let Some(user) = home else {
        return Err(Failure::refused(
            "HOME is not set to an absolute path, so the settings of the tools cannot be found",
        ));
    };
    let dir = folder_of(&user);
    let Some(loaded) = open(&dir)? else {
        return say(out, NOTHING);
    };
    let chosen = loaded.chosen(&only);
    if chosen.is_empty() {
        return say(out, NOTHING);
    }
    if request.yes {
        let manifest = path_in(&dir);
        let mut places: Vec<&Path> = chosen.iter().map(|record| record.path.as_path()).collect();
        places.push(&manifest);
        folders(&places)?;
        return write(&user, &only, out);
    }
    let plans = plans_of(&loaded, &chosen)?;
    let gone = would_go(&plans);
    let manifest = path_in(&dir);
    let lines = Lines {
        manifest: &manifest,
        plans: &plans,
        folders: &gone,
        command: match loaded.server_in(&only) {
            Some(_) => Some("would run".to_owned()),
            None => loaded.shows_command(&only).then(|| BY_HAND.to_owned()),
        },
        copies: None,
        house: &loaded.house,
        state: &dir,
        put: &loaded.put(),
    };
    say(out, &text(&lines))
}
