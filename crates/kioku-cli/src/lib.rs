//! Command-line logic of Kioku, kept apart from the entry point so it can be tested.

mod admin;
mod admin_args;
mod admin_detect;
mod admin_hookup;
mod admin_install;
mod admin_modes;
mod admin_relocate;
mod admin_sync;
mod admin_thing;
mod admin_uninstall;
mod args;
mod bounce_keys;
mod bounce_plan;
mod brief;
mod command;
mod common_args;
mod common_cmds;
mod describe;
mod dispute;
mod duplicates;
mod failure;
mod hash_hint;
mod health;
mod help;
mod help_admin;
#[cfg(test)]
mod help_page;
mod help_table;
mod help_tasks;
mod hook;
mod hook_antigravity;
mod hook_antigravity_caller;
mod hook_antigravity_record;
mod hook_antigravity_start;
mod hook_antigravity_tool;
mod hook_antigravity_watch;
mod hook_args;
mod hook_claude_code;
mod hook_compact;
mod hook_fit;
mod hook_input;
mod hook_opencode;
mod hook_own;
mod hook_stop;
mod hook_stop_drawers;
mod hook_stop_text;
mod hookup_antigravity;
mod hookup_claude;
mod hookup_opencode;
mod hookup_trust;
mod idle;
mod install_agents;
mod install_apply;
mod install_atomic;
mod install_check;
mod install_checks;
mod install_checks_run;
mod install_command;
mod install_disk;
mod install_file;
mod install_fill;
mod install_folders;
mod install_foreign;
mod install_house;
mod install_journal;
mod install_json;
mod install_manifest;
mod install_marks;
mod install_memory;
mod install_modes;
mod install_other;
mod install_package;
mod install_package_plan;
mod install_paper;
mod install_plan;
mod install_preview;
mod install_questions;
mod install_record;
mod install_refusal;
mod install_report;
mod install_requires;
mod install_requires_run;
mod install_rows;
mod install_server;
mod install_sha;
mod install_shell;
mod install_stale;
mod install_state;
mod install_toml;
mod install_tools;
mod install_write;
mod install_yes;
mod jot;
mod ladder_cmd;
mod list_drawers;
mod list_saved;
mod memory_args;
mod notes;
mod nucleus;
mod nucleus_cmds;
mod nucleus_disk;
mod nucleus_memory;
mod nucleus_peek;
mod parsed;
mod pin;
mod replace;
mod review;
mod rung;
mod save_args;
mod search;
pub mod served;
mod session;
mod session_args;
mod session_close;
mod session_fit;
mod session_process;
mod setup;
mod setup_args;
mod setup_list;
mod setup_ready;
mod setup_report;
mod setup_skip;
mod setup_undo;
mod sync_edit;
mod sync_plan;
mod sync_report;
mod sync_yes;
mod task_area_args;
mod task_area_cmds;
mod task_args;
mod task_close_args;
mod task_cmds;
mod task_decision_args;
mod task_edit_args;
mod task_edit_cmds;
mod task_list_args;
mod task_move_args;
mod task_open_args;
mod task_stuck_args;
mod terminal_reader;
#[cfg(test)]
mod test_child;
mod thing;
pub mod tool_line;
pub mod tool_names;
mod transcript;
mod transcript_forms;
mod transcript_lines;
mod uninstall_entries;
mod uninstall_manifest;
mod uninstall_named;
mod uninstall_plan;
mod uninstall_report;
mod uninstall_yes;
mod way;
mod wire;
mod wire_help;

use args::Command;
use failure::Failure;
use std::ffi::OsString;
use std::io::{Read, Write};

/// Exit status for a successful run.
const SUCCESS: u8 = 0;
/// Exit status when the message of a failure could not be written: the one of any output that cannot be written.
const IO_ERROR: u8 = failure::REFUSED;

fn execute(command: Command, input: &mut dyn Read, out: &mut dyn Write) -> Result<(), Failure> {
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
            words,
        } => search::run(
            &search::Place {
                drawer: drawer.as_deref(),
                task: task.as_deref(),
            },
            limit,
            &words,
            out,
        ),
        Command::Common(common_args::CommonCommand::Read { drawer }) => {
            common_cmds::read(drawer.as_deref(), out)
        }
        thing @ Command::Thing { .. } => thing::run(&thing, out),
        Command::Hook {
            platform,
            event,
            given,
        } => hook::run(&platform, &event, given, out),
        admin_command => admin::run(&admin_command, out),
    }
}

/// Runs the command line and returns the process exit status.
///
/// The house comes from `KIOKU_HOME` and the caller from `KIOKU_AGENT`. The standard input is read only when
/// a body is given as `-`; `kioku hook` reads the standard input of the process itself, so it only works from the
/// executable.
pub fn run(
    args: &[OsString],
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let outcome = args::parse(args).and_then(|command| execute(command, input, out));
    match outcome {
        Ok(()) => SUCCESS,
        Err(failure) => {
            let written = if failure.whole {
                writeln!(out, "{}", failure.message)
            } else {
                writeln!(err, "kioku: {}", failure.message)
            };
            match written {
                Ok(()) => failure.code,
                Err(_) => IO_ERROR,
            }
        }
    }
}
