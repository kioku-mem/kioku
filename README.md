# Kioku

Kioku is a memory store for AI assistants, written in Rust on top of SQLite. A *house* is a folder that holds a
`.kioku` folder with one database file. Memories are saved into *drawers* by *agents*; one *owner* keeps the list of
agents and drawers.

This stage has the database and the first commands: open a house, register agents and drawers, save a loose
memory, show it, search the memories by words, replace, merge, adopt and link memories, leave jots, ask whether
the memory works, and run the cycle of a task: open it, take it, park it, leave notes, close it with its proof, reopen
it and list them. A memory is never edited or deleted: a new one replaces it and the old one stays, with who, when
and why. A task is never edited or deleted either: it changes only through its steps.

## Layout

| Path | What it is |
|---|---|
| `crates/kioku-core` | The library: the schema, the safe connection, agents, drawers, memories and the search index. |
| `crates/kioku-cli` | The `kioku` program: it reads the arguments, calls the library and prints. |
| `xtask` | The repository checks and the release build, written with the standard library only. |
| `.githooks` | Git hooks that call the checks before a commit is accepted. |

## Build and run

```
cargo build --release
./target/release/kioku --version
```

The stable Rust toolchain is required (see `rust-toolchain.toml`). SQLite is compiled into the executable.

`cargo xtask dist` builds the release executable that is handed out. It maps the folders of the build machine to
fixed names, so the executable carries no path of whoever built it. It is left in `release/kioku` of the build
folder (`target` unless `CARGO_TARGET_DIR` says otherwise).

## Commands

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
| `kioku admin doctor` | Prints the settings of the connection and the result of the health checks. |
| `kioku save [--drawer <id> \| --task <task>] --kind <task\|lesson\|knowledge\|decision> [--origin engram:<number>] <title> <body>` | Saves a memory, loose or in a task. A body of `-` is read from the standard input. |
| `kioku show <number>` | Shows a memory, what it replaced or what replaced it, where it came from and what it is linked to. |
| `kioku supersede <number> [--merge <number>]... [--kind <kind>] --reason <why> [--] <title> <body>` | Replaces one or more memories with a new one. |
| `kioku adopt <number>` | Copies a current memory of another agent to the caller, once. |
| `kioku link <number> <number>` | Joins two current memories with "see also". |
| `kioku history <number>` | Lists the replacements around a memory, with who, when and why. |
| `kioku search [--drawer <id> \| --all \| --task <task>] [--limit <n>] [--] <words>...` | Searches the memories by words, and shows the unverified jots and the tasks that match apart from them. |
| `kioku jot [--drawer <id> \| --task <task>] [--] <text>` | Leaves a jot: a note that is not a memory. A text of `-` is read from the input. |
| `kioku health` | Says in one line whether the memory works. |
| `kioku open [--drawer <id>] [--parent <task>] [--debt] [--new] --why <why> [--] <title>` | Opens a task. |
| `kioku take <task>` | Takes a task: it is active and the caller holds it. Shows its note, its decisions and its newest memories. |
| `kioku park <task> --note <note>` | Parks the task the caller holds, with the note that says where it stands. |
| `kioku note <task> <text>` | Leaves a signed note on a task, also on the task of another agent. |
| `kioku close <task> --done --proof <proof> --reason <why>` | Closes a task as done, or with `--abandoned` and no proof. |
| `kioku reopen <task> --reason <why>` | Reopens a closed task. |
| `kioku open [--drawer <id>] [--why <why>] --idea <text>` | Writes down an idea in passing: it is born parked with the note `idea`, held by who wrote it. |
| `kioku list [--open\|--active\|--parked\|--closed] [--by <agent>] [--drawer <id>\|--all] [--limit <n>]` | Lists the live tasks of a drawer. |
| `kioku list --ideas [--open\|--active\|--parked\|--closed] [--by <agent>] [--drawer <id>\|--all] [--limit <n>]` | Lists the ideas, and only the ideas, with the same filters. |
| `kioku list --today [--drawer <id>\|--all] [--limit <n>]` | Lists the tasks touched today, with their state and the closed ones last. |
| `kioku show <task> [--all]`, `kioku history <task>` | Say what a task is now, with its children, memories and jots, and everything that happened to it. |
| `kioku admin search tokenizer [unicode61\|trigram]` | Says or changes how the search index cuts text into pieces. |

