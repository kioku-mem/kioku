//! The `kioku search` command.

use crate::failure::Failure;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::origin;
use kioku_core::render::{origin_report, search_report};
use kioku_core::search::{self, Scope, Search};
use kioku_core::{Store, context};
use std::fmt::Write as _;
use std::io::Write;

/// The origin a search asks for, when the whole search is one `engram:<number>` word.
fn origin_asked(words: &[String]) -> Option<String> {
    match words {
        [only] => origin::engram_query(only),
        _ => None,
    }
}

/// Where a search was asked to look: a drawer, every drawer or one task.
pub struct Place<'a> {
    /// The drawer asked for.
    pub drawer: Option<&'a str>,
    /// Whether every drawer was asked for.
    pub all: bool,
    /// The task asked for.
    pub task: Option<&'a str>,
}

fn by_origin(
    caller: &str,
    wanted: &str,
    place: &Place<'_>,
    limit: usize,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let scope = place.drawer.map_or(Scope::All, Scope::Drawer);
    let found = store.search_origin(caller, wanted, scope, place.task, limit)?;
    out.write_all(origin_report(&found, wanted, caller).as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| Failure::refused(format!("cannot write the output: {error}")))
}

/// Searches the memories by words and prints what was found.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    place: &Place<'_>,
    limit: usize,
    words: &[String],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let (drawer, all) = (place.drawer, place.all);
    let caller = required_agent()?;
    if let Some(wanted) = origin_asked(words) {
        return by_origin(&caller, &wanted, place, limit, out);
    }
    let typed = search::terms(words);
    let terms = typed.words;
    if terms.is_empty() {
        return Err(Failure::usage(
            "there is no word to search for; write at least one word, for example `kioku search printer setup`",
        ));
    }
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let folder = if all || drawer.is_some() {
        None
    } else {
        context::folder(&home, &current_dir()?)
    };
    let scope = match (all, drawer) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let found = store.search(
        &caller,
        &Search {
            terms: &terms,
            scope,
            task: place.task,
            limit,
        },
    )?;
    let mut text = search_report(&found, &terms, &caller);
    if typed.cut {
        writeln!(
            text,
            "note: a search uses at most {} words of at most {} letters each; the rest was left out",
            search::MAX_TERMS,
            search::MAX_TERM_LETTERS
        )
        .ok();
    }
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| Failure::refused(format!("cannot write the output: {error}")))
}
