# Kioku

Kioku is a memory store for AI assistants, written in Rust. It is being rebuilt on top of SQLite.

This repository is at its first stage: the workspace, the checks that run before every commit, and a program that
answers `kioku --version`. There are no memory features yet.

## Layout

| Path | What it is |
|---|---|
| `crates/kioku-core` | The library. It only reports its version for now. |
| `crates/kioku-cli` | The `kioku` program. |
| `xtask` | The repository checks, written with the standard library only. |
| `.githooks` | Git hooks that call the checks before a commit is accepted. |

## Build and run

```
cargo build --release
./target/release/kioku --version
```

The stable Rust toolchain is required (see `rust-toolchain.toml`).

## Checks

```
cargo xtask check                 # every check, none skipped
cargo xtask check-message <file>  # the commit message check
```

Each check prints one line that starts with `ok`, `FAIL`, `warn` or `skip` followed by its id, and the details
needed to fix it. The command exits with 1 when any check fails.

See `CONTRIBUTING.md` for how to turn the hooks on and how the checks work.
