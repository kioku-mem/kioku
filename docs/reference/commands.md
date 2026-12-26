# Commands

Every command of `kioku`, with each form of its command line and all its options. `kioku help <command>` says the same
in the terminal.

This page is written from the program and a test compares the two. Do not edit it: change the command, then run
`KIOKU_WRITE_REFERENCE=1 cargo test -p kioku-cli help_page`.

## Setting Kioku up

### `setup`

Puts Kioku in every AI tool on the computer, with nothing asked: the memory in the home folder, the user of the system as its owner and one agent, assistant, in every tool; it turns off the memory of each tool that has one in a file, and says what it did in plain words. --list says where the memory is and each setting that changed, with its copy, or before setup the settings it would change; --undo takes Kioku out of every tool and keeps the memory; --other shows the lines to paste in a tool that Kioku does not know.

```text
kioku setup
kioku setup --list
kioku setup --undo
kioku setup --other
```

## Memories, the map and the search

### `brief`

Opens a drawer: its health, what is alive in it, what waits for the owner and what changed.

```text
kioku brief [--drawer <id> | --all]
```

### `search`

Searches the memories by words, from the drawer of the folder to the rest; shows the jots and the tasks that match apart. --archived also looks in the memories that were put away.

```text
kioku search [--drawer <id> | --all | --task <task>] [--archived] [--limit <n>] [--] <words>...
```

### `show`

Shows a memory whole, or a task with its children, memories and notes; --all adds the memories of a task that no longer count.

```text
kioku show <number>
kioku show <task> [--all]
```

### `thing`

Shows a thing of the map with its kind, aliases, cables and the memories that talk about it. It writes nothing.

```text
kioku thing <name>[:<kind>] [--drawer <id> | --all] [--all-cables]
```

### `wire`

Says what a memory talks about: its things, their other names and the cables that join them. Without a number it lists the cable kinds, the states and the thing kinds.

```text
kioku wire <number> [--thing <name>[:<kind>][@<drawer>]]... [--cable "<from> | <cable kind> | <to> | <state> | <phrase>[ | <second phrase>]"]... [--retire "<from> | <cable kind> | <to>[ | <phrase>[ | <second phrase>]]"]... [--alias "<other name> = <thing>"]... [--here] [--new]
```

### `save`

Saves a memory, loose or in a task. A body of - is read from the standard input. Saving stops (status 4) when a current memory is alike, shows it and gives a ticket in its last line; the same command with --new \<ticket\> saves anyway.

```text
kioku save [--drawer <id> | --task <task>] [--new <ticket>] --kind <task|lesson|knowledge|decision> [--origin <source>] [--thing <name>[:<kind>]]... [--] <title> <body>
```

### `supersede`

Replaces one or more memories with a new one, and says why.

```text
kioku supersede <number> [--merge <number>]... [--kind <kind>] --reason <why> [--] <title> <body>
```

### `adopt`

Copies a current memory of another agent to the caller, once.

```text
kioku adopt <number>
```

### `link`

Joins two current memories with "see also".

```text
kioku link <number> <number>
```

### `history`

Lists the replacements around a memory, or everything that happened to a task.

```text
kioku history <number>
kioku history <task>
```

### `pin`

Says in which paper the rule of a memory lives.

```text
kioku pin <number> <paper>
```

### `dispute`

Puts two current memories that say different things to the owner of the house.

```text
kioku dispute <number> --against <number> [--why <text>]
```

### `jot`

Leaves a jot: a note that is not a memory. A text of - is read from the standard input.

```text
kioku jot [--drawer <id> | --task <task>] [--] <text>
```

### `health`

Says in one line whether the memory works.

```text
kioku health
```

### `describe`

Writes the description of a drawer, or shows it. A text of - is read from the standard input.

```text
kioku describe [--drawer <id>] [<text>]
```

### `common`

Says which areas are common to a drawer, each with its memories.

```text
kioku common [--drawer <id>]
```

### `import`

Imports current memories from an export file; runs as a dry run until --yes is passed. Superseded, deleted, and summary records are skipped. Projects without a Kioku drawer are listed with the command to create each drawer; pass --to-home or --drawer \<id\> to route them instead.

```text
kioku import <file> [--from <engram|claude-mem|mcp-memory|kioku>] [--drawer <id> | --to-home] [--max-records <n>] [--yes]
```

### `sync`