Exit statuses: 0 done, 1 refused with its cause, 2 the command is badly written, 3 there is no house or the
database does not answer. `kioku admin` commands run without `KIOKU_AGENT` or as the owner. A query that runs
past 30 seconds is stopped and refused with status 1; the message says not to retry and to tell the owner.

In every command `--` ends the options: what comes after it is text, even when it starts with a dash.

### Replacing, adopting and linking

- `supersede` makes a new current memory in the drawer of the old one, with its type unless `--kind` says
  otherwise. The old memory is left whole and marked `superseded`, with who replaced it, when and why. The answer
  is one line: `saved #<new> | drawer <id> | loose | kind <type> | supersedes #<old>`. `--reason` is required.
- A memory that is already superseded is not replaced again: the answer names the memory that counts today, the
  one at the end of the chain. A number that does not exist points at `kioku search`.
- `--merge` puts several memories under one new memory. The same memory twice is badly written (exit 2); one that
  is already superseded is refused with the memory that counts today. Either all of the list is replaced or
  nothing is. The memories of a list must be in one drawer.
- The memory of another agent is never touched. Replacing or merging it first makes a copy for the caller, with
  the origin `adopted:<agent>#<number>`, and replaces the copy, in one transaction. A copy made before is reused:
  the copy of today is the one replaced. `adopt` makes the copy alone, once; it refuses what is the caller's own,
  what was adopted already and what is superseded, and says which memory counts.
- `link` has no direction and never repeats: joining two memories that are joined says so and adds nothing.
  Joining a memory to itself, to one that does not exist or to one that is superseded is refused.
- `save --origin engram:<1 to 18 digits>` keeps where a memory came from. Any other origin is refused and points at
  `kioku adopt`. An owner does not hold the same origin twice while it is current; another owner may, and a
  replaced memory frees its origin. `kioku search engram:<number>` as the whole search finds the memories with
  that origin in any drawer, replaced ones included.
- The database keeps these rules even when it is written to without the program: a supersession or a link cannot
  be changed or deleted; what is superseded is not superseded again; a memory does not replace itself or form a
  cycle; a link joins two current memories, smaller number first, once; the state of a memory goes from `current`
  to `superseded` only when its supersession is born; the origin of a memory is checked when it is written and
  never changes. Each supersession and each link leaves an event.

### The personal drawer

- Everybody reads it: every agent and every worker, with `show`, `history` and `search --drawer personal`.
- The owner and the agents the owner allowed with `kioku admin agent add <name> --personal` write in it, by saving,
  replacing, adopting, linking and jotting. Anybody else is refused with status 1; the message says it is the
  personal drawer and, when saving, that `--drawer` picks another one. Nothing is left saved.
- A worker is never given that permission: adding one is refused, and the database refuses it too.
- It never comes out with what is common. A search that does not ask for it with `--drawer personal` shows nothing
  of it: not a memory, not a jot, and not the title or the number of what a common memory is linked to there.
- When a search finds nothing and the personal drawer has something for the same words, the answer ends with one
  line, `note: <n> in the personal drawer: kioku search --drawer personal -- <words>`. It counts memories and
  unverified jots, shows nothing of them, and protects each word so the command can be typed as it is. When the
  search found something, or the personal drawer has nothing, it is not mentioned.
- An agent tied to some drawers with `--drawer` sees and writes only in those: the other drawers answer as if they
  held nothing, and `--all` searches only the drawers it is tied to. The personal drawer is its own only when it is
  on its list; without it the agent gets no hint about it either.

