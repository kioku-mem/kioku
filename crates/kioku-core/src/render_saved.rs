//! Showing the memories saved last: a head that says what is listed and where, a line for each memory in the form of the
//! line of a search, and how many more there are and how to see them.

use crate::list_saved::{ListSaved, SavedListed};
use crate::render::escape_line;
use crate::render_search::hit_header;
use crate::search::MAX_LIMIT;
use std::fmt::Write;

/// The options that say where a list looked and from which day, as they are typed to list the same again.
fn options(list: &ListSaved<'_>, listed: &SavedListed) -> String {
    let place = listed
        .drawer
        .as_ref()
        .map_or_else(|| "--all".to_owned(), |drawer| format!("--drawer {drawer}"));
    list.since
        .map_or(place.clone(), |day| format!("{place} --since {day}"))
}

/// The list of the memories saved last as shown to `viewer`: what is listed and where, one line for each memory, and the
/// order that shows the ones that did not fit.
#[must_use]
pub fn saved_report(list: &ListSaved<'_>, listed: &SavedListed, viewer: &str) -> String {
    let place = listed.drawer.as_ref().map_or_else(
        || "every drawer except personal and system".to_owned(),
        |drawer| format!("drawer {drawer}"),
    );
    let since = list
        .since
        .map_or_else(String::new, |day| format!(" saved since {day}"));
    let mut text = format!("{place}: current memories{since}, newest first\n");
    if listed.hits.is_empty() {
        text.push_str(if listed.drawer.is_some() {
            "none; look in every drawer with --all\n"
        } else {
            "none\n"
        });
    }
    for hit in &listed.hits {
        text.push_str(&hit_header(hit, viewer, &escape_line(&hit.title)));
        text.push('\n');
    }
    if listed.more > 0 {
        let total = listed.hits.len().saturating_add(listed.more).min(MAX_LIMIT);
        writeln!(
            text,
            "{} more; show more with: kioku list --saved {} --limit {total}",
            listed.more,
            options(list, listed)
        )
        .ok();
    }
    text
}
