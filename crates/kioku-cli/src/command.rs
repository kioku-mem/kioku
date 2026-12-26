//! What the person asked for: the commands that the command line can say.

use crate::admin_install::Request;
use crate::admin_relocate::Relocation;
use crate::admin_thing::ThingOrder;
use crate::nodes_args::NodesCommand;
use crate::session_args::SessionCommand;
use crate::task_args::TaskCommand;
use kioku_core::{AgentKind, AliasSpec, CableSpec, RetireSpec, ThingRef};

/// What the person asked for.
#[derive(Debug, Eq, PartialEq)]
pub enum Command {
    /// Print the version.
    Version,
    /// Print the usage of a command, or the list of commands when no word is given.
    Help { words: Vec<String> },
    /// Open a new house.
    Init { owner: String },
    /// Register an agent.
    AgentAdd {
        name: String,
        kind: AgentKind,
        personal: bool,
        drawers: Vec<String>,
    },
    /// Allow or revoke an existing agent's permission in the personal drawer.
    AgentPersonal { name: String, allowed: bool },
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
    /// Archive what the closed tasks left behind, or say what would be archived.
    ArchiveClosed { apply: bool },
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
        ticket: Option<String>,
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
        task: Option<String>,
        limit: usize,
        archived: bool,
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
    Hook {
        platform: String,
        event: String,
        given: crate::session::Given,
    },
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
    /// Put Kioku in every tool on the computer with nothing asked, say what it put, or take it out.
    Setup(crate::setup_args::Way),
    /// Cross the memory with the other nodes.
    Nodes(NodesCommand),
    /// Import memories from another store; dry run unless --yes is passed.
    Import(crate::import::Request),
    /// Show a thing with its aliases, its cables and the memories that talk about it.
    Thing {
        name: kioku_core::ThingName,
        drawer: Option<String>,
        all: bool,
        all_cables: bool,
    },
}
