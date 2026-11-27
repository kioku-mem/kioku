//! What the command knows from its surroundings: the house, who calls and where.

use crate::failure::Failure;
use kioku_core::{Store, home};
use std::ffi::OsString;
use std::path::PathBuf;

/// The environment variable that names the house.
pub const HOME_VAR: &str = "KIOKU_HOME";
/// The environment variable that says who calls.
pub const AGENT_VAR: &str = "KIOKU_AGENT";

/// The caller as the launcher declared it.
///
/// # Errors
/// Returns a usage failure when the variable is empty or is not UTF-8.
pub fn declared_agent() -> Result<Option<String>, Failure> {
    match std::env::var_os(AGENT_VAR) {
        None => Ok(None),
        Some(value) => agent_from(value).map(Some),
    }
}

fn agent_from(value: OsString) -> Result<String, Failure> {
    let text = value
        .into_string()
        .map_err(|_| Failure::usage(format!("{AGENT_VAR} is not valid UTF-8")))?;
    if text.is_empty() {
        return Err(Failure::usage(format!(
            "{AGENT_VAR} is empty; the launcher must say who is calling"
        )));
    }
    Ok(text)
}

/// The caller, required.
///
/// # Errors
/// Returns a usage failure that names `KIOKU_AGENT` when the variable is not set.
pub fn required_agent() -> Result<String, Failure> {
    declared_agent()?.ok_or_else(|| {
        Failure::usage(format!(
            "{AGENT_VAR} is not set; the launcher must say who is calling"
        ))
    })
}

/// The folder the command runs in.
///
/// # Errors
/// Returns a failure when the folder cannot be read.
pub fn current_dir() -> Result<PathBuf, Failure> {
    std::env::current_dir()
        .map_err(|error| Failure::no_home(format!("cannot read the current folder: {error}")))
}

/// The house, from `KIOKU_HOME` or from the folders above the current one.
///
/// # Errors
/// Returns a failure that names `KIOKU_HOME` when there is no house.
pub fn locate_home() -> Result<PathBuf, Failure> {
    let cwd = current_dir()?;
    let var = std::env::var_os(HOME_VAR);
    Ok(home::locate(var.as_deref(), &cwd)?)
}

/// Opens the database of the house.
///
/// # Errors
/// Returns a failure when there is no house or its database cannot be used.
pub fn open_store() -> Result<(PathBuf, Store), Failure> {
    let home = locate_home()?;
    let store = Store::open(&home)?;
    Ok((home, store))
}
