<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/readme/header-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset=".github/readme/header-light.webp">
    <img alt="Kioku: a paper crane outlined in gold, with a gold trail behind it" src=".github/readme/header-dark.webp" width="100%">
  </picture>
</p>

<h3 align="center">Change what your agents know without losing what they knew.</h3>

<p align="center">
Local-first memory for AI coding agents. Give each project its own drawer, and decide which drawers each agent sees.<br>
When a fact changes, the new one supersedes it and the old one stays in the history.
</p>

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | sh
```

<p align="center">
One line on Linux and macOS (<a href="#install">Windows, or preview every change first</a>). It connects the AI tools it finds:<br>
Claude Code, Antigravity, OpenCode, Codex, and seven more. One Rust + SQLite binary that never calls the network on its own.
</p>

<p align="center">
  <a href="CHANGELOG.md"><img alt="version: 0.3.0" src=".github/readme/badge-version.svg"></a>
  <a href="LICENSE"><img alt="license: Apache-2.0" src=".github/readme/badge-license.svg"></a>
  <a href="docs/start/install.md#the-systems"><img alt="systems: macOS, Linux, Windows" src=".github/readme/badge-systems.svg"></a>
  <a href="docs/guides/connect-tools.md"><img alt="connects: 11 AI tools" src=".github/readme/badge-tools.svg"></a>
</p>

<p align="center">
  <a href="https://kioku-mem.github.io/kioku/">Website</a> &middot;
  <a href="#see-it-work">Demo</a> &middot;
  <a href="#who-sees-what">Permissions</a> &middot;
  <a href="#install">Install</a> &middot;
  <a href="#supported-ai-tools">Supported tools</a> &middot;
  <a href="#why-kioku">Why Kioku</a> &middot;
  <a href="docs/README.md">Docs</a> &middot;
  <a href="CHANGELOG.md">Changelog</a>
</p>

## See it work

When a decision changes, Kioku does not overwrite it or leave two conflicting copies behind. `kioku supersede` replaces the active record while preserving the original with who changed it, when, and why.

<p align="center">
  <img alt="Animated terminal demo running kioku save, supersede, search, and history. The full session is written out below." src=".github/readme/demo-supersede.gif" width="100%">
</p>

<details>
<summary>Read an extended five-command walkthrough as text</summary>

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

## Who sees what

An agent tied to a drawer sees and writes only there. The other drawers answer as if they did not exist:

```text
$ kioku admin drawer add shop --path shop
added drawer shop | shop

$ kioku admin agent add codex --drawer shop
added agent codex | agent

$ KIOKU_AGENT=codex kioku search --drawer blog deploys
kioku: unknown drawer 'blog': there is no drawer with that name or alias; drawers are never guessed or created by name, ask the owner to add it; the drawers you see: shop
```

- **By default**, `kioku setup` connects every tool as one agent, `assistant`, which sees every drawer except `personal`.
- **`personal` is closed** to every agent until the owner opens it: `kioku admin agent allow <agent> --personal`. A search that does not ask for it never shows anything of it.
- **To give each tool its own permissions**, add the agents you want to limit and then run `kioku admin install --mode multi --yes`, which starts each tool under its own name (without `--yes` it only shows the plan). See [Detect and install](docs/guides/install-in-tools.md).

These are rules that Kioku keeps, not a lock against a shell: an agent that can run any command can call Kioku under another name. See [The personal drawer](docs/guides/personal-drawer.md).

## Install

### Preview first (recommended)

Install the `kioku` and `kioku-mcp` binaries into `~/.local/bin` without touching any tool config, inspect every change before it happens, then apply:

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | KIOKU_NO_SETUP=1 sh
kioku setup --list
kioku setup
```

- Verifies the release archive SHA-256 against `checksums.txt`. No `sudo` or admin rights needed.
- Backs up every config file before editing and never edits your `CLAUDE.md`, `GEMINI.md`, or `AGENTS.md`.
- Reversible in one command: `kioku setup --undo` removes Kioku from every tool and restores modified configs byte-for-byte while keeping your database and backups.

### One-line install

