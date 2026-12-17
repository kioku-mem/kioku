//! The `kioku list --saved` command: the current memories of a place, the newest first.

use crate::args::Command;
use crate::failure::Failure;
use crate::notes::say;
use crate::parsed::Parsed;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render_saved::saved_report;
use kioku_core::search::Scope;
use kioku_core::{DEFAULT_LIST_LIMIT, ListSaved, Store, is_day};
use std::io::Write;

/// What `kioku list --saved` was asked.
#[derive(Debug, Eq, PartialEq)]
pub struct Saved {
    pub(crate) drawer: Option<String>,
    pub(crate) all: bool,
    pub(crate) since: Option<String>,
    pub(crate) limit: usize,
}

/// Whether `kioku list` asks for the memories saved last: with `--saved`, or with `--since`, which only goes with it.
pub(crate) fn asked(parsed: &Parsed) -> bool {
    parsed.flag("saved") || parsed.flag("since")
}

/// Reads `kioku list --saved`, which goes alone or with `--since`, `--drawer`, `--all` and `--limit`. `--since` without
/// `--saved` is refused: it is the day from which `kioku list --saved` lists.
pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    if !parsed.flag("saved") {
        return Err(Failure::usage(
            "--since goes with --saved: it is the day from which the memories are listed, for example `kioku list --saved --since 2031-02-07`",
        ));
    }
    parsed.allow(
        &["saved", "since", "drawer", "all", "limit"],
        "list --saved",
    )?;
    parsed.exactly::<0>("list")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to list one drawer or --all to list every drawer, not both",
        ));
    }
    let since = parsed.one("since")?;
    if since.as_deref().is_some_and(|day| !is_day(day)) {
        return Err(Failure::usage(
            "--since takes a day written as YYYY-MM-DD, for example `kioku list --saved --since 2031-02-07`",
        ));
    }
    Ok(Command::ListSaved(Saved {
        drawer,
        all,
        since,
        limit: parsed.limit(DEFAULT_LIST_LIMIT)?,
    }))
}

/// Lists the current memories of a place, the newest first.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn run(asked: &Saved, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let cwd = current_dir()?;
    let store = Store::open(&home)?;
    let folder = store.site(&cwd)?;
    let scope = match (asked.all, asked.drawer.as_deref()) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let list = ListSaved {
        scope,
        since: asked.since.as_deref(),
        limit: asked.limit,
    };
    let listed = store.list_saved(&caller, &list)?;
    say(out, &saved_report(&list, &listed, &caller))
}
