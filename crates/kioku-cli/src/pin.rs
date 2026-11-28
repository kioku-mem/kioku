//! The `kioku pin` command.

use crate::failure::Failure;
use crate::notes::say;
use crate::session::{locate_home, required_agent};
use kioku_core::Store;
use kioku_core::render::pinned_line;
use std::io::Write;

/// Pins a memory to its paper and says where it lives.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(number: i64, paper: &str, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let mut store = Store::open(&home)?;
    let pinned = store.pin_memory(&caller, number, paper)?;
    say(out, &format!("{}\n", pinned_line(&pinned)))
}