On 64-bit Linux (x86_64, aarch64, WSL2) and macOS (Apple Silicon and Intel):

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | sh
```

On 64-bit Windows (x86_64), in PowerShell:

```powershell
powershell -NoProfile -Command "irm https://raw.githubusercontent.com/kioku-mem/kioku/main/install.ps1 | iex"
```

When `~/.local/bin` is not in `PATH`, the installer adds a clearly marked 3-line block to your shell profile (or adds `%USERPROFILE%\.local\bin` to your user `Path` on Windows); set `KIOKU_NO_PATH=1` to skip that. See [Install](docs/start/install.md) for Homebrew, manual tarball install, and full uninstall steps.

### Native agent plugins

If `kioku` and `kioku-mcp` are already on your `PATH` (Linux, macOS, or Windows) and you prefer native plugin managers over `kioku setup`, the repository ships manifests for each platform:

- **Antigravity (`agy`):** `agy plugin install https://github.com/kioku-mem/kioku` (`plugin.json` + `mcp.json` + `mcp_config.json`)
- **Claude Code (`claude`):** `/plugin install kioku --marketplace kioku-mem/kioku` (`.claude-plugin/` + `.mcp.json`)
- **Codex (`codex`):** `codex plugin marketplace add kioku-mem/kioku` then `codex plugin add kioku --marketplace kioku` (`.agents/plugins/marketplace.json` + `plugin.json` + `mcp.json`)
- **OpenCode:** connects natively through `kioku setup` (and community bridges such as `opencode-agent-plugins` read the root `plugin.json` and `mcp.json`)

