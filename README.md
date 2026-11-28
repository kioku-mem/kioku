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
| `kioku save [--drawer <id>] --kind <task\|lesson\|knowledge\|decision> [--origin engram:<number>] <title> <body>` | Saves a loose memory. A body of `-` is read from the standard input. |
| `kioku show <number>` | Shows a memory, what it replaced or what replaced it, where it came from and what it is linked to. |
| `kioku supersede <number> [--merge <number>]... [--kind <kind>] --reason <why> [--] <title> <body>` | Replaces one or more memories with a new one. |
| `kioku adopt <number>` | Copies a current memory of another agent to the caller, once. |
| `kioku link <number> <number>` | Joins two current memories with "see also". |
| `kioku history <number>` | Lists the replacements around a memory, with who, when and why. |
| `kioku search [--drawer <id> \| --all] [--limit <n>] [--] <words>...` | Searches the memories by words, and shows the unverified jots that match apart from them. |
| `kioku jot [--drawer <id>] [--] <text>` | Leaves a jot: a note that is not a memory. A text of `-` is read from the input. |
| `kioku health` | Says in one line whether the memory works. |
| `kioku open [--drawer <id>] [--parent <task>] [--debt] [--new] --why <why> [--] <title>` | Opens a task. |
| `kioku take <task>` | Takes a task: it is active and the caller holds it. |
| `kioku park <task> --note <note>` | Parks the task the caller holds, with the note that says where it stands. |
| `kioku note <task> <text>` | Leaves a signed note on a task, also on the task of another agent. |
| `kioku close <task> --done --proof <proof> --reason <why>` | Closes a task as done, or with `--abandoned` and no proof. |
| `kioku reopen <task> --reason <why>` | Reopens a closed task. |
| `kioku list [--open\|--active\|--parked\|--closed] [--by <agent>] [--drawer <id>\|--all] [--limit <n>]` | Lists the live tasks of a drawer. |
| `kioku show <task>`, `kioku history <task>` | Say what a task is now and everything that happened to it. |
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