### Workers and jots

- A worker reads what an agent reads and writes nothing but jots. `save`, `supersede`, `adopt` and `link` are
  refused with status 1; the message names `kioku jot` and says to put the note in the report. The database refuses
  a memory, a replacement or a link in the name of a worker even when it is written to without the program.
- `kioku jot` is open to every agent. The answer is one line,
  `jotted #<number> | drawer <id> | loose | unverified`, with ` | job <name>` at the end when there is a job. The
  program sets who (the caller), when and the state; jots have their own numbers. The drawer is the one of the
  folder or the one given with `--drawer`, never a guess: outside a drawer the command exits with 1 and names
  `--drawer`, and an unknown drawer is said to be unknown. An empty text exits with 2. The same text twice is two
  jots.
- The job is a label that whoever launches the worker gives in `KIOKU_JOB`: 1 to 64 lowercase letters, digits, `-`
  and `_`. Any other value does not stop the jot: it is kept without a job and the answer names `KIOKU_JOB`. The
  program reads no other file to find the job.
- A jot is born `unverified`. The database never lets one be deleted or changed, except that an agent that is not a
  worker may review it once, from `unverified` to `accepted` or `discarded`, and says who in the same statement.
  Each jot and each review leaves an event. The command that reviews jots is not here yet.

### Searching

- The words are joined with OR, so one more word never empties the answer. Capitals do not matter, and neither do
  accents with the default splitter. What is typed is only text: quotes, brackets, `*`, `:`, `AND`, `OR` and
  `NEAR` are searched as letters or left out. A search with no word in it exits with 2.
- Without options a search looks in the drawer of the folder where it runs, and the answer says which drawer and
  how to cross to the others. Outside a drawer it exits with 1 and names `--drawer` and `--all`. `--all` looks in
  every drawer but `personal` and `system`; `personal` comes out only with `--drawer personal`; `system` never.
- The first line of the answer says what was searched and where. Then each memory has a line that starts with
  its number and says its type, whose it is (`yours` or the name of the agent), its date and its title, with the
  start of its body quoted underneath. A long body is cut and `kioku show <number>` reads it whole.
- Five memories come by default. When there are more, the last line says how many and gives the command with
  `--limit` that shows them.
- The unverified jots that match come after the memories, in a block headed `unverified jots, not memories`. Each is
  a line `jot #<number> | <author> | <day> | drawer <id>`, with ` | job <name>` when it has one, and under it its
  whole text, every line quoted with `> ` and control characters escaped. The jot of whoever searches says `yours`.
  Accepted and discarded jots never show. They are bounded like the memories (the drawer of the folder, `--drawer`,
  or `--all` without the personal drawer), count five by default apart from the memories, and say how many more
  there are. A search that finds only jots does not say `nothing found`.
- Current memories come first, then the best match with the title weighing three times the body, then the
  newest. A superseded memory comes without its body and with the command to read the memory that counts today.
- Under each memory come the memories one hop away, at most five: the one that replaced it and the ones it is
  linked to. A line counts the rest and says how to see them. A hop the agent cannot see is neither shown nor
  counted.
- `--task <task>` looks only in the memories and the unverified jots of that task, from any folder, and finds no
  tasks. A search by origin (`engram:<number>`) with `--task` brings only the memory of that task with that origin.
  A task that does not exist exits with 1 and names its id. `--drawer` and `--all` with `--task` exit with 2: the
  task already narrows the search. A search inside a task never hints at the personal drawer.
- Tasks match too, by their title, their reason and their notes, alive or closed. They come after the memories and
  the jots, in a block headed `tasks:`, one line each in the form of `kioku list` (a closed one says how it ended,
  and with `--all` each says its drawer). They are bounded like the memories, count five by default apart from the
  memories and say how many more there are. A search that finds only tasks does not say `nothing found`. A task just
  opened and a note just written are found at once, with either splitter.
