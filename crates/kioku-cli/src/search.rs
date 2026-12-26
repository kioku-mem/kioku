//! The `kioku search` command.

use crate::failure::Failure;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::Store;
use kioku_core::origin;
use kioku_core::render::{origin_report, search_report};
use kioku_core::search::{self, Scope, Search};
use std::fmt::Write as _;
use std::io::Write;

/// The origin a search asks for, when the whole search is one `engram:<number>` word.
fn origin_asked(words: &[String]) -> Option<String> {
    match words {
        [only] => origin::engram_query(only),
        _ => None,
    }
}

/// Where a search was asked to look: a drawer or one task. `--all` is not in it: it means what no option means.
pub struct Place<'a> {
    /// The drawer asked for.
    pub drawer: Option<&'a str>,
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
        .map_err(|error| Failure::unwritten(&error))
}

/// Searches the memories by words and prints what was found. Without `--drawer` the search looks in the whole house, with
/// the drawer of the folder weighing more; `--all` means the same.
/// The memories that were put away come only when `archived` asks for them; a search by origin looks in every state.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    place: &Place<'_>,
    (limit, archived): (usize, bool),
    words: &[String],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let drawer = place.drawer;
    let caller = required_agent()?;
    if let Some(wanted) = origin_asked(words) {
        return by_origin(&caller, &wanted, place, limit, out);
    }
    let typed = search::terms(words);
    let terms = typed.words;
    if terms.is_empty() {
        return Err(Failure::usage(
            "there is no word to search for\nhint: write at least one word, for example `kioku search printer setup`",
        ));
    }
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let folder = if drawer.is_some() {
        None
    } else {
        store.site(&current_dir()?)?
    };
    let scope = drawer.map_or(Scope::Here(folder.as_deref()), Scope::Drawer);
    let found = store.search(
        &caller,
        &Search {
            terms: &terms,
            scope,
            task: place.task,
            limit,
            archived,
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
        .map_err(|error| Failure::unwritten(&error))
}
