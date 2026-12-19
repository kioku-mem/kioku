//! What a run of `kioku setup` and the plan of `kioku setup --list` start from: the house in the home folder of the user, the
//! tools that are found, and the plan of each one, made as `kioku admin install` makes it.

use crate::admin_detect::{Status, Surroundings, status_of};
use crate::admin_hookup::{Setup, written_home};
use crate::admin_install::{Planned, folders_of, plan};
use crate::failure::Failure;
use crate::hookup_opencode::{OpenCodeLine, probe_version};
use crate::hookup_trust::{check_trusted, mcp_beside, path_text, running_executable};
use crate::install_agents::{hookup_of, platforms};
use crate::install_check::who_runs;
use crate::install_fill::owner_of;
use crate::install_house::{DEFAULT_AGENT, House, existing, has_house, system_owner};
use crate::install_requires_run::Marks;
use crate::install_rows::Row;
use crate::install_state::folder_of;
use crate::session::{HOME_VAR, current_dir};
use crate::setup::on_its_own;
use crate::uninstall_manifest::{Loaded, open};
use std::path::{Path, PathBuf};

/// What the computer has: the house, the manifest of the earlier runs, the tools that are found and the programs.
pub(crate) struct Ready {
    pub(crate) around: Surroundings,
    /// The home folder of the user, as the system names it.
    pub(crate) user: PathBuf,
    pub(crate) house: House,
    /// The folder of the house: the home folder of the user, with its links followed.
    pub(crate) home: PathBuf,
    pub(crate) before: Option<Loaded>,
    /// The tools that are found.
    pub(crate) rows: Vec<Row>,
    pub(crate) exe: PathBuf,
    /// The server, when it is next to the program.
    pub(crate) mcp: Option<PathBuf>,
}

/// The plan of every tool that is found, with the paths as the settings write them.
pub(crate) struct Plans {
    pub(crate) planned: Vec<Planned>,
    pub(crate) home: String,
    pub(crate) exe: String,
}

/// The refusal when the server is not next to the program.
pub(crate) fn no_server() -> Failure {
    Failure::refused(
        "kioku-mcp is not next to kioku, so the tools would have no way to reach the memory\nhint: install Kioku again with its install line, which puts the two programs together",
    )
}

fn no_home() -> Failure {
    Failure::refused(format!(
        "{} is not set to the home folder of the user, so Kioku cannot find where the memory goes",
        kioku_core::platform::USER_HOME_VAR
    ))
}

/// The house of `setup`: the one in the home folder of the user, there or to be opened with the user of the system as its
/// owner. A house that `KIOKU_HOME` or a folder above the command names elsewhere is left to `kioku admin install`, so that
/// `setup` never writes the path of another house in a setting.
fn house_of(user: &Path, caller: Option<&str>) -> Result<House, Failure> {
    let home = std::fs::canonicalize(user).map_err(|_| no_home())?;
    let var = std::env::var_os(HOME_VAR);
    let near = kioku_core::home::locate_near(var.as_deref(), &current_dir()?)?;
    // The folder found is compared resolved, as the home folder is: on Windows the resolved path of a folder is not written
    // as the path that named it.
    if near.is_some_and(|found| !std::fs::canonicalize(&found).is_ok_and(|real| real == home)) {
        return Err(Failure::refused(
            "kioku setup keeps the memory in your home folder, and from here Kioku finds another house\nhint: that house is set up with kioku admin install",
        ));
    }
    if has_house(&home) {
        return existing(home, None, caller);
    }
    let owner = system_owner(&|name| std::env::var(name).ok());
    if caller.is_some_and(|name| name != owner) {
        return Err(kioku_core::Error::NotOwner.into());
    }
    Ok(House::Opens { home, owner })
}

/// The tools of the table that are on the computer.
fn found(around: &Surroundings) -> Vec<Row> {
    platforms()
        .iter()
        .filter(|platform| platform.form.is_some())
        .map(|platform| Row {
            name: platform.name,
            chosen: true,
            status: status_of(platform, around),
        })
        .filter(|row| row.status.found())
        .collect()
}

/// Reads what the computer has, writing nothing. `caller` is the agent that runs the command, when one says so.
///
/// # Errors
/// Returns a refusal when the home folder is not known, when the house of the folder is another one, or when an agent runs it
/// where it is not the owner.
pub(crate) fn ready(caller: Option<&str>) -> Result<Ready, Failure> {
    let around = Surroundings::read()?;
    let user = around.home.clone().ok_or_else(no_home)?;
    who_runs()?;
    let house = house_of(&user, caller)?;
    let exe = running_executable()?;
    Ok(Ready {
        home: house.path().to_path_buf(),
        before: open(&folder_of(&user))?,
        rows: found(&around),
        mcp: mcp_beside(&exe)?,
        around,
        user,
        house,
        exe,
    })
}

/// Makes the plan of every tool that is found, writing nothing.
///
/// # Errors
/// Returns a refusal when the server is not next to the program, when a path cannot be written in a setting, or when the plan
/// of a tool cannot be made.
pub(crate) fn plans(ready: &Ready) -> Result<Plans, Failure> {
    let mcp = ready.mcp.as_ref().ok_or_else(no_server)?;
    check_trusted(&ready.exe, Some(mcp))?;
    let exe = path_text("the executable path", &ready.exe)?;
    let mcp_text = path_text("the kioku-mcp path", mcp)?;
    let home = path_text("the house path", &ready.home)?;
    let folders = folders_of(None, &ready.around, &ready.user);
    let (user_text, owner) = (ready.user.display().to_string(), owner_of(&ready.house)?);
    let marks = Marks {
        house: &home,
        user: &user_text,
        owner: &owner,
        folders: &folders,
    };
    let mut planned = Vec::new();
    for row in &ready.rows {
        let opencode = match &row.status {
            Status::Found { program, .. } if row.name == "opencode" => probe_version(program),
            _ => OpenCodeLine::V2,
        };
        let hooks = on_its_own(row.name, std::env::consts::OS)
            && (row.name != "opencode" || opencode.supports_plugin());
        let setup = Setup {
            agent: DEFAULT_AGENT,
            home: written_home(&home, Some(&ready.user)),
            exe: &exe,
            mcp: Some(&mcp_text),
            hooks,
            opencode,
        };
        let hookup = hookup_of(row.name, &setup)?;
        let around = (false, ready.before.as_ref(), None);
        planned.push(plan(row, (&hookup, &setup, &marks), around)?);
    }
    Ok(Plans { planned, home, exe })
}
