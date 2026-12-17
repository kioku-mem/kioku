# Install

Put the two programs, `kioku` and `kioku-mcp`, on a Mac or on a 64-bit Linux of Intel, AMD or ARM.

```sh
curl -fsSL https://raw.githubusercontent.com/kioku-mem/kioku/main/install.sh | sh
```

## What the installer does

`install.sh` downloads the package of the system and `checksums.txt` from the newest release, checks the SHA-256 sum
of the package, and puts `kioku` and `kioku-mcp` in `~/.local/bin`, with permission to run. When the sum is not the one
in `checksums.txt`, nothing is installed and it exits with 1. On a system that has no package it says so, downloads
nothing and exits with 1. At the end it says which command to run next.

Two variables change where it works:

- `KIOKU_INSTALL_DIR`: the folder for the two programs, instead of `~/.local/bin`.
- `KIOKU_DOWNLOAD_URL`: the address to download from, instead of the newest release: a folder that holds the package
  and `checksums.txt`.

This is a run with the package in a folder of the machine, on a Linux where `~/.local/bin` is not in `PATH`:

```sh
KIOKU_DOWNLOAD_URL="file://$HOME/release" sh install.sh
```

```text
kioku install: downloading kioku-linux-x86_64.tar.gz from file:///srv/user/release
kioku install: installed kioku and kioku-mcp in /srv/user/.local/bin
kioku install: /srv/user/.local/bin is not in PATH; add it there, or call the programs by their full path
kioku install: next, from the folder that will hold the memory: /srv/user/.local/bin/kioku admin detect
```

## Windows

On a 64-bit Windows of Intel or AMD, run this line in PowerShell:

```powershell
powershell -NoProfile -Command "irm https://raw.githubusercontent.com/kioku-mem/kioku/main/install.ps1 | iex"
```

`install.ps1` does what `install.sh` does: it downloads `kioku-windows-x86_64.zip` and `checksums.txt` from the newest
release, checks the SHA-256 sum of the package, and puts `kioku.exe` and `kioku-mcp.exe` in
`%USERPROFILE%\.local\bin`. It asks for no administrator rights and does not change `PATH`. When the folder is not in
`PATH`, it says so and gives the next command with the full path of `kioku.exe`. When the sum is not the one in
`checksums.txt`, nothing is installed and it exits with 1. On a Windows of another processor it says so, downloads
nothing and exits with 1.

The line starts a PowerShell of its own for the installer, so a failure ends that one and leaves open the window it was
typed in.

`KIOKU_DOWNLOAD_URL` and `KIOKU_INSTALL_DIR` work as they do for `install.sh`. The folder in `KIOKU_INSTALL_DIR` has to
be under the user's folder (`USERPROFILE`), where other users cannot write: any other folder is refused, and nothing is
installed.

The programs of Windows are built and checked by the build workflow, but they have not been tried on a real Windows
yet. On Windows `kioku admin hookup` and `kioku admin install` do not check the owner and the permissions of the
program and of its folders: they trust it because it is under the user's folder (`USERPROFILE`) or under Program Files,
and they say so in a `note:` line (see [Hookup](../reference/hookup.md)). The hooks they write are commands of `sh`.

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

## Next

- [A first session](first-session.md) opens a house and saves the first memory.
- [Connect the AI tools](../guides/connect-tools.md) puts the memory to work in Claude Code, Antigravity and OpenCode.
- To build the programs from the code, see [CONTRIBUTING.md](../../CONTRIBUTING.md).
