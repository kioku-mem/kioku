//! The commands that work on tasks.

use crate::failure::Failure;
use crate::ladder_cmd;
use crate::notes::say;
use crate::nucleus_disk::Folder;
use crate::rung::{self, How};
use crate::session::{current_dir, declared_session, locate_home, required_agent};
use crate::task_args::TaskCommand;
use crate::task_edit_args::NameArg;
use kioku_core::render_task::{
    closed_report, edited_report, handed_report, list_report, marked_line, moved_report,
    opened_line, show_report, taken_report, task_history_report,
};
use kioku_core::search::Scope;
use kioku_core::{
    Children, CloseTask, DrawerChoice, EditTask, ListTasks, NameChange, NewIdea, NewTask,
    SessionTake, Store, context,
};
use std::io::Write;

fn open_store() -> Result<(String, Store), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    Ok((caller, Store::open(&home)?))
}

fn open_task(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::Open {
        drawer,
        parent,
        debt,
        new,
        why,
        name,
        description,
        title,
        done_when,
        decision,
        after,
        for_owner,
    } = command
    else {
        return Ok(());
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let why = match (why, decision) {
        (Some(text), _) => text.clone(),
        (None, Some(number)) => store.decision_title(&caller, *number)?,
        (None, None) => String::new(),
    };
    let choice = drawer
        .as_deref()
        .map_or(DrawerChoice::Here(folder.as_deref()), DrawerChoice::Named);
    let opened = store.open_task(
        &caller,
        &NewTask {
            drawer: choice,
            parent: parent.as_deref(),
            debt: *debt,
            why: &why,
            title,
            name: name.as_deref(),
            description: description.as_deref(),
            allow_alike: *new,
            done_when: done_when.as_deref(),
            decision: *decision,
            after,
            for_owner: *for_owner,
        },
    )?;
    say(out, &format!("{}\n", opened_line(&opened)))?;
    rung::finish(out, &store, &opened.id, How::Touch)
}

fn open_idea(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::OpenIdea { drawer, why, text } = command else {
        return Ok(());
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let choice = drawer
        .as_deref()
        .map_or(DrawerChoice::Here(folder.as_deref()), DrawerChoice::Named);
    let opened = store.open_idea(
        &caller,
        &NewIdea {
            drawer: choice,
            why: why.as_deref(),
            text,
        },
    )?;
    say(out, &format!("{}\n", opened_line(&opened)))
}

fn take_task(task: &str, relay: bool, out: &mut dyn Write) -> Result<(), Failure> {
    let (caller, mut store) = open_store()?;
    let session = declared_session();
    let folder = Folder::of(store.home());
    let alive = |name: &str| folder.as_ref().is_ok_and(|folder| folder.is_alive(name));
    let take = SessionTake {
        session: session.as_deref(),
        relay,
        live: &alive,
    };
    let taken = store.take_task_in(&caller, task, &take)?;
    say(out, &taken_report(&taken, &caller))?;
    rung::finish(out, &store, &taken.id, How::Fix)
}

fn close_task(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::Close {
        task,
        done,
        reason,
        proof,
        close_children,
        children_to,
        also,
        keep,
        keep_all,
        ok,
    } = command
    else {
        return Ok(());
    };
    let (caller, mut store) = open_store()?;
    let dir = current_dir()?;
    let children = match (close_children, children_to.as_deref()) {
        (true, _) => Children::CloseAll,
        (false, Some(place)) => Children::MoveTo(place),
        (false, None) => Children::Unsaid,
    };
    let also: Vec<&str> = also.iter().map(String::as_str).collect();
    let keep: Vec<&str> = keep.iter().map(String::as_str).collect();
    let closed = store.close_task(
        &caller,
        task,
        &CloseTask {
            result: if *done { "done" } else { "abandoned" },
            reason,
            proof: proof.as_deref(),
            children,
            dir: &dir,
            also: &also,
            keep: &keep,
            keep_all: *keep_all,
            ok: ok.as_deref(),
        },
    )?;
    say(out, &closed_report(&closed))
}

fn list_tasks(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    let TaskCommand::List {
        drawer,
        all,
        state,
        by,
        looking,
        limit,
        old_decision,
    } = command
    else {
        return Ok(());
    };
    let caller = required_agent()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let store = Store::open(&home)?;
    let scope = match (all, drawer.as_deref()) {
        (true, _) => Scope::All,
        (false, Some(token)) => Scope::Drawer(token),
        (false, None) => Scope::Here(folder.as_deref()),
    };
    let request = ListTasks {
        scope,
        looking: *looking,
        state: *state,
        by: by.as_deref(),
        limit: *limit,
        old_decision: *old_decision,
    };
    let listed = store.list_tasks(&caller, &request)?;
    say(out, &list_report(&request, &listed))
}

/// Runs a command about a task.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(command: &TaskCommand, out: &mut dyn Write) -> Result<(), Failure> {
    match command {
        TaskCommand::Open { .. } => open_task(command, out),
        TaskCommand::OpenIdea { .. } => open_idea(command, out),
        TaskCommand::Close { .. } => close_task(command, out),
        TaskCommand::List { .. } => list_tasks(command, out),
        TaskCommand::Move(moving) => {
            let (caller, mut store) = open_store()?;
            let moved = store.move_task(
                &caller,
                &moving.task,
                &moving.to,
                &moving.reason,
                moving.ok.as_deref(),
            )?;
            say(out, &moved_report(&moved))?;
            rung::finish(out, &store, &moved.id, How::Fix)
        }
        TaskCommand::Ladder { task } => ladder_cmd::run(task.as_deref(), out),
        TaskCommand::Take { task, relay } => take_task(task, *relay, out),
        TaskCommand::Park { task, note } => {
            let (caller, mut store) = open_store()?;
            let id = store.park_task(&caller, task, note)?;
            say(out, &format!("parked {id}\n"))?;
            rung::finish(out, &store, &id, How::Touch)
        }
        TaskCommand::Note { task, text } => {
            let (caller, mut store) = open_store()?;
            let id = store.note_task(&caller, task, text)?;
            say(out, &format!("noted {id}\n"))?;
            rung::finish(out, &store, &id, How::Touch)
        }
        TaskCommand::Reopen { task, reason } => {
            let (caller, mut store) = open_store()?;
            let id = store.reopen_task(&caller, task, reason)?;
            say(out, &format!("reopened {id}\n"))
        }
        TaskCommand::Edit {
            task,
            title,
            why,
            description,
            name,
            reason,
            done_when,
            decision,
            after,
            drop_after,
            ok,
        } => {
            let (caller, mut store) = open_store()?;
            let edit = EditTask {
                title: title.as_deref(),
                why: why.as_deref(),
                description: description.as_deref(),
                name: match name {
                    NameArg::Keep => NameChange::Keep,
                    NameArg::Set(name) => NameChange::Set(name),
                    NameArg::Clear => NameChange::Clear,
                },
                reason,
                done_when: done_when.as_deref(),
                decision: *decision,
                after,
                drop_after,
                ok: ok.as_deref(),
            };
            let edited = store.edit_task(&caller, task, &edit)?;
            say(out, &edited_report(&edited))?;
            rung::finish(out, &store, &edited.id, How::Touch)
        }
        TaskCommand::Stuck { task, missing, ok } => {
            let (caller, mut store) = open_store()?;
            let marked = store.mark_task(&caller, task, missing.as_deref(), ok.as_deref())?;
            say(out, &marked_line(&marked))
        }
        TaskCommand::Hand {
            task,
            to,
            reason,
            ok,
        } => {
            let (caller, mut store) = open_store()?;
            let handed = store.hand_task(&caller, task, to, reason, ok.as_deref())?;
            say(out, &handed_report(&handed))?;
            rung::release(out, &store, &handed.id, &handed.to)
        }
        TaskCommand::Show { task, all } => {
            let (caller, store) = open_store()?;
            let view = store.view_task(&caller, task, *all)?;
            say(out, &show_report(&view, &caller))
        }
        TaskCommand::History { task } => {
            let (caller, store) = open_store()?;
            say(
                out,
                &task_history_report(&store.task_history(&caller, task)?),
            )
        }
    }
}
