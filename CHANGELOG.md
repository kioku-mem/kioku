# Changelog

What changed in each version of Kioku for somebody who uses it, the newest first. No version is handed out without
its section here: a check of the repository refuses a workspace version that has none, and the notes of each release
are its section.

## 0.3.0

- The database goes to schema 25 the first time this version opens a house, with nothing to do by hand; an older program
  does not open it after that. `kioku sync` keeps wire format 1.
- Separate external-content FTS5 indexes by state (`memory_current`, `memory_superseded`, `memory_archived`) kept in
  sync by `AFTER INSERT` and `AFTER UPDATE OF state` triggers, `kioku sync`, and tokenizer rebuilds (`unicode61` and
  `trigram`). Superseded and archived rows no longer skew BM25 IDF ranking on active memories (in `benchmarks/run.py`,
  the 30-supersede stress test stays at rank 1 with `rank_shifted: false`), while superseded-term redirects still work
  via fallback lookup and `kioku search --archived` queries archived history on demand. `kioku admin doctor` verifies
  all three FTS5 indexes (`memory_index_check`).
- Closing a task (`--done` or `--abandoned`, including `--close-children` and `--also`) automatically archives its
  `kind = "task"` progress notes and session agreements (preserving pinned memories, task decisions of live tasks, and
  all `decision`, `knowledge`, and `lesson` memories) and marks its pending `jot` hints as `discarded`. Reopening a
  closed task stays monotonic; parked tasks are untouched.
- New owner-only command `kioku admin archive-closed [--apply]` previews (by default) and archives legacy `task` notes
  and pending jots left by already-closed tasks without deleting history.
- Session agreements belong to the task with stable keys (`Session agreement: <key>`), superseding prior versions across
  sessions instead of duplicating them, appearing in a dedicated `agreements:` section in `kioku take` and in
  `kioku ladder` across compacts. Antigravity's `PreInvocation` post-compact hook now runs `kioku ladder` in parity with
  Claude Code, Codex, and OpenCode.
- Backwards-compatible `kioku-mcp` updates: `memory_search` accepts optional `archived` (default `false`),
  `memory_take_task` accepts optional `relay` (for resuming tasks across new chats), and `memory_save` directs
  step-by-step progress to `memory_note_task` and unverified hints to `memory_jot`.
- `benchmarks/run.py` adds a fourth local benchmark (`closed_task_hygiene`) measuring FTS5 index size, durable decision
  rank, and closed-task noise in Top 5 before and after closing tasks (with `--archived` recovery verification).

## 0.2.1

- Native plugin manifests for the four active agent ecosystems without changing the database schema (stays on schema 24):
  `plugin.json`, `mcp.json`, and `mcp_config.json` (Antigravity `agy plugin install` and Agent Plugins 1.0),
  `.claude-plugin/plugin.json`, `.claude-plugin/marketplace.json`, and `.mcp.json` (Claude Code
  `/plugin install kioku --marketplace kioku-mem/kioku`), and `.agents/plugins/marketplace.json` (Codex
  `codex plugin marketplace add` and `codex plugin add kioku --marketplace kioku`). OpenCode continues to connect
  natively via `kioku setup` (and bridges such as `opencode-agent-plugins` can read the root `plugin.json` and
  `mcp.json`).
- Reproducible local benchmark suite in `benchmarks/run.py` (Python 3 standard library only, zero network calls)
  measuring multi-process SQLite WAL write concurrency and `wal_checkpoint(TRUNCATE)` latency, `search` and `brief`
  latency, and FTS5/BM25 rank behavior under heavy supersede chains.
- Lightweight animated terminal demo (`.github/readme/demo-supersede.gif`) at the top of `README.md` generated from
  live `kioku` CLI output.

## 0.2.0

- The database goes to schema 24 the first time this version opens a house, with nothing to do by hand; an older program
  does not open it after that. The new tables are the ones of `kioku sync`.
