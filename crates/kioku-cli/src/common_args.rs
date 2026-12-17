//! Reading `kioku admin common` and `kioku common`.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;

/// What a command about common areas asks for.
#[derive(Debug, Eq, PartialEq)]
pub enum CommonCommand {
    /// List the areas that have a common mark.
    List,
    /// Put a common mark on an area, or take it away.
    Mark {
        area: String,
        to: CommonWhere,
        remove: bool,
    },
    /// Say what is common to a drawer.
    Read { drawer: Option<String> },
}

/// Where a common mark points.
#[derive(Debug, Eq, PartialEq)]
pub enum CommonWhere {
    /// A folder of the house.
    Folder(String),
    /// A drawer, by its id or an alias.
    Drawer(String),
}

/// The refusal `cause` of `kioku admin common`, with its usage on the next line.
fn refused(cause: &str) -> Failure {
    Failure::usage(format!("{cause}\n{}", crate::help::usage("admin common")))
}

/// Reads `kioku admin common`: with nothing after it, the list of marks; with an area, a mark to put or to take away.
pub(crate) fn admin(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["folder", "drawer", "remove"], "admin common")?;
    let folder = parsed.one("folder")?;
    let drawer = parsed.one("drawer")?;
    let area = match parsed.words.get(2..).unwrap_or_default() {
        [] => None,
        [area] => Some(area.clone()),
        _ => return Err(refused("one area at a time")),
    };
    let Some(area) = area else {
        if folder.is_some() || drawer.is_some() || parsed.flag("remove") {
            return Err(refused("--folder, --drawer and --remove go after the area"));
        }
        return Ok(Command::Common(CommonCommand::List));
    };
    let to = match (folder, drawer) {
        (Some(path), None) => CommonWhere::Folder(path),
        (None, Some(id)) => CommonWhere::Drawer(id),
        _ => {
            return Err(refused(
                "give exactly one of --folder <path> and --drawer <id>",
            ));
        }
    };
    Ok(Command::Common(CommonCommand::Mark {
        area,
        to,
        remove: parsed.flag("remove"),
    }))
}

/// Reads `kioku common [--drawer <id>]`.
pub(crate) fn read(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer"], "common")?;
    parsed.exactly::<0>("common")?;
    Ok(Command::Common(CommonCommand::Read {
        drawer: parsed.one("drawer")?,
    }))
}
