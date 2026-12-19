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

- Memories are saved into drawers by agents. A memory is never edited or deleted: a new one replaces it and the old
  one stays, with who, when and why.
- `kioku search` searches the memories by words, in the whole house, with the drawer of the folder weighing more.
- Tasks run their whole cycle: open, take, park, leave notes, close with their proof, reopen.
- A map of the things that memories talk about, and the cables that join them.
- In Claude Code, the ladder and the notes of the session come back after a compact.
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
