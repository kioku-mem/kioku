# Install

Put Kioku on 64-bit Linux (Intel, AMD or ARM), macOS (Apple Silicon or Intel), or 64-bit Windows (Intel or AMD), and in
the AI tools of the computer, with one line.

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | sh
```

On Windows, use the PowerShell line in [Windows](#windows) below.

## What the installer does

`install.sh` downloads the package of the system and `checksums.txt` from the newest release, checks the SHA-256 sum
of the package, and puts `kioku` and `kioku-mcp` in `~/.local/bin`, with permission to run. When the sum is not the one
in `checksums.txt`, nothing is installed and it exits with 1. On a system that has no package it says so, downloads
nothing and exits with 1.

Then it runs `kioku setup` from the home folder, and nothing is asked: the memory goes in the home folder, every AI tool
that is found is connected, and the text says what was done (see [`setup`](../reference/commands.md#setup)). The
installer ends with the status of `kioku setup`, which is 1 when a tool was left as it was. When a tool is left because
its settings cannot be written, its line names the locked path and tells how to fix it and re-run `kioku setup`, or run
`kioku admin hookup <tool> --agent assistant` (for Claude Code, Antigravity, OpenCode, or Codex) or `kioku setup --other` (for
the rest) to paste the settings by hand. When a connected tool's
user-wide instruction file (`CLAUDE.md` for Claude Code, `GEMINI.md` for Antigravity, or `AGENTS.md` for OpenCode and Codex) still
names another memory, `kioku setup` and `kioku setup --list` warn with the file, the memory found and what to do,
without editing the file. `kioku setup --undo` takes
Kioku out of the tools again, and keeps the memory.

The line can run again, also with the programs in another folder (another `KIOKU_INSTALL_DIR`, or a package that puts
them elsewhere). When the tools still start the programs of the other folder, `kioku setup` writes again the settings
that it put, so that they start the programs that run now, keeps a copy of each file as for any change, and its first
line names the new folder. A setting that you changed by hand is left as it is, and its line says so.

Four variables change what it does:

- `KIOKU_INSTALL_DIR`: the folder for the two programs, instead of `~/.local/bin`.
- `KIOKU_DOWNLOAD_URL`: the address to download from, instead of the newest release: a folder that holds the package
  and `checksums.txt`.
- `KIOKU_NO_SETUP`, set to anything: only the two programs are put, and the last line gives the command that sets Kioku
  up. This is the way for a house in a folder of your choice, which `kioku admin install` sets up (see
  [Connect the AI tools](../guides/connect-tools.md)).
- `KIOKU_NO_PATH`, set to anything: the profile of the shell is left as it is.

This is a run with the package in a folder of the machine, on a Linux that has Claude Code and Cursor, whose shell is
bash and where `~/.local/bin` is not in `PATH`:

```sh
KIOKU_DOWNLOAD_URL="file://$HOME/release" sh install.sh
```

```text
kioku install: downloading kioku-linux-x86_64.tar.gz from file:///srv/user/release
kioku install: installed kioku and kioku-mcp in /srv/user/.local/bin

Kioku is set up.

Claude Code: connected. The memory works on its own.
Cursor: connected. The memory works when the agent asks for it.

The memory of Claude Code itself is now off, so the two do not get mixed.
A copy of every setting that changed is kept.
To see what changed: kioku setup --list
To undo all of it: kioku setup --undo

Restart your tools and say hello.

