//! `kioku admin sync --yes`: writes what `sync_plan` decided, as one run that is all or nothing, with the code of `install`: the
//! lock, the copy of each file before it is touched, the write of each file by a temporary file after the check of its
//! SHA-256, and the manifest last. When anything fails after the first write, the files are put back, the copies and the
//! folders that the run made are taken away, and the manifest is as it was.

use crate::admin::say;
use crate::failure::Failure;
use crate::install_house::{House, Settled, settle};
use crate::install_journal::Journal;
use crate::install_manifest::{Facts, load, merged, not_understood, path_in, write};
use crate::install_modes::Change;
use crate::install_server::{Added, record, replace};
use crate::install_state::{State, folder_of};
use crate::install_write::{Written, now, put};
use crate::sync_plan::{Item, Plan};
use crate::sync_report::{Lines, text};
use crate::uninstall_yes::explain;
use serde_json::{Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What the run is made of.
pub(crate) struct Ask<'a> {
    pub(crate) user: &'a Path,
    pub(crate) facts: Facts<'a>,
    pub(crate) plan: &'a Plan<'a>,
    /// The change of mode that the run makes, when it is one.
    pub(crate) change: Option<&'a Change>,
    /// The server that a run had Claude Code add, as the manifest says it.
    pub(crate) added: Option<&'a Added>,
}

/// What the run did: the files it wrote, the copy of `.claude.json` it made before replacing the server, and whether it
/// replaced the server.
type Done = (Vec<Written>, Option<PathBuf>, bool);

/// The manifest as it was, with the fingerprint of each item that the run writes in place of the one that the manifest has for
/// it, so that the record keeps one entry for each thing and not the old one beside the new one.
fn swapped(mut old: Map<String, Value>, todo: &[&Item<'_>]) -> Map<String, Value> {
    let Some(Value::Array(files)) = old.get_mut("files") else {
        return old;
    };
    for record in files {
        let path = record
            .get("path")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let Some(item) = todo
            .iter()
            .find(|item| path.as_deref() == item.record.path.to_str())
        else {
            continue;
        };
        let entries = record.get_mut("entries").and_then(Value::as_array_mut);
        for entry in entries.into_iter().flatten() {
            let Some(Value::String(sha)) = entry.get_mut("sha256") else {
                continue;
            };
            if let Some((_, to)) = item.edit.swaps.iter().find(|(from, _)| from == sha) {
                to.clone_into(sha);
            }
        }
    }
    old
}

/// The steps, in order. What was made goes in `journal`, so that a failure can undo it, and the agents that a change of mode
/// registered go in `settled`, because a failure leaves them registered.
fn steps(
    ask: &Ask<'_>,
    house: Option<House>,
    (journal, settled): (&mut Journal, &mut Settled),
) -> Result<Done, Failure> {
    let todo: Vec<&Item<'_>> = ask
        .plan
        .items
        .iter()
        .filter(|item| item.edit.bytes.is_some())
        .collect();
    let has_server = ask.plan.server.is_some() && ask.added.is_some();
    if todo.is_empty() && !has_server {
        return Ok((Vec::new(), None, false));
    }
    let mut state = State::take(ask.user, journal)?;
    let Some(old) = load(state.dir())? else {
        return Err(not_understood(&path_in(state.dir())));
    };
    if let (Some(house), Some(change)) = (house, ask.change) {
        settle(house, &change.agents, settled)?;
    }
    let mut written = Vec::new();
    for item in &todo {
        let held = now(&item.record.path)?;
        let new = item.edit.bytes.clone().unwrap_or_default();
        let marks = item.edit.marks.clone();
        written.push(put(
            &item.record.platform,
            (&item.record.path, held),
            (new, marks, item.sha.as_deref(), None),
            (&mut state, journal),
        )?);
    }
    let records: Vec<Value> = written.iter().map(|done| done.record.clone()).collect();
    let (mut commands, mut copy, mut updated_server) = (Vec::new(), None, false);
    if let (Some(server), Some(added)) = (&ask.plan.server, ask.added) {
        copy = replace(server, added, ask.user, (&mut state, journal))?;
        let config = added.config.as_deref();
        commands.push(record(server, &added.program, config));
        updated_server = true;
    }
    let manifest = merged(Some(&swapped(old, &todo)), &ask.facts, (records, commands));
    write(state.dir(), &manifest)?;
    Ok((written, copy, updated_server))
}

/// What a run that went through did: the files that it wrote, the entries that it left because the user edited them, and
/// whether it replaced the server of Claude Code.
#[derive(Clone, Copy, Default)]
pub(crate) struct Synced {
    pub(crate) written: usize,
    pub(crate) left: usize,
    pub(crate) server: bool,
}

/// Writes the plan and says what was done, with the entries that it left because the user edited them.
///
/// # Errors
/// Returns the refusal of the lock, of the manifest or of a file, or the cause of the first step that failed, after everything
/// that the run made has been taken away.
pub(crate) fn run(
    ask: &Ask<'_>,
    house: Option<House>,
    out: &mut dyn Write,
) -> Result<Synced, Failure> {
    let (mut journal, mut settled) = (Journal::default(), Settled::default());
    match steps(ask, house, (&mut journal, &mut settled)) {
        Ok((written, copy, server)) => {
            let manifest = path_in(&folder_of(ask.user));
            let lines = Lines {
                manifest: &manifest,
                plan: ask.plan,
                written: Some(&written),
                change: ask.change,
                added: &settled.added,
                copy: copy.as_deref(),
            };
            say(out, &text(&lines))?;
            Ok(Synced {
                written: written.len(),
                left: ask.plan.items.iter().map(|item| item.edit.left.len()).sum(),
                server,
            })
        }
        Err(failure) => {
            let touched = journal.touched();
            let stuck = journal.undo();
            let failure = explain(failure, touched, &stuck, ask.user);
            if settled.added.is_empty() {
                return Err(failure);
            }
            Err(Failure {
                message: format!(
                    "{}\nhint: this run registered {}, and they stay",
                    failure.message,
                    settled.added.join(", ")
                ),
                ..failure
            })
        }
    }
}
