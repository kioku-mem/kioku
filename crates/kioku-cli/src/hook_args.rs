//! Reading `kioku hook <platform> <event>`: two words and no option.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;

/// Reads the command line of `kioku hook`.
///
/// # Errors
/// Returns a usage failure when a word is missing or left over, or an option is given.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "hook")?;
    let [platform, event] = parsed.exactly(2, "hook <platform> <event>")? else {
        return Err(Failure::usage("usage: kioku hook <platform> <event>"));
    };
    Ok(Command::Hook {
        platform: platform.clone(),
        event: event.clone(),
    })
}