Crosses the memory with the other machines of its owner, with no server between them. peer crosses both ways with one of them in one command, by ssh or by the command of --transport, which is called as ssh is: with the remote and one line to run there; --program is how kioku is called there. export writes a package of what this machine learned after a cursor, and import brings one whole or not at all, from a file or from the standard input. status lists the machines, up to where each one has received, and the disputes: what two of them changed apart, with both sides. settle closes a dispute leaving it as it is here, and new-node gives an id of its own to a house that began as a copy of another one.

```text
kioku sync status
kioku sync export [--since <cursor>] [--out <path>]
kioku sync import [--in <path>]
kioku sync peer <remote> [--transport <command>] [--program <command>]
kioku sync settle <dispute>
kioku sync new-node
```

## Tasks, the session and the hooks

### `open`

Opens a task, an idea or an area. --why is required unless --decision gives the memory the task comes from.

```text
kioku open [--drawer <id>] [--parent <task>] [--debt] [--new] [--name <name>] [--description <text>] [--done-when <text>] [--decision <memory>] [--after <task>]... [--for owner] --why <why> [--] <title>
kioku open [--drawer <id>] [--why <why>] --idea <text>
kioku open --area "<title>" --name <name> --why <why> [--drawer <id>] [--description <text>] [--new]
```

### `take`

Takes a task: it is active and the caller holds it. --relay takes over a task that another live session of the caller holds.

```text
kioku take <task> [--relay]
```

### `park`

Parks the task the caller holds, with the note that says where it stands.

```text
kioku park <task> --note "<where the task stands>"
kioku park <task> "<where the task stands>"
```

### `note`

Leaves a signed note on a task, also on the task of another agent.

```text
kioku note <task> <text>
```

### `close`

Closes a task as done, with its proof, or as abandoned. A task that waits for the owner is closed with --ok.

```text
kioku close <task> --done --proof <proof> --reason <why> [--ok <phrase>] [--also <step>]... [--keep <step>]... [--keep-all]
kioku close <task> --abandoned --reason <why> [--close-children | --children-to <task>] [--ok <phrase>]
```

### `reopen`

Reopens a closed task.

```text
kioku reopen <task> --reason <why>
```

### `edit`

Changes only the fields given, with the reason; makes an area of a task; hands a task over to another agent or to the owner.

```text
kioku edit <task> [--title <title>] [--why <why>] [--description <text>] [--name <name> | --no-name] [--done-when <text>] [--decision <memory> | --no-decision] [--after <task>]... [--drop-after <task>]... --reason <why> [--ok <phrase>]
kioku edit <task> --area [--name <name>] --reason <why>
kioku edit <task> --for <agent> | owner --reason <why> [--ok <phrase>]
```

### `stuck`

Marks a task with what it lacks to go on, or takes the mark away.

```text
kioku stuck <task> --missing <what the task lacks> [--ok <phrase>]
kioku stuck <task> --clear [--ok <phrase>]
```

### `move`

Hangs a task, with its children, memories and notes, under another parent.

```text
kioku move <task> --to <parent task> --reason <why> [--ok <phrase>]
```

### `ladder`

Shows where the session goes: the work of the task, the steps next to it and the decisions of that line. It writes nothing.

```text
kioku ladder [<task>]
```

### `list`

Lists tasks (one filter group at a time), the drawers, the areas or the saved memories.

```text
kioku list [--open | --active | --parked | --closed | --ready] [--ideas] [--today] [--for-owner] [--no-live-children] [--stale-decision] [--old-decision] [--by <agent>] [--drawer <id> | --all] [--limit <n>] [--parents]
kioku list --areas [--closed] [--drawer <id> | --all]
kioku list --drawers
kioku list --saved [--since <YYYY-MM-DD>] [--drawer <id> | --all] [--limit <n>]
```

### `idle`

Lists the live tasks that did not move for more than n days (14 by default) and asks once about each one it shows.

```text
kioku idle [--days <n>] [--no-mark] [--drawer <id> | --all] [--limit <n>]
```

### `duplicates`

Lists the pairs of current memories that say the same, or with --tasks the pairs of live tasks whose titles are alike. It writes nothing.

```text
kioku duplicates [--tasks] [--by words] [--drawer <id> | --all] [--limit <n>]
```

### `review`

Lists what does not fit in the memory of a drawer: alike memories, typos, cited numbers that do not exist. It writes nothing.

```text
kioku review [--drawer <id> | --all] [--limit <n>]
```

### `session`

Keeps the notes of the session: its agreements and what is left to review. close archives them and frees the tasks of the session.

