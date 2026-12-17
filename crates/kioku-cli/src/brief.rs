//! The `kioku brief` command: the first thing an agent reads when it comes in.

use crate::args::Command;
use crate::failure::Failure;
use crate::health::{ok_line, unreachable};
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::brief_new::with_interview;
use kioku_core::render_brief::{brief_report, failing_line};
use kioku_core::search::Scope;
use kioku_core::{Store, Verdict};
use std::io::Write;

/// Reads `kioku brief` and its options.
///
/// # Errors
/// Returns a usage failure when the command line is not understood.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed
        .allow(&["drawer", "all"], "brief")
        .map_err(|failure| {
            Failure::usage(format!(
                "{}; it takes --drawer <id> or --all",
                failure.message
            ))
        })?;
    parsed.exactly::<0>("brief")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to open one drawer or --all to open every drawer, not both",
        ));
    }
    Ok(Command::Brief { drawer, all })
}

/// Says in a few lines how the house is and what is alive in a drawer. It reads first, then finds out the health, then
/// writes the question for the quiet tasks it shows, and it comes out whatever the health or the writing say; only a
/// house that cannot be reached at all gives a status. In a new house the brief comes with the line that says so first
/// and the first interview after it.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(drawer: Option<&str>, all: bool, out: &mut dyn Write) -> Result<(), Failure> {
    let home = locate_home().map_err(|failure| unreachable(&failure.message))?;
    let mut store = Store::open(&home).map_err(|error| unreachable(&error.to_string()))?;
    let caller = required_agent()?;
    let cwd = current_dir()?;
    let folder = store
        .site(&cwd)
        .map_err(|error| unreachable(&error.to_string()))?;
    let by_default = store
        .by_default(&cwd)
        .map_err(|error| unreachable(&error.to_string()))?;
    let scope = match (all, drawer) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let mut brief = store.brief(&caller, scope)?;
    let health = match store
        .health(&caller)
        .map_err(|error| unreachable(&error.to_string()))?
    {
        Verdict::Ok(health) => ok_line(&health),
        Verdict::Fails(fault) => failing_line(&fault, &brief.owner),
    };
    store.ask_quiet(&caller, &mut brief);
    // A folder that reaches `home` only because no drawer holds it is not called the root of the house.
    let shown = match scope {
        Scope::Here(_) if by_default => Scope::Here(None),
        _ => scope,
    };
    let report = brief_report(shown, &caller, &health, &brief);
    if matches!(store.is_new_house(), Ok(true)) {
        return say(out, &with_interview(&report));
    }
    say(out, &report)
}
