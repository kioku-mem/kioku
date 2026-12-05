//! Reading the command line into a command.

use crate::failure::Failure;
use crate::hash_hint::exactly_numbered;
use crate::parsed::{Parsed, scan};
use crate::session_args::{self, SessionCommand};
use crate::task_args::{self, TaskCommand};
use crate::{admin_args, admin_install::Request, admin_relocate::Relocation};
use crate::{admin_thing::ThingOrder, brief, duplicates, idle, memory_args, review};
use crate::{
    task_close_args, task_edit_args, task_list_args, task_move_args, task_open_args,
    task_stuck_args,
};
use kioku_core::{AgentKind, AliasSpec, CableSpec, RetireSpec, ThingRef};
use kioku_core::{render::escape_line, search};
use std::ffi::OsString;

/// What the person asked for.
#[derive(Debug, Eq, PartialEq)]
pub enum Command {
    /// Print the version.
    Version,
    /// Open a new house.
    Init { owner: String },
    /// Register an agent.
    AgentAdd {
        name: String,
        kind: AgentKind,
        personal: bool,
        drawers: Vec<String>,
    },
    /// List the agents.
    AgentList,
    /// Add a drawer.
    DrawerAdd {
        id: String,
        path: String,
        name: Option<String>,
    },
    /// Give a drawer an alias.
    DrawerAlias { drawer: String, alias: String },
    /// List the drawers.
    DrawerList,
    /// Give a drawer a long name and maybe an alias.
    DrawerName {
        drawer: String,
        name: String,
        alias: Option<String>,
    },
    /// Give a drawer a folder besides its root.
    FolderAdd { drawer: String, path: String },
    /// Take a folder away from a drawer.
    FolderRemove { drawer: String, path: String },
    /// List the extra folders of the drawers or of one.
    FolderList { drawer: Option<String> },
    /// Relocate trees of tasks to other drawers, undo a relocation, or list them.
    Relocate(Relocation),
    /// Merge a thing into another one, or move a thing to another drawer.
    ThingOrders(ThingOrder),
    /// Report the settings of the connection.
    Doctor,
    /// Save a loose memory.
    Save {
        drawer: Option<String>,
        kind: Option<String>,
        origin: Option<String>,
        task: Option<String>,
        allow_alike: bool,
        things: Vec<ThingRef>,
        title: String,
        body: String,
    },
    /// Say what a memory talks about.
    Wire {
        number: i64,
        things: Vec<ThingRef>,
        aliases: Vec<AliasSpec>,
        cables: Vec<CableSpec>,
        retires: Vec<RetireSpec>,
        here: bool,
        new: bool,
    },
    /// Show a memory.
    Show { number: i64 },
    /// Put two memories that clash to the owner of the house.
    Dispute {
        first: i64,
        second: i64,
        why: Option<String>,
    },
    /// Replace memories with a new one.
    Supersede {
        numbers: Vec<i64>,
        kind: Option<String>,
        reason: String,
        title: String,
        body: String,
    },
    /// Copy the memory of another agent to the caller.
    Adopt { number: i64 },
    /// Join two memories with "see also".
    Link { first: i64, second: i64 },
    /// Show the replacements around a memory.
    History { number: i64 },
    /// Say in which paper the rule of a memory lives.
    Pin { number: i64, paper: String },
    /// List the tasks that stopped moving.
    Idle {
        drawer: Option<String>,
        all: bool,
        days: i64,
        no_mark: bool,
        limit: usize,
    },
    /// List the alike memories or tasks of a drawer.
    Duplicates {
        drawer: Option<String>,
        all: bool,
        tasks: bool,
        limit: usize,
    },
    /// List what does not fit in the memory of a drawer, reading only.
    Review {
        drawer: Option<String>,
        all: bool,
        limit: usize,
    },
    /// Say in one line whether the memory works.
    Health,
    /// Open a drawer: health, the drawer and what is alive in it.
    Brief { drawer: Option<String>, all: bool },
    /// Leave a jot.
    Jot {
        drawer: Option<String>,
        task: Option<String>,
        text: String,
    },
    /// Search the memories by words.
    Search {
        drawer: Option<String>,
        all: bool,
        task: Option<String>,
        limit: usize,
        words: Vec<String>,
    },
    /// List the drawers with their alive work.
    ListDrawers,
    /// List the current memories of a place, the newest first.
    ListSaved(crate::list_saved::Saved),
    /// Write or show the description of a drawer.
    Describe {
        drawer: Option<String>,
        text: Option<String>,
    },
    /// Something about a task.
    Task(TaskCommand),
    /// Something about the notes of the session.
    Session(SessionCommand),
    /// Say or change the splitter of the search index.
    Tokenizer { value: Option<String> },
    /// Say or change the language of the house.
    Language { value: Option<String> },
    /// Something about common areas.
    Common(crate::common_args::CommonCommand),
    /// What a platform starts by itself at a moment of a session.
    Hook { platform: String, event: String },
    /// Show what to put in the settings of a platform so that it starts the hooks and the program for assistants.
    Hookup { platform: String, agent: String },
    /// Say which of the platforms are on the machine, reading only.
    Detect,
    /// Show what the installer would write in each platform, writing nothing.
    Install(Request),
    /// Show what the installer would take away, or take it away: the entries that it put and that are still as it wrote them.
    Uninstall(crate::admin_uninstall::Request),
    /// Show what the installer would write again because the program or the house moved, or write it.
    Sync(crate::admin_sync::Request),
    /// Show a thing with its aliases, its cables and the memories that talk about it.
    Thing {
        name: kioku_core::ThingName,
        drawer: Option<String>,
        all: bool,
        all_cables: bool,
    },
}