- The index follows the memories: saving a memory indexes it in the same transaction. A house made before the
  index existed gets it, built from its memories, the first time the program opens it.
- The splitter is a setting of the house. `unicode61` is the default: words, with capitals and accents ignored.
  `trigram` cuts text into pieces of three letters, ignores accents too and also finds a language that has no
  spaces; a piece shorter than three letters finds nothing. Only the owner changes it, and the whole index is
  rebuilt in one transaction.

### Tasks

A task has a drawer, a title, the reason it exists (`--why`, required), a state (`open`, `active`, `parked`,
`closed`) and, when closed, a result (`done` or `abandoned`), a reason and a proof. Its id is the id of its drawer, a
dash and four letters or digits (`app-k3f9`). A child task lives in the drawer of its parent; a debt is a child that
records what its parent left owing.

- A task is born open, with nobody holding it. The state and who holds it change only through a step (`take`,
  `park`, `close`, `reopen`): the database checks each step and applies it, so a hand-written `UPDATE` of the
  state, the holder, the title, the reason or the drawer is refused, and so is deleting a task, a step or a note.
- The door of `open` (words, not a language): two titles are the same when they have the same words, in any order,
  once lowercased and without accents; they are alike when they share more than half of the words of the shorter
  one. A live task of the same drawer that is the same, in the same place of the tree (the same parent, or one of the
  two has none), is never opened twice, not even with `--new`. Alike ones stop the opening with up to five lines
  and the ways forward (`kioku take`, `--parent`, `--new`). The database compares the title without capitals and
  extra spaces; the program does the whole comparison in the same write. Two that open the same task at once leave
  one.
- An agent holds one active task in each drawer: taking another parks the previous one with the note `took <id>`.
  The task another agent holds is not taken, parked or closed by anyone else; leave a note or open a task under it.
- Parking needs a note. A note is signed by who writes it. A worker reads (`list`, `show`, `history`) and writes
  nothing here; it leaves a jot.
- A proof is read by its form: 7 to 64 letters and digits is a `commit`, up to 18 digits (with or without `#`) is a
  `memory` the closer can see, and a file that exists is a `path`, kept absolute. The truth of a proof is not checked.
- A task with live children is not closed. With `--abandoned`, `--close-children` closes all the live descendants as
  abandoned (nothing is touched when another agent holds one) and `--children-to <task>` passes the live children to
  another live task of the same drawer.
- Only the agent who closed a task reopens it, with a reason. Reopening leaves it open and without a holder, and its
  closing and its old parking note stop showing; the history keeps them.
- Every thing that happens to a task leaves an event.
- A memory or a jot belongs to a task when it is saved with `--task`. It takes the drawer of its task, wherever the
  command runs; naming another drawer is refused with the id of the task and its drawer. The answer says
  `task <id>` where a loose one says `loose`. The database refuses a task that does not exist or lives in another
  drawer, and any change of the task of a memory or a jot. Replacing a memory leaves the new one in the same task.
  Adopting copies the task. A task can be saved to after it is closed.
- `kioku show <task>` tells the live children (`child <id> | <state> | <title>`, with ` | debt` for a debt), then
  the current memories of the task, newest first. Up to ten come with the start of their body. From eleven an index
  comes in their place: a line each with the title cut to seventy letters and no body, the ones without an origin
  first and then the ones with `engram:` by the number of their origin, the highest first, twenty at most and how
  many more there are. A line says how many memories no longer count and how to see them; with `--all` they come
  apart, after the current ones, each saying `superseded by #<number>`, twenty at most. A task with nothing current
  says `none current`. The unverified jots of the task come last, under the heading `unverified jots, not memories`,
  the newest ten and how many more there are. `--all` with the number of a memory exits with 2.
- `kioku take <task>` shows, after the line that names the task, the note that parked it or the loose note left
  after it, then its current decisions (eight at most) and its five newest other current memories, each with the
  start of its body, and how many more there are. Taking the task that is already held shows its decisions. A take
  that is refused shows nothing of the inside.

