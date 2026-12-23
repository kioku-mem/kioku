//! `kioku setup --list`: the only text of `setup` with paths. It says where the memory is, which program and agent the tools
//! use, how each tool reaches the memory and each setting that changed, with its copy; before anything is set up it is the
//! plan of what `setup` would change. It writes nothing.

use crate::admin::say;
use crate::admin_detect::others;
use crate::admin_install::MCP_COMMAND;
use crate::failure::Failure;
use crate::hookup_trust::{mcp_beside, plain};
use crate::install_file::shown;
use crate::install_fill::owner_of;
use crate::install_house::{DEFAULT_AGENT, House};
use crate::install_instructions::{mention_for, notice};
use crate::install_other::dedupe_notes;
use crate::install_preview::render;
use crate::install_state::folder_of;
use crate::session::declared_agent;
use crate::setup_ready::{Ready, plans, ready};
use crate::setup_report::{order, title};
use crate::uninstall_manifest::{Entry, Kind, Loaded, Record};
use crate::uninstall_named::plans_of;
use kioku_core::{AgentKind, Store};
use serde_json::Value;
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

/// What the list says of an entry that the person changed after it was written.
const BY_HAND: &str = " (changed by hand)";

/// The owner of `house`: from `fallback` when it is the same house, or opened from `house` (`unknown` when it cannot be
/// opened).
fn house_owner(house: &Path, fallback: &House) -> Result<String, Failure> {
    let same = std::fs::canonicalize(house)
        .is_ok_and(|real| std::fs::canonicalize(fallback.path()).is_ok_and(|other| real == other));
    if same {
        return owner_of(fallback);
    }
    let Ok(store) = Store::open(house) else {
        return Ok("unknown".to_owned());
    };
    Ok(store
        .agents()?
        .into_iter()
        .find(|agent| agent.kind == AgentKind::Owner)
        .map_or_else(|| "unknown".to_owned(), |agent| agent.name))
}

/// The first lines: the memory, the programs, the folder of the state and the copies.
fn head(
    ready: &Ready,
    (house, exe): (&Path, &Path),
    (owner, agent): (&str, &str),
) -> Result<String, Failure> {
    let state = folder_of(&ready.user);
    let manifest = if ready.before.is_some() {
        "manifest install.json"
    } else {
        "no manifest"
    };
    let server =
        mcp_beside(exe)?.map_or_else(|| "not found next to it".to_owned(), |mcp| shown(&mcp));
    let mut text = format!(
        "memory | {}/.kioku | owner {} | agent {agent}\nprogram {} | server {server}\nstate {} | {manifest}\n",
        shown(house),
        plain(owner),
        shown(exe),
        shown(&state),
    );
    let copies = state.join("backups");
    if copies.is_dir() {
        writeln!(text, "copies {}", shown(&copies)).ok();
    }
    Ok(text)
}

/// Whether the settings of a tool have its hooks: the file of the hooks of Antigravity, the plugin of `OpenCode`, or items
/// under `hooks` in the settings of Claude Code.
fn has_hooks(records: &[&Record]) -> bool {
    records.iter().any(|record| {
        record.path.ends_with("hooks.json")
            || record.path.ends_with("index.js")
            || record.path.ends_with("kioku.js")
            || (record.entries.iter())
                .any(|entry| entry.kind == Kind::Item && entry.place.starts_with("hooks."))
    })
}

/// What a file has of Kioku, one part for each change; the items of a list are counted by their place.
fn parts(record: &Record, left: &[&Entry]) -> Vec<String> {
    let edited = |entry: &Entry| left.iter().any(|stays| std::ptr::eq(*stays, entry));
    let mut parts: Vec<String> = Vec::new();
    let mut lists: Vec<(String, usize, usize, usize)> = Vec::new();
    for entry in &record.entries {
        let mark = if edited(entry) { BY_HAND } else { "" };
        let place = plain(&entry.place);
        match entry.kind {
            Kind::Item => {
                let head = place.split('.').next().unwrap_or_default().to_owned();
                let changed = usize::from(edited(entry));
                if let Some(list) = lists.iter_mut().find(|list| list.0 == head) {
                    list.2 = list.2.saturating_add(1);
                    list.3 = list.3.saturating_add(changed);
                } else {
                    lists.push((head, parts.len(), 1, changed));
                    parts.push(String::new());
                }
            }
            Kind::Key => parts.push(format!("key {place}{mark}")),
            Kind::Block => parts.push(format!("block {place}{mark}")),
            Kind::Off => {
                let was = if entry.raw.get("was") == Some(&Value::Bool(true)) {
                    "was true"
                } else {
                    "was not set"
                };
                parts.push(format!("{place} false, {was}{mark}"));
            }
            Kind::File if edited(entry) => parts.push(format!("whole file{BY_HAND}")),
            Kind::File => {}
        }
    }
    for (head, slot, count, changed) in lists {
        let what = if head == "hooks" { "groups" } else { "items" };
        let mark = match changed {
            0 => String::new(),
            many => format!(" ({many} changed by hand)"),
        };
        if let Some(part) = parts.get_mut(slot) {
            *part = format!("{head} +{count} {what}{mark}");
        }
    }
    if record.created {
        parts.push("created".to_owned());
    } else if let Some(copy) = &record.backup {
        parts.push(format!("copy {}", shown(copy)));
    }
    parts
}