fn show_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["all"], "show")?;
    let [text] = exactly_numbered(parsed, 1, "show <number>", (1, "kioku show 5"))? else {
        return Err(Failure::usage(
            "usage: kioku show <number> | <task> [--all]",
        ));
    };
    if task_args::is_task_id(text) {
        return Ok(task_args::show(text, parsed.flag("all")));
    }
    if parsed.flag("all") {
        return Err(Failure::usage(
            "--all is for tasks: it shows the memories of a task that no longer count; a memory is shown whole as it is",
        ));
    }
    Ok(Command::Show {
        number: memory_args::number(text)?,
    })
}

fn search_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer", "all", "limit", "task"], "search")?;
    let drawer = parsed.one("drawer")?;
    let all = parsed.flag("all");
    let task = parsed.one("task")?;
    if task.is_some() && (all || drawer.is_some()) {
        return Err(Failure::usage(
            "--task already narrows the search to one task: leave out --drawer and --all",
        ));
    }
    if all && drawer.is_some() {
        return Err(Failure::usage(
            "use --drawer to search one drawer or --all to search every drawer, not both",
        ));
    }
    let limit = parsed.limit(search::DEFAULT_LIMIT)?;
    Ok(Command::Search {
        drawer,
        all,
        task,
        limit,
        words: parsed.words.get(1..).unwrap_or_default().to_vec(),
    })
}

fn describe_command(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["drawer"], "describe")?;
    let text = match parsed.words.get(1..).unwrap_or_default() {
        [] => None,
        [text] => Some(text.clone()),
        _ => {
            return Err(Failure::usage(
                "usage: kioku describe [--drawer <id>] [<text>]: the text is one argument, between quotes",
            ));
        }
    };
    Ok(Command::Describe {
        drawer: parsed.one("drawer")?,
        text,
    })
}

/// Reads the command line (without the program name) into a command.
///
/// # Errors
/// Returns a usage failure when the command line is not understood.
pub fn parse(args: &[OsString]) -> Result<Command, Failure> {
    let parsed = scan(args)?;
    let first = parsed.words.first().map(String::as_str);
    match first {
        None if parsed.flag("version") && parsed.options.len() == 1 => Ok(Command::Version),
        None => Err(Failure::usage(
            "missing command; try `kioku --version`, `kioku save`, `kioku show`, `kioku search`, `kioku jot`, `kioku health` or `kioku admin`",
        )),
        Some("admin") => admin_args::admin(&parsed),
        Some("common") => crate::common_args::read(&parsed),
        Some("hook") => crate::hook_args::parse(&parsed),
        Some("save") => crate::save_args::save_command(&parsed),
        Some("show") => show_command(&parsed),
        Some("dispute") => crate::dispute::parse(&parsed),
        Some("supersede") => memory_args::supersede(&parsed),
        Some("adopt") => memory_args::adopt(&parsed),
        Some("link") => memory_args::link(&parsed),
        Some("wire") => crate::wire::parse(&parsed),
        Some("history") => memory_args::history(&parsed),
        Some("pin") => memory_args::pin(&parsed),
        Some("idle") => idle::parse(&parsed),
        Some("duplicates") => duplicates::parse(&parsed),
        Some("review") => review::parse(&parsed),
        Some("jot") => memory_args::jot(&parsed),
        Some("health") => memory_args::health(&parsed),
        Some("brief") => brief::parse(&parsed),
        Some("search") => search_command(&parsed),
        Some("open") => task_open_args::open(&parsed),
        Some("take") => task_args::take(&parsed),
        Some("park") => task_args::park(&parsed),
        Some("note") => task_args::note(&parsed),
        Some("close") => task_close_args::close(&parsed),
        Some("reopen") => task_args::reopen(&parsed),
        Some("edit") => task_edit_args::edit(&parsed),
        Some("describe") => describe_command(&parsed),
        Some("list") if parsed.flag("drawers") => task_list_args::drawers(&parsed),
        Some("list") if crate::list_saved::asked(&parsed) => crate::list_saved::parse(&parsed),
        Some("list") => task_list_args::list(&parsed),
        Some("stuck") => task_stuck_args::stuck(&parsed),
        Some("move") => task_move_args::mv(&parsed),
        Some("ladder") => task_args::ladder(&parsed),
        Some("session") => session_args::session(&parsed),
        Some("thing") => crate::thing::parse(&parsed),
        Some(other) => Err(Failure::usage(format!(
            "unknown command '{}'",
            escape_line(other)
        ))),
    }
}