- `kioku sync` crosses the memory of several machines of one owner, with no server between them: `kioku sync peer
  <remote>` crosses both ways by ssh, and `export` and `import` do it with a file or a pipe. What one machine learns
  reaches the others through any of them. A memory or a task that two machines changed apart keeps both versions, and
  `kioku sync status` shows the dispute until somebody decides it. The map of things does not cross.
- A package of `kioku sync` is checked row by row before it comes in: the key of each row has to be the one of what it says,
  and what a house could not have said is refused.
- `kioku-mcp` does not run `admin`, `setup`, `import`, `sync peer` or `sync` with a file: the person runs them in a terminal.
  The lists of agents and of drawers still run for the owner.
- Only the person opens a house: `kioku admin init`, `kioku admin install` and `kioku setup` refuse to open one while
  `KIOKU_AGENT` is set, also with the name of the owner. `kioku setup --list` asks for the owner as the others do.
- `kioku close --proof` answers the same for a memory of the personal drawer that the agent may not read as for one that
  is not there.
- `kioku history <task>` tells what happened by its hours, also when it came from another machine.
- `kioku-mcp` asks a client that knows `anthropic/alwaysLoad` to load the tools of every day without being asked: every
  tool but `memory_jot`, `memory_park_task` and `memory_close_session`.

## 0.1.0

- The first version that is handed out: the `kioku` program and the `kioku-mcp` server for assistants.
- Memories kept in drawers, never edited or deleted: a new one replaces the old one, which stays with who, when and
  why.
- Tasks with their whole cycle, the map of things and the search by words.
- Closing a task as done with a commit proof requires 7 to 64 hexadecimal digits and checks that the commit exists
  unambiguously in the git repository of the task's drawer, whether or not the task has `--done-when`.
- The installer for eleven AI tools on Linux and macOS and eight on Windows (Claude Code, Claude Desktop, Antigravity,
  OpenCode, Codex, Gemini CLI, VS Code and Devin; with hooks in Claude Code, Antigravity, OpenCode and Codex):
  `kioku admin install` shows what it would write, and writes it with `--yes`.
- `install.sh` puts both programs on 64-bit Linux (x86_64 and aarch64, including inside Windows WSL2) and macOS
  (universal arm64 and x86_64, ad-hoc signed) with one line, and `install.ps1` puts `kioku.exe` and `kioku-mcp.exe` on
  64-bit Intel or AMD Windows (`%USERPROFILE%\.local\bin`, user `Path` in `HKCU\Environment`, no admin rights), after
  checking the SHA-256 sum of the package; releases also carry the Homebrew formula `kioku.rb`.
- Linux on 64-bit ARM has a static package of its own, `kioku-linux-aarch64.tar.gz`, which `install.sh` picks on that
  processor; macOS has a universal package, `kioku-macos-universal.tar.gz`; Windows x86_64 has
  `kioku-windows-x86_64.zip`.
- On Windows, drawer folders and task-close file proofs accept drive paths (`C:\...`, `C:/...`) and UNC paths
  (`\\server\share\...`, migration `0022`); Antigravity is detected at `%LOCALAPPDATA%\agy\bin\agy.exe` with `call`
  quoting for `cmd.exe /c` hooks and PowerShell env syntax in `pre-tool-use`; OpenCode is detected at
  `%USERPROFILE%\.config\opencode` with slash-normalized rule paths; and Claude Code reads
  `C:\Program Files\ClaudeCode\managed-settings.json` and `CLAUDE_CODE_SESSION_ID`.
- On macOS, the process-to-session pointer reads `/bin/ps` (no `/proc`, no `unsafe`), and the Claude Code compact-window
  hook reads `/Library/Application Support/ClaudeCode/managed-settings.json` by default.
- OpenCode detection, install and sync respect `OPENCODE_CONFIG_DIR` and absolute `XDG_CONFIG_HOME` paths, and
  `kioku-mcp` reads `params._meta["ai.opencode/sessionID"]` when no explicit `session` argument is passed.
