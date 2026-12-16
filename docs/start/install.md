# Install

Put the two programs, `kioku` and `kioku-mcp`, on a Mac or on a 64-bit Linux of Intel or AMD.

```sh
curl -fsSL https://raw.githubusercontent.com/OWNER/kioku/main/install.sh | sh
```

## The systems

Each release has one package for each system it is built for, with both programs inside, and `checksums.txt`, which
holds the SHA-256 sum of each package:

| System | Package |
|---|---|
| macOS | `kioku-macos-universal.tar.gz` |
| Linux, 64-bit Intel or AMD | `kioku-linux-x86_64.tar.gz` |

Windows and Linux on ARM are not built.

## By hand

On Linux, download `kioku-linux-x86_64.tar.gz` and `checksums.txt` from the newest release into one folder, check the
sum, unpack the package and put both programs in a folder that is in `PATH`:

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