Native plugins wire the `kioku-mcp` server only; run `kioku setup` (or `kioku admin install`) when you also want automatic lifecycle hooks. See [Native agent plugins](docs/start/install.md#native-agent-plugins).

## Supported AI tools

`kioku setup` connects **11 AI tools** on Linux and macOS (**8** on Windows). Four major platforms ship with native lifecycle hooks so memory works automatically without reminding the agent; seven more connect automatically over MCP (`kioku-mcp`).

### Native lifecycle hooks

| Platform | Session brief | Post-compact recovery | Unsaved decision watch | Turn-end bounce | Native memory off | Measured on |
|---|---|---|---|---|---|---|
| **Claude Code** | `SessionStart` | `SessionStart` (`compact`) | `UserPromptSubmit` (+ window alert) | `Stop` | `autoMemoryEnabled: false` | Linux (live), macOS (CI), Windows (hooks firing) |
| **Antigravity** (`agy`) | `SessionStart` | `PreInvocation` (`CHECKPOINT` + `ladder`) | `PreInvocation` | `Stop` (subagent-safe) | -- | Linux (live), macOS (CI), Windows (`cmd.exe` lines) |
| **OpenCode** (v2 & v1.1.50+) | Plugin (`session-start`) | Plugin (`session-compact`) | Plugin (`reminder`) | Plugin (`session-end` cleanup) | -- | Linux (live), Windows (live), macOS (CI) |
| **Codex** (`codex-cli`) | `SessionStart` | `SessionStart` (`compact`) | `UserPromptSubmit` | `Stop` (`decision: block`) | `features.memories = false` | Linux (`SessionStart` / `UserPromptSubmit` live), macOS (CI), Windows (MCP only) |

Notes:
- In **Codex**, hooks run once you approve them inside Codex with `/hooks`.
- In **Antigravity**, `PreToolUse` also injects `KIOKU_SESSION` into every `kioku` shell command automatically.
- See [Hooks](docs/reference/hooks.md) and [Hookup](docs/reference/hookup.md) for every measured and unmeasured detail on each platform and OS.

### MCP auto-connected tools

`kioku setup` also configures `kioku-mcp` (and a dedicated rule file where the tool supports one) for **Cursor**, **Claude Desktop**, **Gemini CLI**, **VS Code (Copilot)**, **Devin**, **Kiro**, and **Pi** on Linux and macOS (**Claude Desktop**, **Gemini CLI**, **VS Code**, and **Devin** on Windows). For any other MCP client, run `kioku setup --other` to print the exact configuration block.

## Why Kioku

- **Scoped drawers with per-agent permissions.** A drawer for each project you add, agents limited to the drawers you name, and a `personal` drawer that stays closed until you open it. See [Who sees what](#who-sees-what).
- **Append-only audit trail (`supersede`).** Memories are never silently mutated or deleted. Active searches surface current facts while marking superseded records and keeping their full history (`kioku show`, `kioku history`) one command away.
- **Deterministic local search, zero external stack.** Built in Rust with embedded SQLite FTS5 (prefix stemming, case- and accent-insensitive, project-drawer weighting) and isolated FTS5 indexes per state (`current`, `superseded`, `archived`) so replaced or closed-task notes never distort BM25 ranking of active facts. No API keys, no local embedding daemon, no vector database, and zero network calls. On a store with 8,400+ memories (~32 MB single file), searches take ~13 ms and session briefs stay bounded under 58 lines (~3,000 chars). Run the [reproducible benchmarks](benchmarks/README.md) on your own machine to measure WAL concurrency, checkpoint latency, FTS5/BM25 behavior under heavy supersede history, and closed-task search hygiene. *(Trade-off: search is lexical, not semantic embeddings -- a memory matches on its words, not synonyms.)*
- **Tasks with real proof.** Track multi-step work across sessions with `open`, `take`, `note`, `park`, and `close`. Closing a task with a commit proof verifies the git hash exists in that drawer's repository; quiet tasks surface automatically at session start.
- **Entity map.** Link people, machines, services, and projects in a local graph, and see what each one is connected to with `kioku thing`.
- **Several machines, no server between them (`kioku sync`).** `kioku sync peer <remote>` crosses the memory of one owner both ways over `ssh`, and `export` / `import` do it with a file. When two machines changed the same thing, both versions are kept and `kioku sync status` lists the dispute. Every drawer crosses, `personal` included; the entity map stays on each machine. See [Crossing the memory between machines](docs/guides/sync.md).
- **Safe coexistence and import.** If another memory system is already configured, Kioku leaves it untouched and warns you where it was found. Preview-first `kioku import <file>` migrates records from Engram, claude-mem, the MCP memory server, or a generic JSON format without writing until you pass `--yes`.

## Custom workspace and CLI

`kioku setup` puts a single memory store in your home folder (`~/.kioku`). If you prefer a dedicated workspace folder with one drawer per project, install with `KIOKU_NO_SETUP=1` and run `kioku admin install`:

```sh
cd ~/work
kioku admin detect
kioku admin install --home . --owner <your-name>
kioku admin install --home . --owner <your-name> --yes
```

You can also target a single tool with `--only claude-code`, `--only antigravity`, `--only opencode`, or `--only codex`. See [Connect the AI tools](docs/guides/connect-tools.md).

### Quick CLI walkthrough

```sh
export KIOKU_HOME="$HOME/memory"
mkdir -p "$KIOKU_HOME"
kioku admin init --owner ana
export KIOKU_AGENT=ana
kioku save --drawer home --kind decision "Backups run at night" "The shop backup runs every night at two, when nobody works."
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
> The shop backup runs every night at two, when nobody works.
opened home-74o0 | drawer home | open
kioku ok | memories 1 | current 1 | jots 0
```

See [A first session](docs/start/first-session.md) for the complete walkthrough.

## Documentation and project

- [Website & full documentation](https://kioku-mem.github.io/kioku/): landing page, guides, concepts, and reference.
- [Documentation index (in repo)](docs/README.md): start guides, workflows, concepts, and full command/hook/MCP reference.
- [Reproducible benchmarks](benchmarks/README.md): measure WAL concurrency, checkpoint latency, search/brief, and superseded FTS5/BM25 behavior locally.
- [CHANGELOG.md](CHANGELOG.md): release history.
- [CONTRIBUTING.md](CONTRIBUTING.md): build, checks, and contribution guidelines.
- [SECURITY.md](SECURITY.md): private vulnerability reporting.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): community standards.

Kioku is an independent open-source project and is not affiliated with other products or projects named Kioku.
