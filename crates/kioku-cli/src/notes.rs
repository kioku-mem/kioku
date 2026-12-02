//! The `kioku save` and `kioku show` commands.

use crate::failure::Failure;
use crate::rung::{self, How};
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::memory::MAX_BODY_BYTES;
use kioku_core::render::{escape_line, memory_card, saved_line};
use kioku_core::render_map::not_noted_line;
use kioku_core::{DrawerChoice, Kind, NewMemory, Store, ThingRef, context};
use std::io::{Read, Write};

pub(crate) fn say(out: &mut dyn Write, text: &str) -> Result<(), Failure> {
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| Failure::refused(format!("cannot write the output: {error}")))
}

pub(crate) fn kind_from(text: Option<&str>) -> Result<Kind, Failure> {
    text.and_then(Kind::parse).ok_or_else(|| {
        let given = text.map_or_else(String::new, |t| format!(" (got '{}')", escape_line(t)));
        Failure::usage(format!(
            "--kind is required and must be one of: {}{given}",
            Kind::list()
        ))
    })
}

pub(crate) fn read_body(body: String, input: &mut dyn Read) -> Result<String, Failure> {
    if body != "-" {
        return Ok(body);
    }
    let limit = u64::try_from(MAX_BODY_BYTES)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let mut bytes = Vec::new();
    input
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| Failure::usage(format!("cannot read the input: {error}")))?;
    String::from_utf8(bytes)
        .map_err(|_| Failure::usage("the input is not valid UTF-8; every text must be UTF-8"))
}

/// What the person typed to save a memory, apart from its body.
pub struct SaveRequest<'a> {
    /// The drawer asked for, if any.
    pub drawer: Option<&'a str>,
    /// The type asked for, if any.
    pub kind: Option<&'a str>,
    /// The origin given, if any.
    pub origin: Option<&'a str>,
    /// The task given, if any.
    pub task: Option<&'a str>,
    /// Whether the person asked to save even when a memory is alike.
    pub allow_alike: bool,
    /// The things that the memory talks about.
    pub things: &'a [ThingRef],
    /// The title.
    pub title: &'a str,
}

/// Saves a loose memory and says where it fell.
///
/// # Errors
/// Returns the failure of the command.
pub fn save(
    request: &SaveRequest<'_>,
    body: String,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let kind = kind_from(request.kind)?;
    let body = read_body(body, input)?;
    let caller = required_agent()?;
    let home = locate_home()?;
    let place = context::inspect(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let choice = request.drawer.map_or(
        DrawerChoice::Here(place.relative.as_deref()),
        DrawerChoice::Named,
    );
    let saved = store.save(
        &caller,
        &NewMemory {
            drawer: choice,
            kind,
            title: request.title,
            body: &body,
            commit: place.commit.as_deref(),
            origin: request.origin,
            task: request.task,
            allow_alike: request.allow_alike,
        },
    )?;
    say(out, &format!("{}\n", saved_line(&saved)))?;
    if !request.things.is_empty()
        && let Err(error) = store.note_things(&caller, saved.id, request.things)
    {
        say(out, &not_noted_line(saved.id, &error.to_string()))?;
    }
    match &saved.task {
        Some(task) => rung::finish(out, &store, task, How::Touch),
        None => Ok(()),
    }
}

/// Shows a memory.
///
/// # Errors
/// Returns the failure of the command.
pub fn show(number: i64, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let store = Store::open(&home)?;
    let memory = store.view(&caller, number)?;
    say(out, &memory_card(&memory, &caller))
}
