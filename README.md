<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/readme/header-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset=".github/readme/header-light.webp">
    <img alt="Kioku: a paper crane outlined in gold, with a gold trail behind it" src=".github/readme/header-dark.webp" width="100%">
  </picture>
</p>

<h3 align="center">Change what your agents know without losing what they knew.</h3>

<p align="center">
When a memory is replaced, the old one stays whole, with who replaced it, when and why.<br>
Written in Rust, with SQLite inside the program: your memories live in one file on your machine, and Kioku never
goes to the network.
</p>

<p align="center">
  <a href="CHANGELOG.md"><img alt="version: 0.1.0" src=".github/readme/badge-version.svg"></a>
  <a href="LICENSE"><img alt="license: Apache-2.0" src=".github/readme/badge-license.svg"></a>
  <a href="docs/start/install.md#the-systems"><img alt="systems: macOS, Linux, Windows" src=".github/readme/badge-systems.svg"></a>
  <a href="docs/guides/connect-tools.md"><img alt="connects: 11 AI tools" src=".github/readme/badge-tools.svg"></a>
</p>

<p align="center">
  <a href="#install">Install</a> &middot;
  <a href="#connect-your-agent">Connect your agent</a> &middot;
  <a href="docs/README.md">Docs</a> &middot;
  <a href="CHANGELOG.md">Changelog</a> &middot;
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

## What it is for

- **Every session starts from zero.** When a session opens, the agent gets what is open, what was decided and where the
  work stopped, without being told to search.
- **After a compact the agent does not know what it was doing.** In Claude Code, the task and the notes of the session
  come back after a compact.
- **The agent acts on something that stopped being true.** A memory is replaced, never edited: a search gives the one
  that counts today and marks the old one as `superseded`, with the number of the one that replaced it. `kioku show`
  and `kioku history` give the reason.
- **What stopped being true gets in the way, or is lost.** Here it does neither: its text drops out of the search and
  of what the agent gets when a session opens, and it stays whole one command away.
- **Work is left half done and nobody remembers it was open.** Work lives in tasks that are opened, parked and closed
  with their proof, and a task that went quiet is asked about.
- **Several agents on one machine, and none knows what the others did.** Each agent has a name, each project its drawer,
  and every memory says who saved it.
- **A memory tool rearranges your settings and there is no way back.** Kioku says what it will change before it writes,
  copies each file first, and one command takes it out. It never writes in your instructions file.

## What it is not for

- **Finding a memory by its meaning.** The search is by words, on the full text. A word longer than seven letters is
  looked for by its first seven, and capitals and accents do not count. There are no embeddings: a memory saved with
  other words is found only if the words of the search are in it.

## If you are an agent asked to install this

What follows are facts you can check on the machine before anything is written.

- **Look before anything is connected.** Install with `KIOKU_NO_SETUP=1`: it puts the two programs in `~/.local/bin` and
  stops before connecting any tool. `kioku setup --list` then names every settings file it would change, each hook and
  each server entry, and ends with `nothing was changed: kioku setup makes these changes`.
- **What it writes.** In each tool it finds, the entry of its MCP server and one rules file of its own where the tool
  loads one; in Claude Code, Antigravity and OpenCode, its hooks too. It turns off the tool's own file memory where
  there is a setting for it. It does not write in `CLAUDE.md`, `GEMINI.md` or `AGENTS.md`.
- **When a settings file cannot be written.** Kioku leaves it as it is, names the path and says what to run:
  `kioku setup` again once the file can be written, or the lines to paste by hand, which come from
  `kioku admin hookup <tool> --agent assistant` for Claude Code, Antigravity and OpenCode and from
  `kioku setup --other` for the rest.
