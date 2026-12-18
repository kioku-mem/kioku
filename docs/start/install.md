# Install

Put Kioku on a Mac or on a 64-bit Linux of Intel, AMD or ARM, and in the AI tools of the computer, with one line.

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
| bash on Linux | `~/.bashrc` |
| bash on a Mac | `~/.bash_profile`, or the `~/.bash_login` or `~/.profile` that bash reads instead when there is no `~/.bash_profile` |
| fish | `~/.config/fish/conf.d/kioku.fish`, a file of its own |

These are the lines for zsh and bash, with the folder `~/.local/bin`:

```sh
# kioku-managed begin
export PATH="$HOME/.local/bin:$PATH"
# kioku-managed end
```

For fish the middle line is `set -gx PATH "$HOME/.local/bin" $PATH`. A profile that already has the lines is not
written again. When the profile is a link, the lines go through the link and the installer names the file it leads to.
To take them away, delete the three lines, or for fish the whole file.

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
Start menu, select `Path`, and delete the folder from it. When the `Path` of the user cannot be read or written, when the
folder has a `;`, and when `KIOKU_NO_PATH` is set, it is left as it is, and the last line says that the folder is not in
`PATH`.

The line starts a PowerShell of its own for the installer, so a failure ends that one and leaves open the window it was
typed in.

`KIOKU_DOWNLOAD_URL`, `KIOKU_INSTALL_DIR`, `KIOKU_NO_SETUP` and `KIOKU_NO_PATH` work as they do for `install.sh`. The folder in
`KIOKU_INSTALL_DIR` has to be under the user's folder (`USERPROFILE`), where other users cannot write: any other folder
is refused, and nothing is installed.

On Windows `kioku setup` knows six tools: Claude Code, Claude Desktop, Codex, Gemini CLI, VS Code and Devin. It writes
no hooks there, so each of them reaches the memory when the agent asks for it. Cursor, Antigravity, OpenCode, Kiro and
Pi are not looked for on Windows: where they keep their settings there is not in their documentation, or has not been
measured. `kioku setup --other` shows the lines to paste in one of them. Every path that Kioku writes in a setting or shows has `/` where
Windows writes `\`, and Windows reads it as the same path.

The line and the programs were tried on Windows 11 with PowerShell 5.1, from a terminal with administrator rights, with
programs built from this code on another machine. The package that the build workflow makes, a user without those
rights and PowerShell 7 have not been tried yet. The tests of the programs do not run on Windows.

On Windows `kioku admin hookup` and `kioku admin install` do not check the owner and the permissions of the program and
of its folders: they trust it because it is under the user's folder (`USERPROFILE`) or under Program Files, and they say
so in a `note:` line (see [Hookup](../reference/hookup.md)).

## The systems

Each release has one package for each system it is built for, with both programs inside, and `checksums.txt`, which
holds the SHA-256 sum of each package:

| System | Package |
|---|---|
| macOS | `kioku-macos-universal.tar.gz` |
| Linux, 64-bit Intel or AMD | `kioku-linux-x86_64.tar.gz` |
| Linux, 64-bit ARM | `kioku-linux-aarch64.tar.gz` |
| Windows, 64-bit Intel or AMD | `kioku-windows-x86_64.zip` |

`install.sh` picks the Linux package by what `uname -m` says: `x86_64` or `amd64`, and `aarch64` or `arm64`.
`install.ps1` takes the package of Windows. The `.zip` holds `kioku.exe` and `kioku-mcp.exe`.

## By hand

On Linux, download the package of the processor and `checksums.txt` from the newest release into one folder, check the
sum, unpack the package and put both programs in a folder that is in `PATH`. On Intel or AMD:

```sh
sha256sum --check --ignore-missing checksums.txt
tar -xzf kioku-linux-x86_64.tar.gz
mkdir -p "$HOME/.local/bin"
mv kioku kioku-mcp "$HOME/.local/bin/"
```

```text
kioku-linux-x86_64.tar.gz: OK
```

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
3. Delete `kioku` and `kioku-mcp` from the folder of the programs (`~/.local/bin`, or on Windows
   `%USERPROFILE%\.local\bin`), and take that folder out of `PATH`: the three lines of the profile, or on Windows the
   folder in the `Path` of the user (see above).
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
