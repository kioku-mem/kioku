//! Reading the commands of tasks from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_edit_args::NameArg;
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

fn task(command: TaskCommand) -> Command {
    Command::Task(command)
}

pub(crate) fn blank_reason(parsed: &Parsed, how: &str) -> Result<String, Failure> {
    parsed
        .one("reason")?
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| Failure::usage(format!("--reason is required: {how}")))
}

pub(crate) fn open(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &[
            "drawer",
            "parent",
            "debt",
            "new",
            "why",
            "name",
            "description",
            "done-when",
            "decision",
        ],
        "open",
    )?;
    let [title] = parsed.exactly(1, "open <title>")? else {
        return Err(Failure::usage(
            "usage: kioku open [--drawer <id>] [--parent <task>] [--debt] [--new] [--name <name>] [--description <text>] [--done-when <text>] [--decision <memory>] --why <why> [--] <title>",
        ));
    };
    let decision = crate::task_decision_args::given(parsed)?;
    let why = match parsed.one("why")? {
        Some(text) if text.trim().is_empty() => None,
        other => other,
    };
    if why.is_none() && decision.is_none() {
        return Err(Failure::usage(
            "--why is required: say why the task exists, for example `kioku open --why \"the printer must work on Monday\" \"Fix the printer\"`, or give the memory it comes from with --decision <number>",
        ));
    }
    let parent = parsed.one("parent")?;
    let debt = parsed.flag("debt");
    if debt && parent.is_none() {
        return Err(Failure::usage(
            "--debt needs --parent: a debt is a child task that records what its parent left owing",
        ));
    }
    Ok(task(TaskCommand::Open {
        drawer: parsed.one("drawer")?,
        parent,
        debt,
        new: parsed.flag("new"),
        why,
        name: parsed.one("name")?,
        description: parsed.one("description")?,
        title: title.clone(),
        done_when: parsed.one("done-when")?,
        decision,
    }))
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
        limit: parsed.limit(kioku_core::DEFAULT_LIST_LIMIT)?,
        old_decision: parsed.flag("old-decision"),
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