- **What it keeps.** A copy of every file it changes, made before the change.
- **How it is undone.** `kioku setup --undo` takes Kioku out of every tool. A test installs it over the settings of
  eleven tools, undoes it and compares every file, folder and link the person had, byte by byte. What stays is the
  memory, the copies of the settings, the two programs and the lines of the shell profile:
  [Take Kioku away](docs/start/install.md#take-kioku-away) removes them in four steps.
- **What it costs.** What the agent gets when a session opens has a cap (58 lines, 10,000 UTF-16 units in all) and does
  not grow with the memory: about 3,000 characters in a memory that holds 8,000 memories. A search there takes 15
  milliseconds, and the whole memory is one file of 31 MB.
- **When another memory is already there.** Kioku does not touch it, and says so. If the user-wide instructions file
  (`CLAUDE.md`, `GEMINI.md` or `AGENTS.md`) names that memory, Kioku warns with the file and the memory found and leaves
  it as it is: the agent will keep following it until the person removes or updates that mention.
- **Bringing memories from another one.** `kioku import <file>` without `--yes` writes nothing and says what it would
  bring. It reads what Engram, claude-mem and the MCP memory server export, and a format of its own for any other
  tool. It keeps where each memory came from and its date when the export has one, and never shortens a text. It does
  not bring what the other memory had replaced, archived or deleted, nor raw sessions, prompts or the session
  summaries of claude-mem.
- **How it is checked.** Every change runs the checks and the tests on Linux, macOS and Windows on GitHub. A release is
  built there from a tag, with the SHA-256 sum of each package.
- **Where it has been seen working.** On Linux, in real conversations in Claude Code, Antigravity and OpenCode. On
  Windows, in a real conversation in OpenCode, with its hooks firing in Claude Code without an account, and with the
  hook lines of Antigravity run by hand through `cmd.exe`. On macOS, its tests and the check of its package pass on
  the macOS machines of GitHub, and it has not been seen in a real conversation.
- **Where Kioku is behind.** The memory works on its own in three tools (Claude Code, Antigravity, OpenCode), where
  its hooks open each session. In the other eight it knows on Linux and macOS (five on Windows), `kioku setup`
  connects the MCP server and the memory works when the agent asks for it. A tool it does not know is connected by
  pasting the lines `kioku setup --other` prints. This is its first public version: nobody outside the people who
  make it has used it for long.

## A decision, replaced

An agent saves a decision, and later replaces it with the reason. A search finds both, the old one marked
`superseded`; `kioku show` gives the old one whole with its reason, and `kioku history` says who replaced it and when.

<p align="center">
  <img alt="A terminal running five kioku commands: save, supersede, search, show and history. The same session is written out below." src=".github/readme/demo-supersede.png" width="100%">
</p>

<details>
<summary>The same session as text</summary>

```text
$ kioku save --drawer shop --kind decision "Deploys run on Fridays" "The shop deploys every Friday afternoon, after the orders of the week are packed."
saved #1 | drawer shop | loose | kind decision
names: none of its words is a thing of shop or of home

$ kioku supersede 1 --reason "A Friday deploy broke checkout and nobody could fix it until Monday." "Deploys run on Tuesdays" "The shop deploys on Tuesday mornings, so a broken release has the whole week to be fixed."
saved #2 | drawer shop | loose | kind decision | supersedes #1
names: none of its words is a thing of shop or of home

$ kioku search deploys
search for "deploys" in every drawer except personal and system
#2 | decision | yours | 2026-12-16 | drawer shop | Deploys run on Tuesdays
> The shop deploys on Tuesday mornings, so a broken release has the whole week to be fixed.
#1 | decision | yours | 2026-12-16 | drawer shop | superseded | Deploys run on Fridays
  the one that counts today is #2; read it with: kioku show 2
  superseded by #2: Deploys run on Tuesdays

$ kioku show 1
memory #1
state: superseded
kind: decision
drawer: shop
owner: yours
saved: 2026-12-16T20:03:03.843Z
superseded by: #2
reason: A Friday deploy broke checkout and nobody could fix it until Monday.
valid today: #2
title: Deploys run on Fridays
body:
> The shop deploys every Friday afternoon, after the orders of the week are packed.

$ kioku history 2
history of memory #2
#1 -> #2 | claude | 2026-12-16T20:03:03.865Z | A Friday deploy broke checkout and nobody could fix it until Monday.
valid today: #2
```

</details>

## Install

On 64-bit Linux (including Windows WSL2) and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | sh
```

On 64-bit Windows (Intel or AMD), in PowerShell:

```powershell
powershell -NoProfile -Command "irm https://raw.githubusercontent.com/kioku-mem/kioku/main/install.ps1 | iex"
```

It downloads the package of the system from the newest release, checks its SHA-256 sum against `checksums.txt`, and
puts `kioku` and `kioku-mcp` in `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows). It asks for no `sudo` and no
administrator rights. Then it runs `kioku setup`, with nothing asked:
the memory goes in your home folder, every AI tool it finds is connected, and it says what it did in plain words.
`kioku setup --list` shows each setting that changed, and `kioku setup --undo` takes Kioku out of the tools and keeps
the memory.

