# Kioku

Kioku is a memory store for AI assistants, written in Rust on top of SQLite. A *house* is a folder that holds a
`.kioku` folder with one database file. Memories are saved into *drawers* by *agents*; one *owner* keeps the list of
agents and drawers.

This stage has the database and the first commands: open a house, register agents and drawers, save a loose
memory and show it. There is no search, no tasks and no replacing of memories yet.

## Layout

| Path | What it is |
|---|---|
| `crates/kioku-core` | The library: the schema, the safe connection, agents, drawers, memories. |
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
| `kioku save [--drawer <id>] --kind <task\|lesson\|knowledge\|decision> <title> <body>` | Saves a loose memory. A body of `-` is read from the standard input. |
| `kioku show <number>` | Shows a memory. |

Exit statuses: 0 done, 1 refused with its cause, 2 the command is badly written, 3 there is no house or the
database does not answer. `kioku admin` commands run without `KIOKU_AGENT` or as the owner.

## Checks

```
cargo xtask check                 # every check, none skipped
cargo xtask check-message <file>  # the commit message check
cargo xtask dist                  # the release build, without build paths
```

Each check prints one line that starts with `ok`, `FAIL`, `warn` or `skip` followed by its id, and the details
needed to fix it. The command exits with 1 when any check fails.

See `CONTRIBUTING.md` for how to turn the hooks on and how the checks work.
