# Changelog

What changed in each version of Kioku for somebody who uses it, the newest first. No version is handed out without
its section here: a check of the repository refuses a workspace version that has none, and the notes of each release
are its section.

## 0.1.0

- The first version that is handed out: the `kioku` program and the `kioku-mcp` server for assistants.
- Memories kept in drawers, never edited or deleted: a new one replaces the old one, which stays with who, when and
  why.
- Tasks with their whole cycle, the map of things and the search by words.
- The installer for Claude Code, Antigravity and OpenCode: `kioku admin install` shows what it would write, and
  writes it with `--yes`.
- `install.sh` puts both programs on a Mac or on a 64-bit Linux with one line, after it checks the sum of the
  package.
- Linux on 64-bit ARM has a static package of its own, `kioku-linux-aarch64.tar.gz`, which `install.sh` picks on that
  processor.
- Each release carries `kioku.rb`, a Homebrew formula for that version with the address and the sum of each package.
