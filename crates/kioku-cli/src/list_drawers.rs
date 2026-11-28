//! The `kioku list --drawers` command.

use crate::failure::Failure;
use crate::notes::say;
use crate::session::{locate_home, required_agent};
use kioku_core::Store;
use kioku_core::render_drawers::drawers_report;
use std::io::Write;

/// Lists the drawers the caller sees, each with its alive work of the first level.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let store = Store::open(&home)?;
    say(out, &drawers_report(&store.list_drawers(&caller)?))
}
