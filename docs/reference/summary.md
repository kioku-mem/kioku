# Commands at a glance

Every command in one table, with where the house and the caller come from and what each exit status means.

The house comes from `KIOKU_HOME`, or else from the first folder above the current one that has a `.kioku` folder.
The caller comes from `KIOKU_AGENT`. Messages are English and ASCII; what a person wrote is shown as written,
quoted, with control characters escaped.

| Command | What it does |
|---|---|
| `kioku admin init --owner <name>` | Opens a house in `KIOKU_HOME` or in the current folder. |
| `kioku admin agent add <name> [--kind agent\|worker] [--personal] [--drawer <id>]...` | Registers an agent. |
| `kioku admin agent list` | Lists the agents. |
| `kioku admin drawer add <id> --path <path> [--name <long name>]` | Adds a drawer for a folder of the house. |
| `kioku admin drawer alias <drawer> <alias>` | Gives a drawer another name. |
| `kioku admin drawer list` | Lists the drawers. |
| `kioku admin drawer name <drawer> <long name> [--alias <alias>]` | Gives a drawer its long name and, with `--alias`, one more alias. |
| `kioku admin drawer folder add\|remove <drawer> <path>`, `kioku admin drawer folder list [<drawer>]` | Gives a drawer folders besides its root, takes them away and lists them. |
| `kioku admin relocate <task> --to <drawer> [--yes]` | Moves a task, the tasks below it, and their memories and jots to another drawer; without `--yes` it only says what it would do. |
| `kioku admin relocate --undo <number> [--yes]`, `kioku admin relocate` | Undoes a relocation (a dry run without `--yes`), or lists the relocations. |
| `kioku admin thing merge <name> --into <name>` | Merges a thing into another one: its cables, mentions and aliases pass to the other, its name stays as an alias of the other, and it is marked as merged (see Merging and moving things). |
| `kioku admin thing move <name> --from <drawer> --to <drawer>` | Moves a thing to another drawer with all that is its own. |
| `kioku list --drawers` | Lists the drawers with their alive work of the first level. |
| `kioku describe [--drawer <id>] [<text>]` | Writes the description of a drawer, or shows it. A text of `-` is read from the input. |
| `kioku admin doctor` | Prints the settings of the connection and the result of the health checks. It always runs the quick check of the whole file (see The check of the whole file). |
| `kioku save [--drawer <id> \| --task <task>] [--new <ticket>] --kind <task\|lesson\|knowledge\|decision> [--origin engram:<number>] [--thing <name>[:<kind>]]... <title> <body>` | Saves a memory, loose or in a task, and says in a `names:` line the things of the map that its words name, which are not stored, and the ones `--thing` names, which are (see The map). A body of `-` is read from the standard input. Saving stops when a current memory of the drawer is alike, shows it whole and gives a ticket (see Tasks); `--new <ticket>` saves anyway. |
| `kioku show <number>` | Shows a memory, what it replaced or what replaced it, where it came from and what it is linked to. |
| `kioku supersede <number> [--merge <number>]... [--kind <kind>] --reason <why> [--] <title> <body>` | Replaces one or more memories with a new one, and says what the new one names, as `save` does. |
| `kioku adopt <number>` | Copies a current memory of another agent to the caller, once. |
| `kioku link <number> <number>` | Joins two current memories with "see also". |
| `kioku wire <number> [--thing <name>[:<kind>][@<drawer>]]... [--alias "<other name> = <thing>"]... [--cable "<from> \| <cable kind> \| <to> \| <state> \| <phrase>[ \| <second phrase>]"]... [--retire "<from> \| <cable kind> \| <to>[ \| <phrase>[ \| <second phrase>]]"]... [--here] [--new]` | Says what a memory talks about: the things it names (made when they do not exist), the other names it gives them, the cables that join them, the cables it no longer holds, and the mention of each thing. It stops, with status 4 and nothing written, when a thing it would make looks like one that exists; `--new` makes it anyway. Without a number it shows how to write all that, with the lists of cable kinds, states and thing kinds. See The map. |
| `kioku thing <name>[:<kind>] [--drawer <id> \| --all] [--all-cables]` | Shows a thing with its kind, its drawer, its aliases, its cables (every live line up to 300, and the retired ones only counted; `--all-cables` shows all of them) and the memories that talk about it. It only reads. See Seeing a thing. |
| `kioku history <number>` | Lists the replacements around a memory, with who, when and why. |
| `kioku pin <number> <paper>` | Says in which paper the rule of a memory lives. Pinning it again changes the paper. |
| `kioku search [--drawer <id> \| --all \| --task <task>] [--limit <n>] [--] <words>...` | Searches the memories by words, in the whole house with the drawer of the folder weighing more: the things of the map the words name with their cables, the memories whole, what each one names and the memories the map connects, and apart from them the unverified jots and the tasks that match. |
| `kioku jot [--drawer <id> \| --task <task>] [--] <text>` | Leaves a jot: a note that is not a memory. A text of `-` is read from the input. |
| `kioku health` | Says in one line whether the memory works. |
| `kioku brief [--drawer <id> \| --all]` | Opens a drawer in a few lines: the health, which drawer it is, what is active, parked and open, the areas, what waits for the owner and the owner's last oks, the quiet tasks, what to decide and what changed, and the last commits of its repository. |
| `kioku open [--drawer <id>] [--parent <task>] [--for owner] [--debt] [--new] [--name <name>] [--description <text>] [--done-when <text>] [--decision <memory>] [--after <task>]... [--why <why>] [--] <title>` | Opens a task (with `--for owner`, a task that waits for the owner of the house), with a short name of at most 32 letters and a description of at most 600 letters when it has them, and the tasks it goes after. `--why` is required unless `--decision` gives the memory the task comes from: then the reason is its title. |
| `kioku take <task> [--relay]` | Takes a task: it is active and the caller holds it. Shows its note, its decisions and its newest memories. `--relay` takes over a task that another live session of the caller holds. |
| `kioku park <task> --note <note>` | Parks the task the caller holds, with the note that says where it stands. |
| `kioku note <task> <text>` | Leaves a signed note on a task, also on the task of another agent. |
| `kioku close <task> --done --proof <proof> --reason <why> [--ok <phrase>] [--also <step>]... [--keep <step>]... [--keep-all]` | Closes a task as done, or with `--abandoned` and no proof. A task that waits for the owner is closed with `--ok <phrase>` instead of a proof. When an older live step of its work is named by what the task keeps, or talks about the same as the task, it stops once (exit 4) and asks. |
| `kioku reopen <task> --reason <why>` | Reopens a closed task. |
| `kioku edit <task> [--title <title>] [--why <why>] [--description <text>] [--name <name> \| --no-name] [--done-when <text>] [--decision <memory> \| --no-decision] [--after <task>]... [--drop-after <task>]... [--ok <phrase>] --reason <why>` | Changes only the fields given, with the reason; the history keeps the text from before. `--after` puts an order and `--drop-after` takes one away. |
| `kioku stuck <task> --missing <text> [--ok <phrase>]`, `kioku stuck <task> --clear [--ok <phrase>]` | Marks a task with what it lacks to go on, or takes the mark away. |
| `kioku edit <task> --for <agent>\|owner --reason <why> [--ok <phrase>]` | Hands the task over to another agent without closing it: it comes parked for the receiver, with a note that says whose it was and why. `--for owner` gives it to the owner of the house and `--ok` is the phrase that gives it or takes it. |
| `kioku move <task> --to <parent> --reason <why> [--ok <phrase>]` | Hangs the task, with its children, memories and notes, under another parent, also of another drawer. |
| `kioku dispute <number> --against <number> [--why <text>]` | Puts two current memories that say different things to the owner of the house, as one task that waits for him. |
| `kioku open [--drawer <id>] [--why <why>] --idea <text>` | Writes down an idea in passing: it is born parked with the note `idea`, held by who wrote it. |
| `kioku open --area "<title>" --name <name> --why <why> [--drawer <id>] [--description <text>] [--new]` | Opens an area: a topic of a drawer, at the first level, with its short name, held by nobody. It goes with no other option that makes a task something else. |
| `kioku edit <task> --area [--name <name>] --reason <why>` | Makes an area of a task: it rises to the first level with what hangs from it, comes back open with nobody holding it, and the answer says which parent it left. |
| `kioku list [--open\|--active\|--parked\|--closed] [--by <agent>] [--drawer <id>\|--all] [--limit <n>] [--old-decision] [--parents]` | Lists the live tasks of a drawer; `--old-decision` keeps those that come from a memory that no longer counts; `--parents` adds `child of <id>` to the line of each task that has a parent. |
| `kioku list --ready [--drawer <id>\|--all] [--limit <n>] [--old-decision] [--parents]` | Lists the open tasks of work that wait for nothing. |
| `kioku list --for-owner\|--no-live-children\|--stale-decision [--drawer <id>\|--all] [--limit <n>] [--parents]` | Lists what the brief counts in one of its sections: the alive tasks that wait for the owner, the alive tasks whose parts are all closed, or the alive tasks that come from a memory that was replaced, copied by another agent or archived. Each goes alone. |
| `kioku list --ideas [--open\|--active\|--parked\|--closed] [--by <agent>] [--drawer <id>\|--all] [--limit <n>] [--parents]` | Lists the ideas, and only the ideas, with the same filters. |
| `kioku list --today [--drawer <id>\|--all] [--limit <n>] [--parents]` | Lists the tasks touched today, with their state and the closed ones last. |
| `kioku list --saved [--since <YYYY-MM-DD>] [--drawer <id>\|--all] [--limit <n>]` | Lists memories, not tasks: the current ones, the newest first by the day they were saved. |
| `kioku list --areas [--closed] [--drawer <id>\|--all]` | Lists the alive areas of a drawer, or the closed ones, each with its short name, its memories and the tasks under it that are held, ready or waiting. |
| `kioku idle [--days <n>] [--no-mark] [--drawer <id>\|--all] [--limit <n>]` | Lists the live tasks that did not move for more than `n` days (14 by default) and asks once about each one that it shows. |
| `kioku duplicates [--tasks] [--by words] [--drawer <id>\|--all] [--limit <n>]` | Lists the pairs of current memories of a drawer that say the same, or with `--tasks` the pairs of live tasks whose titles are alike, and says how to put them right. It only reads. |
| `kioku review [--drawer <id>\|--all] [--limit <n>]` | Lists what does not fit in the memory of a drawer: memories that say the same, typos, ids and numbers that are cited and do not exist, and pinned memories whose paper does not cite them. It only reads. |
| `kioku show <task> [--all]`, `kioku history <task>` | Say what a task is now, with its children, memories and jots, and everything that happened to it. |
| `kioku ladder [<task>]` | Shows where the session goes: the work of the task with its why, the steps next to it with their state, the mark of where you are and the decisions of that line. It only reads. |
| `kioku session show` | Shows the notes of the session: its agreements, its pending items and its rung. |
| `kioku session agree <key> <text>` | Notes an agreement of the session; the same key replaces the line. |
| `kioku session pending <key> <text> [--from <who>]` | Notes something that is left to review; `--from` says who it comes from. |
| `kioku session drop <key>` | Takes one line out of the notes. |
| `kioku session close` | Ends the session: its notes go to the archive and its tasks are free to be taken. Before that it lists what the session leaves open, each with the command that settles it, and stops with 4 while something is. |
| `kioku admin search tokenizer [unicode61\|trigram]` | Says or changes how the search index cuts text into pieces. |
| `kioku admin language [spanish\|english\|none]` | Says or changes the language of the house, which decides what a word is when two texts are compared (see Tasks). |
| `kioku admin common [<area> (--folder <path>\|--drawer <drawer>) [--remove]]` | Marks an area as common to the drawers under a folder, or to one drawer; with `--remove` takes that mark away; with no arguments lists the marked areas (see Common areas). |
| `kioku common [--drawer <id>]` | Says which areas are common to a drawer, each with its memories (see Common areas). |
| `kioku hook <platform> <event>` | What a platform starts by itself at a moment of a session, answered with what the commands of a person say: `kioku hook claude-code session-start`, which puts the opening in the head of the model, `session-start-compact`, which gives back the ladder and the notes of the session after a compact, `session-end`, which files the notes away, `stop`, which at the close of a turn asks once whether the work done moved the ladder, and `user-prompt-submit` and `post-tool-batch`, which warn once for each session that little room is left before the context compacts. It reads the input of the process and only works from the executable (see Hooks). |
| `kioku hook antigravity session-start`, `pre-invocation`, `pre-tool-use` | What Antigravity starts by itself: at the start of a chat the drawers, what the caller carries and the opening of the drawer of the folder; before a call to the model, after the chat was summarized, the same with the notes of the session, and on the first call of a turn one line about what is not saved; before a terminal command, who calls and the house put in front of a line that holds an order of Kioku, the session of the chat put into an order of the session and a veto of an order that the shell would change. See Hooks, the platform `antigravity`. |
| `kioku hook opencode session-start` | What the plugin of OpenCode starts once for each session: the opening of the folder of its input, in `additionalContext`. See Hooks, the platform `opencode`. |
| `kioku admin hookup <platform> --agent <name>` | Shows, without writing any file, what to put in the settings of `claude-code`, `antigravity` or `opencode` so that the platform starts the hooks and the program for assistants as that agent. See Hookup. |
| `kioku admin detect` | Says, without writing anything, which of Claude Code, Antigravity and OpenCode are on the machine, each as `found`, `config-only` or `absent`, with the path that is the evidence, and in `note:` lines another memory that their settings already have. See Detect. |
| `kioku admin install [--agent <name>] [--only <platforms>] [--home <folder> --owner <name>] [--claude-dir <folder>] [--package <folder> [--answer <id>=<value>]...] [--adopt] [--yes]` | Shows, without writing any file and without starting any tool, what the installer would write in each platform that is on the machine: one verdict for each file and one line for each command. With `--yes` it writes it, after a copy of each file it changes, and all or nothing. `--package` adds the files and settings of a package, `--answer` answers its questions, and the checks of the package run after the write. See Install. |
| `kioku help [<command>]` | Prints the usage of a command, with every form of its command line and all its options, or with no command the list of the commands. For a command of `admin` it takes the words of the form: `kioku help admin install`. A word that is not a command is refused as an unknown command, with status 2. |

Exit statuses: 0 done, 1 refused with its cause, 2 the command is badly written, 3 there is no house or the
database does not answer, 4 a command stopped to ask before it wrote anything: `kioku close` and `kioku save --task` (its answer is on the standard output), 5 `kioku admin install --package --yes` wrote everything and a check of the package failed. `kioku admin` commands run without `KIOKU_AGENT` or as the owner. A query that runs
past 30 seconds is stopped and refused with status 1; the message says not to retry and to tell the owner.

In every command `--` ends the options: what comes after it is text, even when it starts with a dash.

`--help` anywhere on the line before a `--`, as in `kioku save --help`, does what `kioku help` does for the command that
the line starts with: it prints its usage and exits with status 0. It needs no house and no caller, and it runs nothing
else: `kioku save --kind lesson --help "A title" "A body"` saves nothing. The short `-h` is not an option and is refused
as any unknown option is.