kioku install: /srv/user/.bashrc now puts /srv/user/.local/bin in PATH
kioku install: open a new terminal and kioku works there; in this one, write /srv/user/.local/bin/kioku where the text says kioku
```

## The folder of the programs in PATH

When the folder of the programs is not in `PATH`, the installer adds three lines to the profile of your shell, so that
a new terminal finds `kioku`. The shell is the one that `SHELL` names:

| Shell | Profile |
|---|---|
| zsh | `~/.zshrc`, or `$ZDOTDIR/.zshrc` when `ZDOTDIR` is set |
| bash | `~/.bashrc` on Linux; `~/.bash_profile` on macOS (or `~/.bash_login` or `~/.profile` when one already exists) |
| fish | `~/.config/fish/conf.d/kioku.fish`, a file of its own |

These are the lines for zsh and bash, with the folder `~/.local/bin`:

```sh
# kioku-managed begin
export PATH="$HOME/.local/bin:$PATH"
# kioku-managed end
```

For fish the middle line is `set -gx PATH "$HOME/.local/bin" $PATH`. A profile that already has the lines is not
written again. When the profile is a link, the lines go through the link and the installer names the file it leads to.
To take them away, delete the three lines, or for fish the whole file. Desktop applications on macOS do not read shell
profiles, so `PATH` changes apply to terminals only; Kioku writes the full path of `kioku` and `kioku-mcp` into each
tool's settings so desktop tools still find them.

The terminal where the line ran does not know `kioku` yet: the last line says to open a new terminal, and gives the full
path to write in the one that is open. Nothing is written, and the last line says that the folder is not in `PATH`, when
the shell is another one, when the profile is there but is not a file that can be read and written, when its lines of
Kioku put another folder in `PATH` (an install before this one, to another folder), when the folder has a `"`, a `$`, a
backslash or a backquote, and when `KIOKU_NO_PATH` is set.

## Windows

On a 64-bit Windows of Intel or AMD, run this line in PowerShell:

```powershell
powershell -NoProfile -Command "irm https://raw.githubusercontent.com/kioku-mem/kioku/main/install.ps1 | iex"
```

`install.ps1` does what `install.sh` does: it downloads `kioku-windows-x86_64.zip` and `checksums.txt` from the newest
release, checks the SHA-256 sum of the package, puts `kioku.exe` and `kioku-mcp.exe` in `%USERPROFILE%\.local\bin`, and
runs `kioku setup` from the folder of the user. It asks for no administrator rights. When the sum is not the one in
`checksums.txt`, nothing is installed and it exits with 1. On a Windows of another processor it says so, downloads
nothing and exits with 1.

When the folder of the programs is not in `PATH`, it adds the folder at the end of the `Path` of the user, the one in
the registry key `HKEY_CURRENT_USER\Environment`; the `Path` of the machine is left as it is. A `Path` that already holds
the folder is not written again. The last line says to open a new terminal, and gives the full path of `kioku.exe` to
write in the one that is open. To take the folder away, open "Edit environment variables for your account" from the
Start menu, select `Path`, and delete the folder from it. When the `Path` of the user cannot be read or written, when
the folder has a `;`, and when `KIOKU_NO_PATH` is set, it is left as it is, and the last line says that the folder is
not in `PATH`.

The line starts a PowerShell of its own for the installer, so a failure ends that one and leaves open the window it was
typed in.

`KIOKU_DOWNLOAD_URL`, `KIOKU_INSTALL_DIR`, `KIOKU_NO_SETUP` and `KIOKU_NO_PATH` work as they do for `install.sh`. The
folder in `KIOKU_INSTALL_DIR` has to be under the user's folder (`USERPROFILE`), where other users cannot write: any
other folder is refused, and nothing is installed.

