//! The `kioku review` command: what does not fit in the memory of a drawer, read and never written.

use crate::args::Command;
use crate::duplicates::scope;
use crate::failure::Failure;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render::review_report;
use kioku_core::{DEFAULT_LOOK_LIMIT, Store};
use std::io::Write;

/// Reads `kioku review` and its options.
///
/// # Errors
/// Returns a usage failure when the command line is not understood.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "all", "limit"], "review")?;
    parsed.exactly::<0>("review")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to look at one drawer or --all to look at every drawer, not both",
        ));
    }
    Ok(Command::Review {
        drawer,
        all,
        limit: parsed.limit(DEFAULT_LOOK_LIMIT)?,
    })
}

/// Reviews a drawer and says what does not fit.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    drawer: Option<&str>,
    all: bool,
    limit: usize,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let cwd = current_dir()?;
    let mut store = Store::open(&home)?;
    let folder = store.site(&cwd)?;
    let place = scope(drawer, all, folder.as_deref());
    let found = store.review(&caller, place)?;
    say(out, &review_report(place, &found, limit))
}