```text
kioku session show
kioku session agree <key> <text>
kioku session pending <key> <text> [--from <who>]
kioku session drop <key>
kioku session close
```

### `hook`

What a platform starts by itself at a moment of a session. It reads the input of the process.

```text
kioku hook <platform> <event> [--agent <name>] [--home <folder>]
```

## The owner of the house

The commands of the owner of the house: its agents, drawers, things, language and the installer.

### `admin init`

Opens a house in KIOKU\_HOME or in the current folder.

```text
kioku admin init --owner <name>
```

### `admin doctor`

Prints the settings of the connection and the result of the health checks.

```text
kioku admin doctor
```

### `admin agent add`

Registers an agent.

```text
kioku admin agent add <name> [--kind agent|worker] [--personal] [--drawer <id>]...
```

### `admin agent allow`

Allows an existing agent in the personal drawer.

```text
kioku admin agent allow <name> --personal
```

### `admin agent revoke`

Revokes an agent's permission in the personal drawer.

```text
kioku admin agent revoke <name> --personal
```

### `admin agent list`

Lists the agents.

```text
kioku admin agent list
```

### `admin drawer add`

Adds a drawer for a folder of the house.

```text
kioku admin drawer add <id> --path <path> [--name <long name>]
```

### `admin drawer alias`

Gives a drawer another name.

```text
kioku admin drawer alias <drawer> <alias>
```

### `admin drawer list`

Lists the drawers.

```text
kioku admin drawer list
```

### `admin drawer name`

Gives a drawer its long name and, with --alias, one more alias.

```text
kioku admin drawer name <drawer> <long name> [--alias <alias>]
```

### `admin drawer folder`

Gives a drawer folders besides its root, takes them away and lists them.

```text
kioku admin drawer folder add|remove <drawer> <path>
kioku admin drawer folder list [<drawer>]
```

### `admin relocate`

Moves a task, the tasks below it and their memories to another drawer; without --yes it only says what it would do. With no words it lists the relocations.

```text
kioku admin relocate [<task> --to <drawer> [--yes] | --undo <number> [--yes]]
```

### `admin archive-closed`

Archives the memories of kind task that the closed tasks left and discards their pending jots; without --apply it only says how many there are in each drawer.

```text
kioku admin archive-closed [--apply]
```

### `admin thing merge`

Merges a thing into another one: its cables, mentions and aliases pass to the other.

```text
kioku admin thing merge <name> --into <name>
```

### `admin thing move`

Moves a thing to another drawer with all that is its own.

```text
kioku admin thing move <name> --from <drawer> --to <drawer>
```

### `admin search tokenizer`

Says or changes how the search index cuts text into pieces.

```text
kioku admin search tokenizer [unicode61|trigram]
```

### `admin language`

Says or changes the language of the house, which decides what a word is when two texts are compared.

```text
kioku admin language [<language>]
```

### `admin common`

Marks an area as common to the drawers under a folder or to one drawer; with no words it lists the marked areas.

```text
kioku admin common [<area> (--folder <path> | --drawer <id>) [--remove]]
```

### `admin detect`

Says which of the AI tools Kioku knows are on the machine, and whether their settings already have another memory. It writes nothing.

```text
kioku admin detect
```

### `admin hookup`

Shows what to put in the settings of a platform so that it starts the hooks and the program for assistants. It writes nothing. On Windows the owner and the permissions of the program and of its folders are not checked: the program has to be under the folder of the user (USERPROFILE) or under Program Files.

```text
kioku admin hookup <platform> --agent <name>
```

### `admin install`

Shows what the installer would write in each platform on the machine; with --yes it writes it, after a copy of each file, all or nothing. On Windows the program has to be under USERPROFILE or under Program Files, as for admin hookup, and the owner of the folders it writes in is not checked.

```text
kioku admin install [--mode simple|multi] [--agent <name>] [--agent-for <platform>=<name>]... [--only <platforms>] [--owner <name>] [--home <folder>] [--claude-dir <folder>] [--package <folder> [--answer <id>=<value>]...] [--adopt] [--yes]
```

### `admin uninstall`

Shows what the installer would take away; with --yes it takes away the entries it put and that are still as it wrote them.

```text
kioku admin uninstall [--only <platforms>] [--yes]
```

### `admin sync`

Shows what the installer would write again because the program or the house moved; with --yes it writes it.

```text
kioku admin sync [--only <platforms>] [--yes]
```
