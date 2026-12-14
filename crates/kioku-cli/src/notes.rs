//! The `kioku save` and `kioku show` commands.

use crate::failure::Failure;
use crate::rung::{self, How};
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::memory::MAX_BODY_BYTES;
use kioku_core::render::{escape_line, memory_card, saved_line};
use kioku_core::render_map::not_noted_line;
use kioku_core::save_names::names_lines;
use kioku_core::{DrawerChoice, Kind, NewMemory, Store, TextThings, ThingRef};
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
    /// The ticket of a stop, to save even when a memory is alike.
    pub ticket: Option<&'a str>,
    /// The things that the memory talks about.
    pub things: &'a [ThingRef],
    /// The title.
    pub title: &'a str,
}

/// Says what a memory just saved names: it writes the mentions of `--thing`, then reads the things its words name, which are
/// never written. The answer is the `names:` line, and a `note:` line for each step that failed; a failure leaves the memory
/// saved.
pub(crate) fn names_saved(
    store: &mut Store,
    caller: &str,
    memory: i64,
    things: &[ThingRef],
) -> String {
    let mut notes = String::new();
    let by_hand = if things.is_empty() {
        Vec::new()
    } else {
        store.note_things(caller, memory, things).map_or_else(
            |error| {
                notes.push_str(&not_noted_line(memory, &error.to_string()));
                Vec::new()
            },
            |wired| wired.things,
        )
    };
    let found = store.text_names(caller, memory).unwrap_or_else(|error| {
        notes.push_str(&not_noted_line(memory, &error.to_string()));
        TextThings::default()
    });
    format!("{}{notes}", names_lines(memory, &by_hand, &found))
}

/// Saves a memory, loose or in a task, and says where it fell and what it was wired to.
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
    let cwd = current_dir()?;
    let mut store = Store::open(&home)?;
    let place = store.place(&cwd)?;
    let choice = request.drawer.map_or(
        DrawerChoice::Here(place.relative.as_deref()),
        DrawerChoice::Named,
    );
    let saved = store.save_with_ticket(
        &caller,
        &NewMemory {
            drawer: choice,
            kind,
            title: request.title,
            body: &body,
            commit: place.commit.as_deref(),
            origin: request.origin,
            task: request.task,
            allow_alike: false,
        },
        request.ticket,
    )?;
    say(out, &format!("{}\n", saved_line(&saved)))?;
    say(
        out,
        &names_saved(&mut store, &caller, saved.id, request.things),
    )?;
    match &saved.task {
        Some(task) => {
            rung::unheld(out, &store, task)?;
            rung::finish(out, &store, task, How::Touch)
        }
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
