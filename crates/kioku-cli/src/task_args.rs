//! Reading the commands of tasks from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_edit_args::NameArg;
use crate::task_move_args::MoveArgs;
use kioku_core::Looking;
use kioku_core::render::escape_line;

/// What the person asked for about a task.
#[derive(Debug, Eq, PartialEq)]
pub enum TaskCommand {
    /// Open a task.
    Open {
        drawer: Option<String>,
        parent: Option<String>,
        debt: bool,
        new: bool,
        why: Option<String>,
        name: Option<String>,
        description: Option<String>,
        title: String,
        done_when: Option<String>,
        decision: Option<i64>,
        after: Vec<String>,
        for_owner: bool,
    },
    /// Write down an idea.
    OpenIdea {
        drawer: Option<String>,
        why: Option<String>,
        text: String,
    },
    /// Open an area.
    OpenArea {
        drawer: Option<String>,
        new: bool,
        why: String,
        name: String,
        description: Option<String>,
        title: String,
    },
    /// List the areas of a drawer.
    ListAreas {
        drawer: Option<String>,
        all: bool,
        closed: bool,
    },
    /// Take a task, taking it over from another live session of the caller when `relay`.
    Take { task: String, relay: bool },
    /// Park a task with a note.
    Park { task: String, note: String },
    /// Leave a note on a task.
    Note { task: String, text: String },
    /// Close a task.
    Close {
        task: String,
        done: bool,
        reason: String,
        proof: Option<String>,
        close_children: bool,
        children_to: Option<String>,
        also: Vec<String>,
        keep: Vec<String>,
        keep_all: bool,
        ok: Option<String>,
    },
    /// Reopen a task.
    Reopen { task: String, reason: String },
    /// Edit the title, the reason, the description or the short name of a task.
    Edit {
        task: String,
        title: Option<String>,
        why: Option<String>,
        description: Option<String>,
        name: NameArg,
        reason: String,
        done_when: Option<String>,
        decision: kioku_core::DecisionChange,
        after: Vec<String>,
        drop_after: Vec<String>,
        ok: Option<String>,
        area: bool,
    },
    /// Hand a task over to another agent.
    Hand {
        task: String,
        to: String,
        reason: String,
        ok: Option<String>,
    },
    /// List tasks.
    List {
        drawer: Option<String>,
        all: bool,
        state: Option<&'static str>,
        by: Option<String>,
        looking: Looking,
        limit: usize,
        old_decision: bool,
        only: kioku_core::Only,
        parents: bool,
    },
    /// Show a task, with the memories that no longer count when `all`.
    Show { task: String, all: bool },
    /// Show what happened to a task.
    History { task: String },
    /// Mark a task stuck with what it lacks, or take the mark away when nothing is lacking.
    Stuck {
        task: String,
        missing: Option<String>,
        ok: Option<String>,
    },
    /// Move a task under another parent.
    Move(MoveArgs),
    /// Show the ladder of a task, or of the rung of the session.
    Ladder { task: Option<String> },
}

pub(crate) fn task(command: TaskCommand) -> Command {
    Command::Task(command)
}

pub(crate) fn blank_reason(parsed: &Parsed, how: &str) -> Result<String, Failure> {
    parsed
        .one("reason")?
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| Failure::usage(format!("--reason is required: {how}")))
}

/// The phrase of the owner given with `--ok`, when there is one; blank is refused.
pub(crate) fn phrase(parsed: &Parsed) -> Result<Option<String>, Failure> {
    let given = parsed.one("ok")?;
    if given.as_deref().is_some_and(|text| text.trim().is_empty()) {
        return Err(Failure::usage(
            "--ok needs the phrase of the owner in words: it cannot be empty",
        ));
    }
    Ok(given)
}

pub(crate) fn take(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["relay"], "take")?;
    let [id] = parsed.exactly(1, "take <task>")? else {
        return Err(Failure::usage("usage: kioku take <task> [--relay]"));
    };
    Ok(task(TaskCommand::Take {
        task: id.clone(),
        relay: parsed.flag("relay"),
    }))
}

pub(crate) fn park(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["note"], "park")?;
    let how = "usage: kioku park <task> --note \"<where the task stands>\", or kioku park <task> \"<where the task stands>\"";
    let flagged = parsed.one("note")?;
    let (id, loose) = match parsed.words.get(1..).unwrap_or_default() {
        [id] => (id, None),
        [id, text] => (id, Some(text)),
        _ => return Err(Failure::usage(how)),
    };
    let note = match (flagged, loose) {
        (Some(_), Some(_)) => {
            return Err(Failure::usage(
                "give the note once: after --note or as the last word, not both",
            ));
        }
        (Some(text), None) => text,
        (None, Some(text)) => text.clone(),
        (None, None) => {
            return Err(Failure::usage(format!(
                "a note is required to park a task: it says where the task stands. {how}"
            )));
        }
    };
    Ok(task(TaskCommand::Park {
        task: id.clone(),
        note,
    }))
}

pub(crate) fn note(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "note")?;
    let [id, text] = parsed.exactly(2, "note <task> <text>")? else {
        return Err(Failure::usage("usage: kioku note <task> <text>"));
    };
    Ok(task(TaskCommand::Note {
        task: id.clone(),
        text: text.clone(),
    }))
}

pub(crate) fn reopen(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["reason"], "reopen")?;
    let [id] = parsed.exactly(1, "reopen <task>")? else {
        return Err(Failure::usage("usage: kioku reopen <task> --reason <why>"));
    };
    let reason = blank_reason(parsed, "say why the task is reopened")?;
    Ok(task(TaskCommand::Reopen {
        task: id.clone(),
        reason,
    }))
}

/// Whether text has the form of the id of a task: a drawer, a dash and four letters or digits.
pub(crate) fn is_task_id(text: &str) -> bool {
    let Some((drawer, tail)) = text.rsplit_once('-') else {
        return false;
    };
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    !drawer.is_empty()
        && drawer.chars().all(|c| plain(c) || c == '_' || c == '-')
        && tail.len() == 4
        && tail.chars().all(plain)
}

pub(crate) fn show(id: &str, all: bool) -> Command {
    Command::Task(TaskCommand::Show {
        task: escape_line(id),
        all,
    })
}

pub(crate) fn history(id: &str) -> Command {
    Command::Task(TaskCommand::History {
        task: escape_line(id),
    })
}

pub(crate) fn ladder(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "ladder")?;
    let task = match parsed.words.get(1..).unwrap_or_default() {
        [] => None,
        [id] => Some(escape_line(id)),
        _ => return Err(Failure::usage("usage: kioku ladder [<task>]")),
    };
    Ok(Command::Task(TaskCommand::Ladder { task }))
}
