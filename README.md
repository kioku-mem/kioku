# Kioku

Kioku is a memory store for AI assistants, written in Rust on top of SQLite. A *house* is a folder that holds a
`.kioku` folder with one database file. Memories are saved into *drawers* by *agents*; one *owner* keeps the list of
agents and drawers.

This stage has the database and the first commands: open a house, register agents and drawers, save a loose
memory, show it, search the memories by words, and replace, merge, adopt and link memories. A memory is never
edited or deleted: a new one replaces it and the old one stays, with who, when and why. There are no tasks yet.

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
| `kioku search [--drawer <id> \| --all] [--limit <n>] [--] <words>...` | Searches the memories by words. |
| `kioku admin search tokenizer [unicode61\|trigram]` | Says or changes how the search index cuts text into pieces. |

Exit statuses: 0 done, 1 refused with its cause, 2 the command is badly written, 3 there is no house or the
database does not answer. `kioku admin` commands run without `KIOKU_AGENT` or as the owner.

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

## Checks

```
cargo xtask check                 # every check, none skipped
cargo xtask check-message <file>  # the commit message check
cargo xtask dist                  # the release build, without build paths
```

Each check prints one line that starts with `ok`, `FAIL`, `warn` or `skip` followed by its id, and the details
needed to fix it. The command exits with 1 when any check fails.

See `CONTRIBUTING.md` for how to turn the hooks on and how the checks work.