On Windows `kioku setup` knows eight tools: Claude Code, Claude Desktop, Antigravity, OpenCode, Codex, Gemini CLI, VS
Code and Devin. For OpenCode 2.x, Claude Code and Antigravity, `kioku setup` writes their hooks or plugin, rules and
MCP server (level 2, works on its own). The lines that Antigravity gets in `hooks.json` were run through `cmd.exe`, the
interpreter its documentation names for Windows; `agy.exe` stops at Google sign-in before firing a hook, so none was
seen fired by `agy.exe` itself, and which shell it gives the agent for its commands was not measured. Cursor, Kiro and
Pi are not looked for on Windows yet: `kioku setup --other` shows the lines to paste in one of them. Every path that Kioku
writes in a setting or shows has `/` where Windows writes `\`, and Windows reads it as the same path.

**What was measured on Windows.** On Windows 11 (x86_64): `install.ps1` and `kioku setup` (first run, idempotent second
run, `--list`, `--undo`) were measured in Windows PowerShell 5.1 (with `ExecutionPolicy = Restricted`), PowerShell 7,
and a standard local user account without administrator rights; OpenCode 2.6.4 ran a live conversation with the Kioku
plugin, rules and `kioku-mcp.exe` and retrieved a saved memory; Claude Code 2.1.353 registered and connected
`kioku-mcp.exe` (`claude mcp get kioku` reported `Connected`), fired `SessionStart` (delivering `additionalContext`),
`UserPromptSubmit` and `SessionEnd` hooks with status 0 without an account, carried `CLAUDE_CODE_SESSION_ID` to both
`kioku.exe` and `kioku-mcp.exe`, and continued without hanging when `kioku.exe` was missing; and Antigravity 1.6.1 was
detected at `%LOCALAPPDATA%\agy\bin\agy.exe` with its `hooks.json` (`call "..."`) commands verified directly through
`cmd.exe /c`. Not yet measured on Windows: a live model conversation in Claude Code on Windows, the Claude Code hooks
that require a model turn (`PostToolBatch`, `Stop`, and `SessionStart` on `compact`), hook firing or a live conversation
in Antigravity (`agy.exe` stops at Google sign-in), which shell Antigravity's `run_command` uses on Windows, OpenCode
1.x, and Windows ARM64.

On Windows `kioku admin hookup` and `kioku admin install` do not check the owner and the permissions of the program and
of its folders: they trust it because it is under the user's folder (`USERPROFILE`) or under Program Files, and they say
so in a `note:` line (see [Hookup](../reference/hookup.md)).

## Windows with WSL2

Inside a WSL2 Linux distribution, install Kioku with the Linux line (`install.sh`), not `install.ps1`. Kioku runs
there as a native Linux binary, uses the Linux settings paths (`~/.claude`, `~/.gemini/config`, `~/.config/opencode`),
and connects the tools installed inside WSL2.

Keep the Kioku binaries, the house (`.kioku`), and your repositories inside the WSL2 Linux filesystem (for example
under `~/`), not under `/mnt/c/`: crossing into `/mnt/c/` goes through a network filesystem that is slower and breaks
file watching. When Claude Code Desktop on Windows runs a session inside WSL2, the Claude Code process and its hooks
execute inside the distribution, so Kioku must be installed inside WSL2. OpenCode V2 and Antigravity CLI do not have
separate WSL2 documentation; when installed as Linux binaries inside WSL2, they follow the same Linux setup.

## The systems

Each release has one package for each system it is built for, with both programs inside, and `checksums.txt`, which
holds the SHA-256 sum of each package:

| System | Package |
|---|---|
| Linux, 64-bit Intel or AMD | `kioku-linux-x86_64.tar.gz` |
| Linux, 64-bit ARM | `kioku-linux-aarch64.tar.gz` |
| macOS, Apple Silicon or Intel (universal) | `kioku-macos-universal.tar.gz` |
| Windows, 64-bit Intel or AMD | `kioku-windows-x86_64.zip` |

`install.sh` picks the package by what `uname -s` and `uname -m` say: Linux on `x86_64` / `amd64` or `aarch64` /
`arm64`, and macOS on `arm64` or `x86_64`. `install.ps1` downloads `kioku-windows-x86_64.zip` on 64-bit Intel or AMD
Windows (it holds `kioku.exe` and `kioku-mcp.exe`). Releases also carry `kioku.rb` for Homebrew.

**macOS signing and what was measured.** The macOS universal binaries are ad-hoc signed (required on Apple Silicon) and
not notarized with an Apple Developer ID certificate. Installing through `curl | sh` or Homebrew does not add the
`com.apple.quarantine` attribute, so Gatekeeper lets them run. Downloading `kioku-macos-universal.tar.gz` in a web
browser adds `com.apple.quarantine`, which Gatekeeper blocks until you remove that attribute or install via `curl | sh`
or Homebrew. On macOS, the workspace tests, package verification and real-tool setup checks run on GitHub macOS runners,
and the hooks are the same as on Linux; no live conversation has been seen on a Mac yet.

## By hand

Download the package of the system and `checksums.txt` from the newest release into one folder, check the sum, unpack
the package and put both programs in a folder that is in `PATH`. On Linux (Intel or AMD):

```sh
sha256sum --check --ignore-missing checksums.txt
tar -xzf kioku-linux-x86_64.tar.gz
mkdir -p "$HOME/.local/bin"
mv kioku kioku-mcp "$HOME/.local/bin/"
```

```text
kioku-linux-x86_64.tar.gz: OK
```

On macOS, check `kioku-macos-universal.tar.gz` with `shasum -a 256 -c --ignore-missing checksums.txt` (or compare
`shasum -a 256 kioku-macos-universal.tar.gz` against `checksums.txt`) and unpack `kioku-macos-universal.tar.gz`. If you
downloaded the archive with a web browser and Gatekeeper blocks the binaries, either download with `curl` / `install.sh`
or clear the quarantine attribute on the unpacked `kioku` and `kioku-mcp` files (`xattr -d com.apple.quarantine`).

On Windows, check `kioku-windows-x86_64.zip` with `Get-FileHash kioku-windows-x86_64.zip -Algorithm SHA256` against
`checksums.txt`, unpack it with `Expand-Archive kioku-windows-x86_64.zip -DestinationPath "$env:USERPROFILE\.local\bin"`,
and put `%USERPROFILE%\.local\bin` in your user `Path`.

## Native agent plugins

When `kioku` and `kioku-mcp` are already installed and on `PATH` (on Linux, macOS, or Windows), you can also register the
`kioku-mcp` server through each tool's native plugin manager:

- **Antigravity (`agy`):** `agy plugin install https://github.com/kioku-mem/kioku` (uses `plugin.json`, `mcp.json` for
  Agent Plugins 1.0, and `mcp_config.json` when the spec flag is off; validated with `agy plugin validate . --strict`).
