# Contributing

## Set up

Run these once in a fresh clone, before the first commit:

```
git config core.hooksPath .githooks
git config kioku.privateTerms /path/to/private-terms.txt
```

The first command turns the hooks on. The second declares the list of private terms (see below). Use the full
path of the file. The environment variable `KIOKU_PRIVATE_TERMS` does the same and wins over git config.

The value `none` skips the list. The output then says `skip private-list`; the other scans still run.

Tools needed: the stable Rust toolchain with clippy and rustfmt, `cargo-audit`, `cargo-deny` and, optionally,
`cargo-outdated`. Nothing else is installed or downloaded by the checks, except the list of known security flaws
and the package index that cargo itself uses.

## The list of private terms

The repository must not say who wrote it, on which machines, or for whom. The list of words that would give that
away is kept outside the repository, because the list itself would give it away. The repository carries only the
code that reads it.

Format, one entry per line:

- A word or phrase is a term. It matches whole words only, ignoring case.
- A line that starts with `#` and an empty line are ignored.
- `group: one two three` is a group of words. A line of text fails when it holds two or more different words of
  the same group.

A failure names the file and the line and says which entry of the list matched. It never prints the text found.

The same scan also rejects: a path inside a user's home folder, an e-mail address that is not on a reserved domain
(`.invalid`, `example.*`, `.test`), an IPv4 address that is not local or reserved for documentation, and any mark
that says an automated tool wrote or signed the text.

## What runs before a commit

`.githooks/pre-commit` writes what is staged to a scratch folder inside the git directory and runs
`cargo xtask check` there. It judges the staged files, not the working folder: a bad file that is staged is
refused even when the folder holds a fixed copy. `.githooks/commit-msg` runs `cargo xtask check-message`.

| Id | Refuses |
|---|---|
| `format` | Code that rustfmt would change. The default style is used; a `rustfmt.toml` is refused. |
| `lint` | Any warning from clippy or the compiler, in every package and target. |
| `tests` | A failing test. |
| `advisories` | A dependency with a known security flaw (`cargo audit`). |
| `deny` | What `cargo deny` refuses: sources, banned crates, licenses, abandoned crates. Also a direct dependency with no row in `DEPENDENCIES.md`. |
| `private` | Private terms, home paths, addresses and author marks, in file contents and file names. |
| `ascii` | A letter outside ASCII in any text file, except under a folder named `fixtures`. |
| `size` | A Rust file with more than 300 lines before its test module, or more than 800 lines in total. In a `tests` folder only the 800 cap applies. Every line counts. |
| `cheats` | An ignored test, or code that stands in for real code. |
| `message` | A commit message with a letter outside ASCII, an author mark, a co-author line or a private term. |
| `toolchain` | A channel other than stable, or `RUSTC`, `RUSTC_WRAPPER` or `RUSTFLAGS` set. |
| `manifest` | A root manifest with code, missing lint settings, or overridden profile checks. |
| `lockfile` | A missing, untracked or out-of-date `Cargo.lock`. |
| `main-thin` | A `main.rs` that holds more than `main`. |
| `changelog` | A workspace version with no section in `CHANGELOG.md`, or with a section that says nothing. |
| `outdated` | Only warns, and only when there are dependencies. |

If the list of security flaws cannot be refreshed, the copy already on disk is used and the output says so. With
no copy at all the check fails.

## Rules for code

- Everything is English and ASCII: names, comments, messages, documents and commit messages. Test data in other
  languages goes under a folder named `fixtures`.
- A comment says what the code does and nothing else.
- No `unsafe`. No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or `dbg!` outside tests.
- No direct indexing and no plain arithmetic that can overflow; use `get`, `checked_*` or `saturating_*`.
- Release builds keep overflow checks on.
- Tests of the whole program run the executable from outside, under `tests/`. Unit tests sit in a `tests` module at
  the end of the file they test.
- Tests do not use the network or the private list. A tool that runs outside programs is tested with a double.
- Write the test first and see it fail before writing the code.
- Patterns that a check searches for, and the bad text in tests, are built at run time from pieces, so no file in
  the repository contains text that its own check refuses.

## The page of the commands

`docs/reference/commands.md` is written from the tables that `kioku help` answers from, and a test of `kioku-cli`
compares the two: a command that changes without its page fails the `tests` check. Do not edit the page. After
changing a command, write it again:

```
KIOKU_WRITE_REFERENCE=1 cargo test -p kioku-cli help_page
```

## The list of changes

`CHANGELOG.md` has one section for each version, the newest first, under a heading `## <version>`; a date may follow
the version after a space. A section ends at the next line that starts with `## `, so a heading inside a section goes
one level down (`###`). The `changelog` check refuses a workspace version that has no section, so the version in
`Cargo.toml` is raised in the same commit that writes its section. Write there what changes for somebody who uses the
program, when the change is made and not on the day of the release.

`cargo xtask release-notes` prints the section of the workspace version, alone, for the notes of the release. With a
tag after it, it refuses a tag that is not `v` and the workspace version.

## Handing out a version

A version is handed out by its tag. With the workspace version raised and its section written, tag the commit
`v<version>` and push the tag. `.github/workflows/release.yml` does the rest: it refuses a tag that is not the
workspace version or has no section, calls the build workflow, which builds both programs for macOS and for Linux and
runs the tests, packs `kioku` and `kioku-mcp` into one package for each system, writes `checksums.txt` and publishes
the release with the section as its notes. The packages are named without the version, `kioku-macos-universal.tar.gz`
and `kioku-linux-x86_64.tar.gz`, so the address of the newest one does not change. No release is made by hand.

The release is a draft until every file is in it. When the publish job fails halfway, run that job again: it goes on
with the draft, uploads over what it holds and publishes at the end. It refuses to touch a version that is already
published.

To rehearse, start the release workflow by hand on a branch. It does everything for the workspace version except
publishing, and keeps the packages and `checksums.txt` as the artifact `packages` of the run. Rehearse after changing
either workflow: the two share the names of the artifacts.

## Review by hand

Three rules have no program that can verify them, so `cargo xtask check` prints them as a `warn review` line:

- Read the diff of every automatic fix (`cargo clippy --fix`, `cargo fix`) before accepting it.
- Keep `main` small enough to verify by reading it.
- To audit code you do not trust, run `cargo audit --file <path>/Cargo.lock`; never run cargo inside it.

## Adding a dependency

Add nothing that is not needed. For each direct dependency from outside:

1. Add its row to `DEPENDENCIES.md`: what it is for and who reviewed it.
2. Check that its license is allowed in `deny.toml`.
3. Run `cargo xtask check`.

## Commits

One commit per change, with a message in plain English that says what changed and why. No co-author lines and no
signatures. There is no license file yet; the owner picks the license on the day the code is published.

## The release build

`cargo xtask dist` builds the executables that are handed out, for `x86_64-unknown-linux-musl`, and checks them. It
passes `--remap-path-prefix` for the repository folder, the build folder, the cargo folder and the compiler folder,
through `--config build.rustflags`, so the executable holds no path of the machine that built it. It refuses to run when
`RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set, because those would override the mapping. For the same reason no
`[target.<name>] rustflags` entry goes in any cargo configuration file: cargo reads the flags from one source only, and a
target entry would switch the mapping off without a word. Before it builds, `dist` says in one line what the machine
lacks for the target (the standard library of Rust for it, or `musl-gcc`). After it builds, it ends well only when both
programs are static, hold none of the build folders and run a new house; `README.md` ("Build and run") lists each check.
