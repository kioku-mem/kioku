//! What `kioku help` and `--help` say about the commands of tasks, of the lists of work, of the session and of the hooks.

use crate::help_table::{Entry, entry};

/// The commands that open, hold, change and list tasks, and the ones of the session and of the hooks.
pub(crate) const TASKS: &[Entry] = &[
    entry(
        "open",
        "Opens a task, an idea or an area. --why is required unless --decision gives the memory the task comes from.",
        &[
            "open [--drawer <id>] [--parent <task>] [--debt] [--new] [--name <name>] [--description <text>] [--done-when <text>] [--decision <memory>] [--after <task>]... [--for owner] --why <why> [--] <title>",
            "open [--drawer <id>] [--why <why>] --idea <text>",
            "open --area \"<title>\" --name <name> --why <why> [--drawer <id>] [--description <text>] [--new]",
        ],
    ),
    entry(
        "take",
        "Takes a task: it is active and the caller holds it. --relay takes over a task that another live session of the caller holds.",
        &["take <task> [--relay]"],
    ),
    entry(
        "park",
        "Parks the task the caller holds, with the note that says where it stands.",
        &[
            "park <task> --note \"<where the task stands>\"",
            "park <task> \"<where the task stands>\"",
        ],
    ),
    entry(
        "note",
        "Leaves a signed note on a task, also on the task of another agent.",
        &["note <task> <text>"],
    ),
    entry(
        "close",
        "Closes a task as done, with its proof, or as abandoned. A task that waits for the owner is closed with --ok.",
        &[
            "close <task> --done --proof <proof> --reason <why> [--ok <phrase>] [--also <step>]... [--keep <step>]... [--keep-all]",
            "close <task> --abandoned --reason <why> [--close-children | --children-to <task>] [--ok <phrase>]",
        ],
    ),
    entry(
        "reopen",
        "Reopens a closed task.",
        &["reopen <task> --reason <why>"],
    ),
    entry(
        "edit",
        "Changes only the fields given, with the reason; makes an area of a task; hands a task over to another agent or to the owner.",
        &[
            "edit <task> [--title <title>] [--why <why>] [--description <text>] [--name <name> | --no-name] [--done-when <text>] [--decision <memory> | --no-decision] [--after <task>]... [--drop-after <task>]... --reason <why> [--ok <phrase>]",
            "edit <task> --area [--name <name>] --reason <why>",
            "edit <task> --for <agent> | owner --reason <why> [--ok <phrase>]",
        ],
    ),
    entry(
        "stuck",
        "Marks a task with what it lacks to go on, or takes the mark away.",
        &[
            "stuck <task> --missing <what the task lacks> [--ok <phrase>]",
            "stuck <task> --clear [--ok <phrase>]",
        ],
    ),
    entry(
        "move",
        "Hangs a task, with its children, memories and notes, under another parent.",
        &["move <task> --to <parent task> --reason <why> [--ok <phrase>]"],
    ),
    entry(
        "ladder",
        "Shows where the session goes: the work of the task, the steps next to it and the decisions of that line. It writes nothing.",
        &["ladder [<task>]"],
    ),
    entry(
        "list",
        "Lists tasks (one filter group at a time), the drawers, the areas or the saved memories.",
        &[
            "list [--open | --active | --parked | --closed | --ready] [--ideas] [--today] [--for-owner] [--no-live-children] [--stale-decision] [--old-decision] [--by <agent>] [--drawer <id> | --all] [--limit <n>] [--parents]",
            "list --areas [--closed] [--drawer <id> | --all]",
            "list --drawers",
            "list --saved [--since <YYYY-MM-DD>] [--drawer <id> | --all] [--limit <n>]",
        ],
    ),
    entry(
        "idle",
        "Lists the live tasks that did not move for more than n days (14 by default) and asks once about each one it shows.",
        &["idle [--days <n>] [--no-mark] [--drawer <id> | --all] [--limit <n>]"],
    ),
    entry(
        "duplicates",
        "Lists the pairs of current memories that say the same, or with --tasks the pairs of live tasks whose titles are alike. It writes nothing.",
        &["duplicates [--tasks] [--by words] [--drawer <id> | --all] [--limit <n>]"],
    ),
    entry(
        "review",
        "Lists what does not fit in the memory of a drawer: alike memories, typos, cited numbers that do not exist. It writes nothing.",
        &["review [--drawer <id> | --all] [--limit <n>]"],
    ),
    entry(
        "session",
        "Keeps the notes of the session: its agreements and what is left to review. close archives them and frees the tasks of the session.",
        &[
            "session show",
            "session agree <key> <text>",
            "session pending <key> <text> [--from <who>]",
            "session drop <key>",
            "session close",
        ],
    ),
    entry(
        "hook",
        "What a platform starts by itself at a moment of a session. It reads the input of the process.",
        &["hook <platform> <event> [--agent <name>] [--home <folder>]"],
    ),
];
