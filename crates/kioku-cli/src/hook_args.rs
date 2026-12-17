//! Reading `kioku hook <platform> <event> [--agent <name>] [--home <folder>]`: two words, and who calls and where the
//! house is when the setting says them on the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::session::Given;

/// Reads the command line of `kioku hook`.
///
/// # Errors
/// Returns a usage failure when a word is missing or left over, an option is not one of the two, or one is empty.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["agent", "home"], "hook")?;
    let [platform, event] = parsed.exactly::<2>("hook")?;
    Ok(Command::Hook {
        platform: platform.clone(),
        event: event.clone(),
        given: Given {
            agent: not_empty(parsed, "agent", "the agent that calls")?,
            home: not_empty(parsed, "home", "the folder of the house")?,
        },
    })
}

fn not_empty(parsed: &Parsed, name: &str, what: &str) -> Result<Option<String>, Failure> {
    match parsed.one(name)? {
        Some(value) if value.is_empty() => Err(Failure::usage(format!(
            "the option --{name} is empty; it names {what}"
        ))),
        value => Ok(value),
    }
}
