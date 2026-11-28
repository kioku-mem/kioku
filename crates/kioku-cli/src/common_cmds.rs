//! The commands about common areas: the owner's marks and the reading of what is common to a drawer.

use crate::common_args::{CommonCommand, CommonWhere};
use crate::failure::Failure;
use crate::notes::say;
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render_common::{common_report, mark_line, marks_report};
use kioku_core::{CommonScope, CommonTarget, Store, context};
use std::io::Write;

/// Runs a command of the owner about the marks of common areas; the caller was checked to be the owner.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn admin(
    command: &CommonCommand,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    match command {
        CommonCommand::Mark { area, to, remove } => {
            let target = match to {
                CommonWhere::Folder(path) => CommonTarget::Folder(path),
                CommonWhere::Drawer(id) => CommonTarget::Drawer(id),
            };
            let mark = if *remove {
                store.unmark_common(area, target)?
            } else {
                store.mark_common(area, target)?
            };
            say(out, &mark_line(&mark, *remove))
        }
        _ => say(out, &marks_report(&store.common_marks()?)),
    }
}

/// Says what is common to a drawer: the one given, or the one of the folder the caller is in.
///
/// # Errors
/// Returns the failure of the command.
pub(crate) fn read(drawer: Option<&str>, out: &mut dyn Write) -> Result<(), Failure> {
    let caller = required_agent()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let store = Store::open(&home)?;
    let scope = drawer.map_or(CommonScope::Here(folder.as_deref()), CommonScope::Drawer);
    say(out, &common_report(&store.common_of(&caller, scope)?))
}
