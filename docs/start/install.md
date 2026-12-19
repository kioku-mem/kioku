# Install

Put Kioku on 64-bit Linux (Intel, AMD or ARM) or macOS (Apple Silicon or Intel), and in the AI tools of the computer,
with one line. Windows is being built and has no release yet.

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | sh
```

## What the installer does

`install.sh` downloads the package of the system and `checksums.txt` from the newest release, checks the SHA-256 sum
of the package, and puts `kioku` and `kioku-mcp` in `~/.local/bin`, with permission to run. When the sum is not the one
in `checksums.txt`, nothing is installed and it exits with 1. On a system that has no package it says so, downloads
nothing and exits with 1.

Then it runs `kioku setup` from the home folder, and nothing is asked: the memory goes in the home folder, every AI tool
that is found is connected, and the text says what was done (see [`setup`](../reference/commands.md#setup)). The
installer ends with the status of `kioku setup`, which is 1 when a tool was left as it was. `kioku setup --undo` takes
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

`install.sh` picks the package by what `uname -s` and `uname -m` say: Linux on `x86_64` / `amd64` or `aarch64` /
`arm64`, and macOS on `arm64` or `x86_64`. Releases also carry `kioku.rb` for Homebrew.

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

## Check it

```sh
kioku --version
```

```text
kioku 0.1.0
```

## Take Kioku away

`kioku setup --undo` takes Kioku out of every tool and turns the own memory of each tool on again. It keeps the memory,
the copies of your settings, the two programs and the lines of the profile, so four steps take away all of it:

1. Run `kioku setup --list` and write down the folder of the memory and the folder of the copies that it says.
2. Run `kioku setup --undo`.
3. Delete `kioku` and `kioku-mcp` from the folder of the programs (`~/.local/bin`), and take that folder out of `PATH`:
   the three lines of the profile (see above).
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
