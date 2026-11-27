//! The `kioku search` command.

use crate::failure::Failure;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render::search_report;
use kioku_core::search::{self, Scope, Search};
use kioku_core::{Store, context};
use std::fmt::Write as _;
use std::io::Write;

/// Searches the memories by words and prints what was found.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    drawer: Option<&str>,
    all: bool,
    limit: usize,
    words: &[String],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = required_agent()?;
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
