//! Reading the commands of tasks from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_edit_args::NameArg;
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
    },
    /// Write down an idea.
    OpenIdea {
        drawer: Option<String>,
        why: Option<String>,
        text: String,
    },
    /// Take a task.
    Take { task: String },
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
    },
    /// Hand a task over to another agent.
    Hand {
        task: String,
        to: String,
        reason: String,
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
    },
    /// Show a task, with the memories that no longer count when `all`.
    Show { task: String, all: bool },
    /// Show what happened to a task.
    History { task: String },
    /// Mark a task stuck with what it lacks, or take the mark away when nothing is lacking.
    Stuck {
        task: String,
        missing: Option<String>,
    },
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

pub(crate) fn take(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "take")?;
    let [id] = parsed.exactly(1, "take <task>")? else {
        return Err(Failure::usage("usage: kioku take <task>"));
    };
    Ok(task(TaskCommand::Take { task: id.clone() }))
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

pub(crate) fn list(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &[
            "open",
            "active",
            "parked",
            "closed",
            "by",
            "drawer",
            "all",
            "limit",
            "ideas",
            "today",
            "old-decision",
        ],
        "list",
    )?;
    parsed.exactly(0, "list")?;
    let states: Vec<&'static str> = ["open", "active", "parked", "closed"]
        .into_iter()
        .filter(|state| parsed.flag(state))
        .collect();
    if states.len() > 1 {
        return Err(Failure::usage(
            "choose one of --open, --active, --parked and --closed, not several",
        ));
    }
    let looking = looking(parsed, !states.is_empty())?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to list one drawer or --all to list every drawer, not both",
        ));
    }
    Ok(task(TaskCommand::List {
        drawer,
        all,
        state: states.first().copied(),
        by: parsed.one("by")?,
        looking,
        limit: parsed.limit(kioku_core::DEFAULT_LIST_LIMIT)?,
        old_decision: parsed.flag("old-decision"),
    }))
}

/// What a list is of: the work, only the ideas, or what was touched today, which goes alone or with the place.
fn looking(parsed: &Parsed, has_state: bool) -> Result<Looking, Failure> {
    let (ideas, today) = (parsed.flag("ideas"), parsed.flag("today"));
    if today && (ideas || has_state || parsed.flag("by")) {
        return Err(Failure::usage(
            "--today goes alone, or with --drawer, --all and --limit: it does not go with --open, --active, --parked, --closed, --by or --ideas",
        ));
    }
    Ok(match (ideas, today) {
        (true, _) => Looking::Ideas,
        (_, true) => Looking::Today,
        _ => Looking::Work,
    })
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
