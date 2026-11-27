//! The `kioku supersede` and `kioku adopt` commands.

use crate::failure::Failure;
use crate::notes::{kind_from, read_body, say};
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render::{adopted_line, history_report, linked_line, replaced_line};
use kioku_core::{Replacement, Store, context};
use std::io::{Read, Write};

/// What the person typed to replace memories, apart from the body.
pub struct ReplaceRequest<'a> {
    /// The numbers to replace.
    pub numbers: &'a [i64],
    /// The type asked for, if any.
    pub kind: Option<&'a str>,
    /// Why they are replaced.
    pub reason: &'a str,
    /// The title of the new memory.
    pub title: &'a str,
}

/// Replaces memories with a new one and says where it fell.
///
/// # Errors
/// Returns the failure of the command.
pub fn supersede(
    request: &ReplaceRequest<'_>,
    body: String,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let kind = request.kind.map(|text| kind_from(Some(text))).transpose()?;
    let body = read_body(body, input)?;
    let caller = required_agent()?;
    let home = locate_home()?;
    let place = context::inspect(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let replaced = store.supersede(
        &caller,
        &Replacement {
            numbers: request.numbers,
            kind,
            reason: request.reason,
            title: request.title,
            body: &body,
            commit: place.commit.as_deref(),
        },
    )?;
    say(out, &format!("{}\n", replaced_line(&replaced)))
}

/// Copies the memory of another agent to the caller and says where the copy fell.
///
/// # Errors
/// Returns the failure of the command.
pub fn adopt(number: i64, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let mut store = Store::open(&home)?;
    let adopted = store.adopt(&caller, number)?;
    say(out, &format!("{}\n", adopted_line(&adopted)))
}

/// Joins two memories with "see also" and says what happened.
///
/// # Errors
/// Returns the failure of the command.
pub fn link(first: i64, second: i64, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let mut store = Store::open(&home)?;
    let linked = store.link(&caller, first, second)?;
    say(out, &format!("{}\n", linked_line(linked)))
}

/// Shows the replacements around a memory.
///
/// # Errors
/// Returns the failure of the command.
pub fn history(number: i64, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let history = store.history(&caller, number)?;
    say(out, &history_report(&history))
}
