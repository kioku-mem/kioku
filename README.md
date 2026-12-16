# Kioku

Kioku is a memory store for AI assistants, written in Rust on top of SQLite.

## What it does

- Memories are saved into drawers by agents. A memory is never edited or deleted: a new one replaces it and the old
  one stays, with who, when and why.
- `kioku search` searches the memories by words, in the whole house, with the drawer of the folder weighing more.
- Tasks run their whole cycle: open, take, park, leave notes, close with their proof, reopen.
- A map of the things that memories talk about, and the cables that join them.
- In Claude Code, the ladder and the notes of the session come back after a compact.
- An installer for Claude Code, Antigravity and OpenCode: `kioku admin install` shows what it would write, and writes
  it with `--yes`.
- `kioku-mcp`, a server of the Model Context Protocol, so that an assistant can use the memory without a terminal.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/OWNER/kioku/main/install.sh | sh
```

It runs on macOS and on 64-bit Linux of Intel or AMD. Windows and Linux on ARM are not built. The other ways to
install are in [Install](docs/start/install.md).

## A first session

A house is a folder that holds a `.kioku` folder with one database file. The house comes from `KIOKU_HOME` and the
caller from `KIOKU_AGENT`:

```sh
export KIOKU_HOME="$HOME/memory"
mkdir -p "$KIOKU_HOME"
kioku admin init --owner ana
export KIOKU_AGENT=ana
kioku save --drawer home --kind decision "Backups run at night" "The backup of the shop runs every night at two, when nobody works."
kioku search backup
kioku open --drawer home --why "A backup that was never restored is not known to work" "Test a restore of the backup"
kioku health
```

```text
opened a house in /srv/user/memory | owner ana
saved #1 | drawer home | loose | kind decision
names: none of its words is a thing of home
search for "backup" in every drawer except personal and system
#1 | decision | yours | 2026-12-16 | drawer home | Backups run at night
> The backup of the shop runs every night at two, when nobody works.
opened home-74o0 | drawer home | open
kioku ok | memories 1 | current 1 | jots 0
```

The home folder is shown as `/srv/user`. [A first session](docs/start/first-session.md) goes on with the task, and
[Connect the AI tools](docs/guides/connect-tools.md) puts the memory to work in the tools of the machine.

## More

- [The documentation](docs/README.md): start, guides, concepts and the reference of every command.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build, check and change the code.
- [CHANGELOG.md](CHANGELOG.md): what changed in each version.
- [SECURITY.md](SECURITY.md): how to report a security flaw in private.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): how people treat each other here.
