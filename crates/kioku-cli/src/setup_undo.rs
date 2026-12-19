//! `kioku setup --undo`: takes Kioku out of every tool, as `kioku admin uninstall --yes` does, and says it in plain words. The
//! memory, with everything it saved, and the copies of the settings stay.

use crate::admin::say;
use crate::admin_detect::check_caller;
use crate::failure::Failure;
use crate::install_check::{folders, who_runs};
use crate::install_manifest::path_in;
use crate::install_server::REMOVE;
use crate::install_state::folder_of;
use crate::setup::other_install;
use crate::setup_report::{order, title};
use crate::uninstall_manifest::open;
use crate::uninstall_yes::{Done, Taken, take_out};
use kioku_core::platform::user_home;
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

/// What the undo says when Kioku is in no tool.
const NOT_SET_UP: &str = "Kioku is not set up in any tool. Nothing changed.\n";

/// The line of a tool that Kioku was taken out of.
fn line(tool: &Taken) -> String {
    let mut text = format!("{}: disconnected", title(&tool.name));
    match tool.left {
        0 => text.push('.'),
        1 => text.push_str(", except one setting you changed by hand; it was left as it is. kioku setup --list says which."),
        many => {
            write!(text, ", except {many} settings you changed by hand; they were left as they are. kioku setup --list says which.").ok();
        }
    }
    if tool.on_again {
        text.push_str(" Its own memory is on again.");
    }
    text.push('\n');
    text
}

/// What an undo that went through says.
fn undone(done: &Done) -> String {
    let mut tools: Vec<&Taken> = done.platforms.iter().collect();
    tools.sort_by_key(|tool| order(&tool.name));
    let lines: String = tools.iter().map(|tool| line(tool)).collect();
    let mut text = format!("Kioku is taken out of your tools.\n\n{lines}\n");
    if done.failed.is_some() {
        writeln!(
            text,
            "Claude Code did not take out its Kioku server. To take it out: {REMOVE}\n"
        )
        .ok();
    }
    text.push_str("Your memory is kept, with everything it saved, and so are the copies of your settings.\nkioku setup --list says where they are, if you want to delete them by hand.\n");
    text
}

/// Takes Kioku out of every tool that `kioku setup` put it in.
///
/// # Errors
/// Returns a refusal when an agent runs it, when the tools have Kioku from another install, and the refusals of `admin
/// uninstall`; and the whole text with status 1 when a setting was left or Claude Code kept its server.
pub(crate) fn run(out: &mut dyn Write) -> Result<(), Failure> {
    check_caller()?;
    let user = user_home().ok_or_else(|| {
        Failure::refused(format!(
            "{} is not set to the home folder of the user, so Kioku cannot find the settings of the tools",
            kioku_core::platform::USER_HOME_VAR
        ))
    })?;
    who_runs()?;
    let dir = folder_of(&user);
    let Some(loaded) = open(&dir)? else {
        return say(out, NOT_SET_UP);
    };
    other_install(&loaded, &std::fs::canonicalize(&user).unwrap_or_default())?;
    let manifest = path_in(&dir);
    let mut places: Vec<&Path> = (loaded.records.iter())
        .map(|record| record.path.as_path())
        .collect();
    places.push(&manifest);
    folders(&places)?;
    let Some(done) = take_out(&user, &[])? else {
        return say(out, NOT_SET_UP);
    };
    let text = undone(&done);
    if done.left == 0 && done.failed.is_none() {
        return say(out, &text);
    }
    Err(Failure::answer(1, text.trim_end_matches('\n')))
}
