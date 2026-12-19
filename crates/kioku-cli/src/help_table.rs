//! What `kioku help` and `--help` say about the commands of memories, of the map and of the search: for each one, what it does
//! and every form of its command line with all its options.

/// One command, or one form of `admin`: the words that name it, what it does and its usage lines, each without the word
/// `kioku`. A usage line names every option the command takes.
pub(crate) struct Entry {
    /// The words that name the command, as typed: `save`, `admin install`.
    pub(crate) words: &'static str,
    /// What the command does; the list of the commands shows it up to its first stop.
    pub(crate) about: &'static str,
    /// The forms of the command line, the first one the main one.
    pub(crate) usage: &'static [&'static str],
}

/// An entry of a table.
pub(crate) const fn entry(
    words: &'static str,
    about: &'static str,
    usage: &'static [&'static str],
) -> Entry {
    Entry {
        words,
        about,
        usage,
    }
}

/// The command that puts Kioku in the tools of the computer.
pub(crate) const SETUP: &[Entry] = &[entry(
    "setup",
    "Puts Kioku in every AI tool on the computer, with nothing asked: the memory in the home folder, the user of the system as its owner and one agent, assistant, in every tool; it turns off the memory of each tool that has one in a file, and says what it did in plain words. --list says where the memory is and each setting that changed, with its copy, or before setup the settings it would change; --undo takes Kioku out of every tool and keeps the memory; --other shows the lines to paste in a tool that Kioku does not know.",
    &["setup", "setup --list", "setup --undo", "setup --other"],
)];

/// The commands that read and write memories and the map.
pub(crate) const MEMORY: &[Entry] = &[
    entry(
        "brief",
        "Opens a drawer: its health, what is alive in it, what waits for the owner and what changed.",
        &["brief [--drawer <id> | --all]"],
    ),
    entry(
        "search",
        "Searches the memories by words, from the drawer of the folder to the rest; shows the jots and the tasks that match apart.",
        &["search [--drawer <id> | --all | --task <task>] [--limit <n>] [--] <words>..."],
    ),
    entry(
        "show",
        "Shows a memory whole, or a task with its children, memories and notes; --all adds the memories of a task that no longer count.",
        &["show <number>", "show <task> [--all]"],
    ),
    entry(
        "thing",
        "Shows a thing of the map with its kind, aliases, cables and the memories that talk about it. It writes nothing.",
        &["thing <name>[:<kind>] [--drawer <id> | --all] [--all-cables]"],
    ),
    entry(
        "wire",
        "Says what a memory talks about: its things, their other names and the cables that join them. Without a number it lists the cable kinds, the states and the thing kinds.",
        &[
            "wire <number> [--thing <name>[:<kind>][@<drawer>]]... [--cable \"<from> | <cable kind> | <to> | <state> | <phrase>[ | <second phrase>]\"]... [--retire \"<from> | <cable kind> | <to>[ | <phrase>[ | <second phrase>]]\"]... [--alias \"<other name> = <thing>\"]... [--here] [--new]",
        ],
    ),
    entry(
        "save",
        "Saves a memory, loose or in a task. A body of - is read from the standard input. Saving stops (status 4) when a current memory is alike, shows it and gives a ticket in its last line; the same command with --new <ticket> saves anyway.",
        &[
            "save [--drawer <id> | --task <task>] [--new <ticket>] --kind <task|lesson|knowledge|decision> [--origin <source>] [--thing <name>[:<kind>]]... [--] <title> <body>",
        ],
    ),
    entry(
        "supersede",
        "Replaces one or more memories with a new one, and says why.",
        &[
            "supersede <number> [--merge <number>]... [--kind <kind>] --reason <why> [--] <title> <body>",
        ],
    ),
    entry(
        "adopt",
        "Copies a current memory of another agent to the caller, once.",
        &["adopt <number>"],
    ),
    entry(
        "link",
        "Joins two current memories with \"see also\".",
        &["link <number> <number>"],
    ),
    entry(
        "history",
        "Lists the replacements around a memory, or everything that happened to a task.",
        &["history <number>", "history <task>"],
    ),
    entry(
        "pin",
        "Says in which paper the rule of a memory lives.",
        &["pin <number> <paper>"],
    ),
    entry(
        "dispute",
        "Puts two current memories that say different things to the owner of the house.",
        &["dispute <number> --against <number> [--why <text>]"],
    ),
    entry(
        "jot",
        "Leaves a jot: a note that is not a memory. A text of - is read from the standard input.",
        &["jot [--drawer <id> | --task <task>] [--] <text>"],
    ),
    entry(
        "health",
        "Says in one line whether the memory works.",
        &["health"],
    ),
    entry(
        "describe",
        "Writes the description of a drawer, or shows it. A text of - is read from the standard input.",
        &["describe [--drawer <id>] [<text>]"],
    ),
    entry(
        "common",
        "Says which areas are common to a drawer, each with its memories.",
        &["common [--drawer <id>]"],
    ),
    entry(
        "import",
        "Imports current memories from an export file; runs as a dry run until --yes is passed. Superseded, deleted, and summary records are skipped. Projects without a Kioku drawer are listed with the command to create each drawer; pass --to-home or --drawer <id> to route them instead.",
        &[
            "import <file> [--from <engram|claude-mem|mcp-memory|kioku>] [--drawer <id> | --to-home] [--max-records <n>] [--yes]",
        ],
    ),
];