### Ideas and what was touched today

An idea is a thought written down in passing, with `kioku open --idea "<text>"`. The text is the title of its task and,
without `--why`, its reason. The answer is the line `opened <id> | drawer <drawer> | parked | idea`.

- An idea is born open like any task; in the same write the one who opened it takes it and parks it with the note
  `idea`, so its history says `opened`, `taken` and `parked | idea`, and the idea stays in the hands of who wrote it:
  another agent does not take it or close it, but may leave a note. It is found by `kioku search` and is closed and
  reopened like any task; a reopened idea is open and held by nobody.
- It hangs from a task called `Ideas of <drawer>`, made by the first idea of a drawer and used by all the others,
  whoever writes them. That task is open and nobody holds it. Three agents that write the first idea of a drawer at
  once leave one. If it is closed, the next idea makes another.
- The database marks a task with a number in the column `idea`: 0 a task of work, 1 an idea, 2 the parent of the
  ideas. The mark is written when the task is born and never changes, not even by writing in the database by hand.
- An idea is not work: `kioku list`, with any filter or with `--all`, leaves out the ideas and their parent, and the
  parent is not found by `kioku search`. `kioku list --ideas` lists only the ideas, with `--open`, `--active`,
  `--parked`, `--closed`, `--by`, `--drawer`, `--all` and `--limit`, and says `none` and how to write one when there
  is none.
- An idea does not take the place of the active task of an agent in a drawer: taking an idea parks nothing, and
  taking a task parks the task in progress but not an idea in progress. The database says the same: the rule of one
  active task leaves out the ideas on both sides.
- The same idea (the same words, in the same drawer) is not alive twice: the refusal says `same` and names the one
  that is. Ideas that are only alike go through. An idea, a task of work and the parent of the ideas keep their own
  company: a task that has the words of an idea, or is called `Ideas of <drawer>`, is a task, and an idea is not
  stopped by a task.
- An idea does not mix with `--parent`, `--debt`, `--new`, a title or a second `--idea`; the refusal is exit status 2
  and names `--idea`. The drawer and who may write follow `kioku open`.

`kioku list --today` lists the tasks touched today in the drawer where it runs (or in every drawer with `--all`, or
the one named with `--drawer`), under the line `drawer <id>: tasks touched today`. A task is touched today when it
has a fact of today (opened, taken, parked, noted, closed, reopened or moved) or a memory saved in it today. Jots,
`show` and `history` do not count. Each line says its state, the closed ones come last, and ideas and the parent of
the ideas are left out. It goes alone or with `--drawer`, `--all` and `--limit`; any other filter exits with 2.
Today is the day of the clock in UTC, whatever the time zone of the process. When nothing was touched it says
`none touched today`.

### Health

`kioku health` answers in one line. It counts what the caller sees, then writes a probe memory, looks for it by its
words and undoes it all in a transaction that is never committed, so no row, event or number is left.

- `kioku ok | memories <all> | current <current> | jots <unverified>` with status 0.
- A worker only reads, and that is not a failure: `kioku ok | read only | memories ... | current ... | jots ...`.
- `kioku fails | write | <cause>` or `kioku fails | search | <cause>` with status 1; for example when another writer
  holds the turn for longer than the wait. A caller the house does not know gives `kioku fails | agent | <cause>`.
- `kioku unreachable | <cause>` with status 3 when there is no house or the file is not a database or is damaged.

## Checks

```
cargo xtask check                 # every check, none skipped
cargo xtask check-message <file>  # the commit message check
cargo xtask dist                  # the release build, without build paths
```

Each check prints one line that starts with `ok`, `FAIL`, `warn` or `skip` followed by its id, and the details
needed to fix it. The command exits with 1 when any check fails.

See `CONTRIBUTING.md` for how to turn the hooks on and how the checks work.