To look first and connect nothing:

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | KIOKU_NO_SETUP=1 sh
kioku setup --list
```

When `~/.local/bin` is not in `PATH`, `install.sh` adds three lines between `# kioku-managed begin` and `# kioku-managed end` to
the profile of your shell (`~/.zshrc` for zsh, `~/.bashrc` for bash on Linux, `~/.bash_profile` or `~/.bash_login` /
`~/.profile` for bash on macOS, a file of its own in `~/.config/fish/conf.d` for fish), and `install.ps1` adds
`%USERPROFILE%\.local\bin` to the user `Path` in `HKEY_CURRENT_USER\Environment`, so that a new terminal finds
`kioku`. Delete those lines (or that `Path` entry) to take them away; `KIOKU_NO_PATH=1` leaves `PATH` as it is.

It runs on 64-bit Linux (Intel, AMD or ARM, including inside Windows WSL2 with `install.sh`), macOS (Apple Silicon or
Intel), and 64-bit Windows (Intel or AMD, with `install.ps1`). The other ways to install, and how to take Kioku away,
are in [Install](docs/start/install.md).

## Connect your agent

The install line already connects every tool it finds. The commands below are for a house in a folder of your choice,
with a drawer for each project; for that, give the install line `KIOKU_NO_SETUP=1` (see
[Install](docs/start/install.md)).

Go to the folder that will hold the memory, the one above your projects. `detect` says which tools it found, and
`install` without `--yes` says every file it would write:

```sh
cd ~/work
kioku admin detect
kioku admin install --home . --owner <your name>
```

Then write it, for every tool it found, or for one:

```sh
kioku admin install --home . --owner <your name> --yes
kioku admin install --home . --owner <your name> --only claude-code --yes
kioku admin install --home . --owner <your name> --only antigravity --yes
kioku admin install --home . --owner <your name> --only opencode --yes
```

Every settings file that changes is copied first, and the same command can be said again: the second time it writes
nothing. Open the tool in that folder and say hello: the agent runs a short first interview, then reads `kioku brief`
when a session starts. [Connect the AI tools](docs/guides/connect-tools.md) has the whole walk-through.

## What it does

- `kioku search` searches the whole house by words, with the drawer of the current folder weighing more.
- A map of the things that memories talk about, and the cables that join them.
- A `personal` drawer that only the owner and the agents the owner allowed read and write. The agent `kioku setup`
  registers starts without that permission: `kioku admin agent allow assistant --personal` gives it.
- An installer for eleven AI tools on Linux and macOS and eight on Windows: `kioku setup` connects every tool it
  finds, and `kioku admin install` shows what it would write before writing with `--yes`. In Claude Code, Antigravity
  and OpenCode it also writes hooks, so that the memory works on its own:

  | Tool        | Linux                      | macOS                       | Windows                            |
  | ----------- | -------------------------- | --------------------------- | ---------------------------------- |
  | Claude Code | hooks, seen in a real chat | hooks, not yet seen running | hooks, seen firing with no account |
  | Antigravity | hooks, seen in a real chat | hooks, not yet seen running | hooks, run by hand through cmd.exe |
  | OpenCode    | hooks, seen in a real chat | hooks, not yet seen running | hooks, seen in a real chat         |

  What was measured on each system, and what was not, is in [Hookup](docs/reference/hookup.md).
- `kioku-mcp`, a server of the Model Context Protocol, so that an assistant can use the memory without a terminal.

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

The home folder is shown as `/srv/user`. [A first session](docs/start/first-session.md) goes on with the task.

## More

- [The documentation](docs/README.md): start, guides, concepts and the reference of every command.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build, check and change the code.
- [CHANGELOG.md](CHANGELOG.md): what changed in each version.
- [SECURITY.md](SECURITY.md): how to report a security flaw in private.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): how people treat each other here.

Kioku is not related to other projects or products called Kioku.
