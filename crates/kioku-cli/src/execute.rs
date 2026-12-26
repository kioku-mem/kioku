//! Dispatching a parsed CLI command to its handler.

use crate::args::Command;
use crate::failure::Failure;
use crate::{
    admin, brief, common_args, common_cmds, describe, dispute, duplicates, health, help, hook,
    idle, import, jot, list_drawers, list_saved, nodes, notes, nucleus_cmds, pin, replace, review,
    search, task_cmds, thing, wire,
};
use std::io::{Read, Write};

pub(crate) fn execute(
    command: Command,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    match command {
        Command::Version => writeln!(out, "kioku {}", kioku_core::version())
            .map_err(|error| Failure::unwritten(&error)),
        Command::Help { words } => help::run(&words, out),
        Command::Save {
            drawer,
            kind,
            origin,
            task,
            ticket,
            things,
            title,
            body,
        } => notes::save(
            &notes::SaveRequest {
                drawer: drawer.as_deref(),
                kind: kind.as_deref(),
                origin: origin.as_deref(),
                task: task.as_deref(),
                ticket: ticket.as_deref(),
                things: &things,
                title: &title,
            },
            body,
            input,
            out,
        ),
        wire @ Command::Wire { .. } => wire::run(&wire, out),
        Command::Show { number } => notes::show(number, out),
        Command::Supersede {
            numbers,
            kind,
            reason,
            title,
            body,
        } => replace::supersede(
            &replace::ReplaceRequest {
                numbers: &numbers,
                kind: kind.as_deref(),
                reason: &reason,
                title: &title,
            },
            body,
            input,
            out,
        ),
        other => execute_rest(other, input, out),
    }
}

fn execute_rest(
    command: Command,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    match command {
        Command::Dispute { first, second, why } => dispute::run(first, second, why.as_deref(), out),
        Command::Adopt { number } => replace::adopt(number, out),
        Command::Link { first, second } => replace::link(first, second, out),
        Command::History { number } => replace::history(number, out),
        Command::Pin { number, paper } => pin::run(number, &paper, out),
        Command::Duplicates {
            drawer,
            all,
            tasks,
            limit,
        } => duplicates::run((drawer.as_deref(), all, tasks), limit, out),
        Command::Review { drawer, all, limit } => review::run(drawer.as_deref(), all, limit, out),
        Command::Idle {
            drawer,
            all,
            days,
            no_mark,
            limit,
        } => idle::run(drawer.as_deref(), all, (days, !no_mark, limit), out),
        Command::Jot { drawer, task, text } => {
            jot::run(drawer.as_deref(), task.as_deref(), text, input, out)
        }
        Command::Health => health::run(out),
        Command::Brief { drawer, all } => brief::run(drawer.as_deref(), all, out),
        Command::Task(task) => task_cmds::run(&task, out),
        Command::ListDrawers => list_drawers::run(out),
        Command::ListSaved(saved) => list_saved::run(&saved, out),
        Command::Describe { drawer, text } => describe::run(drawer.as_deref(), text, input, out),
        Command::Session(session) => nucleus_cmds::run(&session, out),
        Command::Search {
            drawer,
            task,
            limit,
            archived,
            words,
        } => search::run(
            &search::Place {
                drawer: drawer.as_deref(),
                task: task.as_deref(),
            },
            (limit, archived),
            &words,
            out,
        ),
        Command::Common(common_args::CommonCommand::Read { drawer }) => {
            common_cmds::read(drawer.as_deref(), out)
        }
        thing @ Command::Thing { .. } => thing::run(&thing, out),
        Command::Nodes(nodes) => nodes::run(&nodes, input, out),
        Command::Import(request) => import::run(&request, out),
        Command::Hook {
            platform,
            event,
            given,
        } => hook::run(&platform, &event, given, out),
        admin_command => admin::run(&admin_command, out),
    }
}