- `kioku admin detect` also says, in `note:` lines, when the settings of a tool already have another memory set up,
  by a server, a hook or a plugin. It reads only the settings of the tools: it never opens, starts or changes the
  other memory.
- After a whole `kioku admin uninstall`, the line of the copies gives the command that removes the whole folder of the
  installer, copies and lock, so that nothing of the installer is left once the copies are removed.
- The hooks have no syntax of a shell in front of the program: `kioku hook` takes who calls in `--agent` and the house
  in `--home`, Claude Code starts the program with its words, Antigravity gets the program and the house in double
  quotes, and the house is not written when it is the home folder. A path with a space now fits, and a hook no longer
  answers by itself when the program is missing: run `kioku admin uninstall` before taking the program away.
- `kioku setup` puts Kioku in every tool that it finds, with nothing asked: the memory in the home folder, the user of
  the system as its owner and one agent, `assistant`, in every tool. It says what it did in plain words. On Linux, hooks
  are written in Claude Code, Antigravity, OpenCode and Codex, all measured with the real tools on Linux (Codex runs its
  hooks once approved with `/hooks`). On macOS,
  `kioku setup` writes the same hooks for all four tools (tests run on GitHub macOS runners; no live conversation has
  been seen on a Mac yet). On Windows, `kioku setup` writes hooks for OpenCode 2.x (measured in a live conversation on
  Windows 11 with OpenCode 2.6.4) and Claude Code (`SessionStart`, `UserPromptSubmit` and `SessionEnd` hooks observed
  firing with `claude.exe 2.1.353` without an account; no live model conversation or tool-turn/stop/compact hooks
  observed on Windows) and Antigravity (the lines of `hooks.json` were run through `cmd.exe`, the interpreter its
  documentation names for Windows; `agy.exe` stops at sign-in before firing a hook, so none was seen fired by it), while
  Codex stays on MCP until its Windows hooks are measured. The
  other tools reach the memory when the agent asks for it. A tool whose settings
  have a problem that is seen before anything is written is left as it was and the others are connected; its line says
  why, and the command ends with status 1. `kioku setup --list` says where the memory is and each setting that changed,
  with its copy, or before setup the plan of what it would change; `kioku setup --undo` takes Kioku out of every tool,
  turns their own memory on again and keeps the memory and the copies. `kioku setup --other` shows the lines that
  connect a tool Kioku does not know, with the whole path of `kioku-mcp`, since a desktop application does not have the
  folder of the program in its `PATH`. When a write fails after the first one, `kioku setup` puts everything back as
  `admin install` does and says it in plain words: the tool, the cause (read-only, changed while Kioku was writing, the
  disk is full) and that everything is back, with no path unless a setting could not be put back. Run from programs in
  another folder than the one that set Kioku up, `kioku setup` brings the settings that it put to the programs that run
  now, as `kioku admin sync --yes` does, names the new folder and ends with 0; it no longer says that the person changed
  them by hand.
- `kioku setup` and `kioku admin install` (when `opencode` is found) check `opencode --version` before writing OpenCode
  settings. OpenCode 1.1.50+ in 1.x gets the server under `mcp.kioku`, the rules file and its V1 plugin at
  `plugins/kioku.js` (on Linux and macOS for `setup`, level 2, works on its own; measured 4 of 4 on 1.19.6 on Linux,
  and 1.1.50 is the first 1.x release with both hooks, checked in the binary); OpenCode 1.x below 1.1.50 gets
  `mcp.kioku` and the rules file without a plugin (level 1, works when asked); OpenCode 2.x gets `mcp.servers.kioku`,
  the rules file and its V2 plugin at `plugins/kioku/index.js`; an OpenCode whose version cannot be read or is outside
  1.x and 2.x is left untouched (`kioku setup` reports `not connected`, connects the other tools and ends with status
  1; `kioku admin install` refuses without writing anything). `kioku admin detect` and `kioku admin install` also look
  for another memory under the 1.x keys `mcp` and `plugin`, and `kioku setup` and `kioku admin sync` update a 1.x setup
  (with or without `plugins/kioku.js`) when the programs move.
