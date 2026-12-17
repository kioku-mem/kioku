//! The ways of `kioku setup`: put Kioku in the tools, say what it put, or take it out. Each way is one option with no value.

use crate::admin::say;
use crate::failure::Failure;
use crate::hookup_trust::{mcp_beside, path_text, running_executable};
use crate::parsed::Parsed;
use crate::setup_ready::no_server;
use crate::setup_report::other;
use std::io::Write;

/// What the person asked of `kioku setup`.
#[derive(Debug, Eq, PartialEq)]
pub enum Way {
    /// Put Kioku in every tool that is found.
    Put,
    /// `--list`: say where the memory is and each setting that changed, or would change.
    List,
    /// `--undo`: take Kioku out of every tool.
    Undo,
    /// `--other`: show the lines that connect a tool that Kioku does not know.
    Other,
}

/// The options of `kioku setup`, each one a way of it.
pub(crate) const WAYS: [&str; 3] = ["list", "undo", "other"];

/// Whether `--<name>` is an option of `kioku setup`, given the words so far: it takes no value there, while `--undo` of
/// `admin relocate` takes one.
pub(crate) fn is_way(name: &str, words: &[String]) -> bool {
    words.first().is_some_and(|word| word == "setup") && WAYS.contains(&name)
}

/// The way that the command line asks for: none, or one of the options.
///
/// # Errors
/// Returns the usage of `setup` for a word after it or for two ways at once.
pub(crate) fn parse(parsed: &Parsed) -> Result<crate::command::Command, Failure> {
    parsed.allow(&WAYS, "setup")?;
    parsed.exactly::<0>("setup")?;
    let asked: Vec<&str> = WAYS.into_iter().filter(|name| parsed.flag(name)).collect();
    let way = match asked.as_slice() {
        [] => Way::Put,
        ["list"] => Way::List,
        ["undo"] => Way::Undo,
        ["other"] => Way::Other,
        _ => return Err(Failure::usage(crate::help::usage("setup"))),
    };
    Ok(crate::command::Command::Setup(way))
}

/// Runs the way that was asked for.
///
/// # Errors
/// Returns the refusal or the failure of that way.
pub(crate) fn run(way: &Way, out: &mut dyn Write) -> Result<(), Failure> {
    match way {
        Way::Put => crate::setup::run(out),
        Way::List => crate::setup_list::run(out),
        Way::Undo => crate::setup_undo::run(out),
        Way::Other => {
            let mcp = mcp_beside(&running_executable()?)?.ok_or_else(no_server)?;
            say(out, &other(&path_text("the kioku-mcp path", &mcp)?))
        }
    }
}
