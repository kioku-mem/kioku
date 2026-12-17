//! The `kioku idle` command: the live tasks that stopped moving.

use crate::args::Command;
use crate::failure::Failure;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::idle::{DEFAULT_DAYS, DEFAULT_LIMIT, MAX_DAYS};
use kioku_core::render::{escape_line, idle_report};
use kioku_core::search::Scope;
use kioku_core::{IdleTasks, Store};
use std::io::Write;

fn days(parsed: &Parsed) -> Result<i64, Failure> {
    match parsed.one("days")? {
        None => Ok(DEFAULT_DAYS),
        Some(text) => text
            .parse::<i64>()
            .ok()
            .filter(|n| (1..=MAX_DAYS).contains(n))
            .ok_or_else(|| {
                Failure::usage(format!(
                    "--days must be a whole number from 1 to {MAX_DAYS} (got '{}')",
                    escape_line(&text)
                ))
            }),
    }
}

/// Reads `kioku idle` and its options.
///
/// # Errors
/// Returns a usage failure when the command line is not understood.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["days", "no-mark", "drawer", "all", "limit"], "idle")?;
    parsed.exactly::<0>("idle")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to look at one drawer or --all to look at every drawer, not both",
        ));
    }
    Ok(Command::Idle {
        drawer,
        all,
        days: days(parsed)?,
        no_mark: parsed.flag("no-mark"),
        limit: parsed.limit(DEFAULT_LIMIT)?,
    })
}

/// Lists the quiet tasks and, unless told not to, writes the question for each one that is shown.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    drawer: Option<&str>,
    all: bool,
    (days, mark, limit): (i64, bool, usize),
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let cwd = current_dir()?;
    let mut store = Store::open(&home)?;
    let folder = store.site(&cwd)?;
    let scope = match (all, drawer) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let request = IdleTasks {
        scope,
        days,
        mark,
        limit,
    };
    let now = store.clock()?;
    let idled = store.idle_tasks(&caller, &request, &now)?;
    say(out, &idle_report(&request, &idled))
}