- `kioku admin detect` has a state `program-only`, for a tool of which only a program with a name that other programs
  have too was found (`grok` for Cursor, `pi` for Pi): without its folder of settings the tool is not taken as found, and
  `kioku setup` does not connect it.
- A `kioku hook` line that is not understood, such as an option that the program does not know, ends with status 1 and
  never with 2, which in Claude Code would refuse the message of the person.
- In a house with no drawer of a repository, `kioku brief` from a folder that is not the root of the house says
  `no drawer holds this folder` where it said `from the root of the house`; it still opens the drawer of the root.
- The install line is the whole install: after putting the two programs, `install.sh` runs `kioku setup` from the home
  folder and ends with its status, so nobody has to type a command that the terminal does not know yet. `KIOKU_NO_SETUP`,
  set to anything, keeps the line to the two programs, for a house that `kioku admin install` sets up.
- After the install line, a new terminal knows `kioku`. When the folder of the programs is not in `PATH`, `install.sh`
  adds the line that puts it there to the profile of the shell that `SHELL` names, between `# kioku-managed begin` and
  `# kioku-managed end`: `~/.zshrc`, `~/.bashrc` (Linux), `~/.bash_profile` / `~/.bash_login` / `~/.profile` (macOS), or
  `~/.config/fish/conf.d/kioku.fish`. It does not write it twice, the last line says to open a new terminal, and
  `KIOKU_NO_PATH`, set to anything, leaves the profile as it is. To take it away, delete the three lines from the
  profile (or the fish file).
- `kioku import <file>` previews and imports active memories from Engram (`0.1.0` and `0.2.0`), `claude-mem`,
  `@modelcontextprotocol/server-memory` (`memory.jsonl`), and Kioku's own `kioku-import.jsonl` format (version 1). It
  previews by default without touching the database, writes in a single transaction with `--yes`, preserves original
  timestamps, skips superseded, deleted, and summary records with exact counts, stays idempotent across re-runs (even
  after superseding an imported memory or renaming a project), and lists exact `kioku admin drawer add` commands for
  unmapped projects instead of creating drawers behind the person's back. `kioku setup` also detects `beads`,
  `basic-memory`, and `supermemory` alongside earlier tools and prints one deduplicated import hint per detected memory.
- `kioku setup` and `kioku setup --list` warn when a connected tool's user-wide instruction file (`CLAUDE.md` for Claude
  Code, `GEMINI.md` for Antigravity, `AGENTS.md` for OpenCode) still names another memory (`engram`, `claude-mem`,
  `basic-memory`, `supermemory`, `mem0`, or `beads`, excluding plain `memory`), naming the file, the memory found and
  what to do, without editing the file.
- Reading the `personal` drawer now requires the same permission as writing it (`--personal`, or being the owner):
  agents without that permission and workers are refused on every CLI and `kioku-mcp` read path (`show`, `search`,
  `thing`, `brief`, `list`, `history`, `ladder`, `describe`, `duplicates`, `review`, `idle`, `common`, and `dispute`)
  with a message naming the cause and remedy, and plain searches no longer show a personal-drawer count hint to them.
- When `kioku setup` leaves a tool untouched because its settings path cannot be written, its line now names the locked
  path and tells the person what to do: fix the path and run `kioku setup` again, or run `kioku admin hookup <tool>
  --agent assistant` (for Claude Code, Antigravity, and OpenCode) or `kioku setup --other` (for the rest) to paste the
  settings by hand.
- `kioku admin agent allow <name> --personal` and `kioku admin agent revoke <name> --personal` grant and revoke
  personal-drawer permission on an existing agent without re-registering it or removing what it saved (migration `0023`
  keeps every other `agent` column immutable and enforces at the database level that workers cannot gain `--personal`
  and the owner cannot lose it). Personal-drawer read and write refusals now give regular agents the exact command
  `ask the owner to run 'kioku admin agent allow <name> --personal'`, and never offer it to a worker.