- **Claude Code (`claude`):** `/plugin install kioku --marketplace kioku-mem/kioku` (uses `.claude-plugin/plugin.json`,
  `.claude-plugin/marketplace.json`, and `.mcp.json`; validated with `claude plugin validate --strict .`).
- **Codex (`codex`):** `codex plugin marketplace add kioku-mem/kioku` followed by `codex plugin add kioku --marketplace kioku` (uses
  `.agents/plugins/marketplace.json`, `plugin.json`, and `mcp.json`; tested with `codex plugin list --json --available` and
  `codex mcp list`).
- **OpenCode:** OpenCode has no separate repository manifest format; `kioku setup` writes its native plugin and MCP
  configuration directly, and bridges such as `opencode-agent-plugins` can consume the root `plugin.json` and `mcp.json`.

These manifests do not compile or download the Rust binaries and do not install lifecycle hooks: install the binaries first
with `install.sh` / `install.ps1` (or Homebrew / a release archive), and run `kioku setup` when you want automatic hooks.

## Check it

```sh
kioku --version
```

```text
kioku 0.2.1
```

## Take Kioku away

`kioku setup --undo` takes Kioku out of every tool and turns the own memory of each tool on again. It keeps the memory,
the copies of your settings, the two programs and the lines of the profile, so four steps take away all of it:

1. Run `kioku setup --list` and write down the folder of the memory and the folder of the copies that it says.
2. Run `kioku setup --undo`.
3. Delete `kioku` and `kioku-mcp` from the folder of the programs (`~/.local/bin`, or `%USERPROFILE%\.local\bin` for
   `kioku.exe` and `kioku-mcp.exe` on Windows), and take that folder out of `PATH`: the three lines of the shell profile
   on Linux and macOS, or the user `Path` in "Edit environment variables for your account" on Windows.
4. Delete the folder of the copies. Delete the folder of the memory only when you want to lose what it saved: this
   cannot be undone.

A house that `kioku admin install` set up is taken away with `kioku admin uninstall` (see
[Uninstall and sync](../guides/uninstall-and-sync.md)).

## Next

- Restart your AI tools and say hello: the agent has the memory.
- [A first session](first-session.md) opens a house of its own in the terminal, saves a memory and runs a task.
- [Connect the AI tools](../guides/connect-tools.md) sets up a house in a folder of your choice, with
  `kioku admin install`.
- To build the programs from the code, see [CONTRIBUTING.md](../../CONTRIBUTING.md).
