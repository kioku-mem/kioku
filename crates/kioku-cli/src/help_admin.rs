//! What `kioku help` and `--help` say about the commands of `kioku admin`.

use crate::help_table::{Entry, entry};

/// The word that names the whole group; its usage is the first line of each form below.
pub(crate) const GROUP: &str = "admin";

/// `kioku admin` and each of its forms.
pub(crate) const ADMIN: &[Entry] = &[
    entry(
        GROUP,
        "The commands of the owner of the house: its agents, drawers, things, language and the installer.",
        &[],
    ),
    entry(
        "admin init",
        "Opens a house in KIOKU_HOME or in the current folder.",
        &["admin init --owner <name>"],
    ),
    entry(
        "admin doctor",
        "Prints the settings of the connection and the result of the health checks.",
        &["admin doctor"],
    ),
    entry(
        "admin agent add",
        "Registers an agent.",
        &["admin agent add <name> [--kind agent|worker] [--personal] [--drawer <id>]..."],
    ),
    entry(
        "admin agent allow",
        "Allows an existing agent in the personal drawer.",
        &["admin agent allow <name> --personal"],
    ),
    entry(
        "admin agent revoke",
        "Revokes an agent's permission in the personal drawer.",
        &["admin agent revoke <name> --personal"],
    ),
    entry(
        "admin agent list",
        "Lists the agents.",
        &["admin agent list"],
    ),
    entry(
        "admin drawer add",
        "Adds a drawer for a folder of the house.",
        &["admin drawer add <id> --path <path> [--name <long name>]"],
    ),
    entry(
        "admin drawer alias",
        "Gives a drawer another name.",
        &["admin drawer alias <drawer> <alias>"],
    ),
    entry(
        "admin drawer list",
        "Lists the drawers.",
        &["admin drawer list"],
    ),
    entry(
        "admin drawer name",
        "Gives a drawer its long name and, with --alias, one more alias.",
        &["admin drawer name <drawer> <long name> [--alias <alias>]"],
    ),
    entry(
        "admin drawer folder",
        "Gives a drawer folders besides its root, takes them away and lists them.",
        &[
            "admin drawer folder add|remove <drawer> <path>",
            "admin drawer folder list [<drawer>]",
        ],
    ),
    entry(
        "admin relocate",
        "Moves a task, the tasks below it and their memories to another drawer; without --yes it only says what it would do. With no words it lists the relocations.",
        &["admin relocate [<task> --to <drawer> [--yes] | --undo <number> [--yes]]"],
    ),
    entry(
        "admin archive-closed",
        "Archives the memories of kind task that the closed tasks left and discards their pending jots; without --apply it only says how many there are in each drawer.",
        &["admin archive-closed [--apply]"],
    ),
    entry(
        "admin thing merge",
        "Merges a thing into another one: its cables, mentions and aliases pass to the other.",
        &["admin thing merge <name> --into <name>"],
    ),
    entry(
        "admin thing move",
        "Moves a thing to another drawer with all that is its own.",
        &["admin thing move <name> --from <drawer> --to <drawer>"],
    ),
    entry(
        "admin search tokenizer",
        "Says or changes how the search index cuts text into pieces.",
        &["admin search tokenizer [unicode61|trigram]"],
    ),
    entry(
        "admin language",
        "Says or changes the language of the house, which decides what a word is when two texts are compared.",
        &["admin language [<language>]"],
    ),
    entry(
        "admin common",
        "Marks an area as common to the drawers under a folder or to one drawer; with no words it lists the marked areas.",
        &["admin common [<area> (--folder <path> | --drawer <id>) [--remove]]"],
    ),
    entry(
        "admin detect",
        "Says which of the AI tools Kioku knows are on the machine, and whether their settings already have another memory. It writes nothing.",
        &["admin detect"],
    ),
    entry(
        "admin hookup",
        "Shows what to put in the settings of a platform so that it starts the hooks and the program for assistants. It writes nothing. On Windows the owner and the permissions of the program and of its folders are not checked: the program has to be under the folder of the user (USERPROFILE) or under Program Files.",
        &["admin hookup <platform> --agent <name>"],
    ),
    entry(
        "admin install",
        "Shows what the installer would write in each platform on the machine; with --yes it writes it, after a copy of each file, all or nothing. On Windows the program has to be under USERPROFILE or under Program Files, as for admin hookup, and the owner of the folders it writes in is not checked.",
        &[
            "admin install [--mode simple|multi] [--agent <name>] [--agent-for <platform>=<name>]... [--only <platforms>] [--owner <name>] [--home <folder>] [--claude-dir <folder>] [--package <folder> [--answer <id>=<value>]...] [--adopt] [--yes]",
        ],
    ),
    entry(
        "admin uninstall",
        "Shows what the installer would take away; with --yes it takes away the entries it put and that are still as it wrote them.",
        &["admin uninstall [--only <platforms>] [--yes]"],
    ),
    entry(
        "admin sync",
        "Shows what the installer would write again because the program or the house moved; with --yes it writes it.",
        &["admin sync [--only <platforms>] [--yes]"],
    ),
];