/// Warnings for each listed platform whose user-wide instruction file mentions another memory.
fn instruction_notes(names: &[&str], ready: &Ready) -> Vec<String> {
    let claude_given = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(|value| ready.around.cwd.join(value));
    let opencode_dir = crate::install_folders::opencode_dir(Some(&ready.user), &ready.around.cwd)
        .unwrap_or_else(|| ready.user.join(".config").join("opencode"));
    names
        .iter()
        .filter_map(|name| {
            mention_for(name, &ready.user, claude_given.as_deref(), &opencode_dir)
                .map(|mention| notice(title(name), &mention))
        })
        .collect()
}

/// The list of what the runs of `setup` changed, from the manifest.
fn installed(ready: &Ready, loaded: &Loaded) -> Result<String, Failure> {
    let mut names = loaded.platforms();
    let agent = (names.first())
        .and_then(|name| loaded.agent_of(name))
        .unwrap_or(DEFAULT_AGENT);
    let (house, exe) = (Path::new(&loaded.house), Path::new(&loaded.executable));
    let owner = house_owner(house, &ready.house)?;
    let mut text = head(ready, (house, exe), (&owner, agent))?;
    let chosen = loaded.chosen(&[]);
    let plans = plans_of(loaded, &chosen)?;
    names.sort_by_key(|name| order(name));
    for &name in &names {
        let records: Vec<&Record> = (chosen.iter().copied())
            .filter(|record| record.platform == name)
            .collect();
        let hooked = has_hooks(&records);
        let level = if hooked {
            "level 2, works on its own"
        } else {
            "level 1, works when asked"
        };
        writeln!(text, "{} | {level}", plain(name)).ok();
        for plan in plans.iter().filter(|plan| plan.record.platform == name) {
            let file = shown(&plan.record.path);
            let parts = parts(plan.record, &plan.left).join(" | ");
            writeln!(text, "  file {file} | {parts}").ok();
        }
        if name == "codex" && hooked {
            writeln!(
                text,
                "  approve the hooks of Kioku once in Codex with /hooks"
            )
            .ok();
        }
        if name == "claude-code" {
            match (&loaded.server, loaded.by_hand) {
                (Some(_), _) => writeln!(text, "  {MCP_COMMAND} | ran").ok(),
                (None, true) => writeln!(text, "  {MCP_COMMAND} | to run by hand").ok(),
                (None, false) => None,
            };
        }
    }
    for note in dedupe_notes(others(&ready.around)) {
        writeln!(text, "{note}").ok();
    }
    for note in instruction_notes(&names, ready) {
        writeln!(text, "note: {note}").ok();
    }
    Ok(text)
}

/// What `setup` would change, before anything is set up.
fn would(ready: &Ready) -> Result<String, Failure> {
    let owner = owner_of(&ready.house)?;
    let lead = head(ready, (&ready.home, &ready.exe), (&owner, DEFAULT_AGENT))?;
    let planned = if ready.rows.is_empty() {
        Vec::new()
    } else {
        plans(ready)?.planned
    };
    let mut notes = dedupe_notes(planned.iter().flat_map(|one| one.notes.clone()).collect());
    let names: Vec<&str> = planned.iter().map(|one| one.name).collect();
    notes.extend(instruction_notes(&names, ready));
    let mut text = render(&planned, &ready.rows, (lead, notes));
    text.push_str("nothing was changed: kioku setup makes these changes\n");
    Ok(text)
}

/// Says what `setup` changed, or would change.
///
/// # Errors
/// Returns a refusal when an agent that is not the owner asks, when the home folder is not known, when the house of the folder is another one, or when the manifest or
/// a file of it cannot be read.
pub(crate) fn run(out: &mut dyn Write) -> Result<(), Failure> {
    let ready = ready(declared_agent()?.as_deref())?;
    let text = match &ready.before {
        Some(loaded) => installed(&ready, loaded)?,
        None => would(&ready)?,
    };
    say(out, &text)
}
