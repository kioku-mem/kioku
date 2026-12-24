# Contributing

How the repository is laid out, how to build it, the checks that every commit passes and the rules for code,
tests, documentation and releases.

## Layout

| Path | What it is |
|---|---|
| `crates/kioku-core` | The library: the schema, the safe connection, agents, drawers, memories and the search index. |
| `crates/kioku-cli` | The `kioku` program: it reads the arguments, calls the library and prints. |
| `crates/kioku-mcp` | The `kioku-mcp` program: a server of the Model Context Protocol with a tool for each common command of `kioku` and a generic one for the rest. |
| `xtask` | The repository checks and the release build, written with the standard library only. |
| `.githooks` | Git hooks that call the checks before a commit is accepted. |
| `packaging` | What hands Kioku out through a package manager: the template of the Homebrew formula (`kioku.rb.in`) and the script (`formula.sh`) that fills it in during a release. |
| `docs` | The library: how to start, guides, concepts and the reference. |

## Build and run

```sh
cargo build --release
./target/release/kioku --version
```

The stable Rust toolchain is required (see `rust-toolchain.toml`). SQLite is compiled into the executable.

## Set up

Run these once in a fresh clone, before the first commit:

```sh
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

## Checks

```sh
cargo xtask check                 # every check, none skipped
cargo xtask check-fast            # static, format, privacy and docs checks without building or running tests
cargo xtask check-message <file>  # the commit message check
cargo xtask dist                  # both programs, static and without build paths, built for musl and checked
cargo xtask release-notes [<tag>] # the section of CHANGELOG.md for the workspace version; a tag must be v and that version
```

Each check prints one line that starts with `ok`, `FAIL`, `warn` or `skip` followed by its id, and the details
needed to fix it. The command exits with 1 when any check fails.

## What runs before a commit

`.githooks/pre-commit` writes what is staged to a scratch folder inside the git directory and runs
`cargo xtask check-fast` there (formatting, privacy, ASCII, size, source rules, changelog and docs, without
compiling workspace crates or running the full test suite on every commit). It judges the staged files, not the
working folder: a bad file that is staged is refused even when the folder holds a fixed copy. Run `cargo test`
for the crate you touched, and run `cargo xtask check` once on the final head before pushing.
`.githooks/commit-msg` runs `cargo xtask check-message`.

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
| `docs` | A page of `docs/` that the index of its folder does not name, an index that names a file that does not exist, a relative link that leads to nothing, or a page that does not start with its title and a paragraph that says what it holds. |
| `outdated` | Only warns, and only when there are dependencies. |

If the list of security flaws cannot be refreshed, the copy already on disk is used and the output says so. With
no copy at all the check fails.

## Rules for code

- Everything is English and ASCII: names, comments, messages, documents and commit messages. Test data in other
  languages goes under a folder named `fixtures`.
- A comment says why, when the code does not say it.
- No `unsafe`. No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or `dbg!` outside tests.
- No direct indexing and no plain arithmetic that can overflow; use `get`, `checked_*` or `saturating_*`.
- Release builds keep overflow checks on.
- Tests of the whole program run the executable from outside, under `tests/`. Unit tests sit in a `tests` module at
  the end of the file they test.
- Tests do not use the network or the private list. A tool that runs outside programs is tested with a double.
- A test file that needs `sh`, the modes of Unix or links starts with `#![cfg(unix)]`. The tests of the hookup and of
  the installer are among them: the hooks they write and the programs they start are commands of `sh`.
- Write the test first and see it fail before writing the code.
- Patterns that a check searches for, and the bad text in tests, are built at run time from pieces, so no file in
  the repository contains text that its own check refuses.

## The page of the commands

`docs/reference/commands.md` is written from the tables that `kioku help` answers from, and a test of `kioku-cli`
compares the two: a command that changes without its page fails the `tests` check. Do not edit the page. After
changing a command, write it again:

```sh
KIOKU_WRITE_REFERENCE=1 cargo test -p kioku-cli help_page
```

## Adding a platform or a moment of a hook

The table of the platform in `crates/kioku-cli/src/hook.rs` gets the row of the moment and the module of its answer,
`admin_hookup.rs` the builder of its setting, and the platform its matcher when it has one. The `timeout`
of each hook and its event come from that row: no second list is written by hand.

## The library

`docs/` has four sections, in this order: `start`, `guides`, `concepts` and `reference`. Each is a folder of one level
with a `README.md` that names each of its pages in a line `- [Title](file.md): one phrase`, in the order they are read;
`docs/README.md` names the sections the same way. Every page starts with its title (`# Title`), a blank line and a
paragraph that says what the page holds. Links between pages are relative and point at the `.md` file. File names are
lowercase, with digits and hyphens. `docs/INSTALL-DESIGN.md` is a paper for whoever changes the code and is not a page
of the library. The `docs` check refuses a library out of this shape.

## The list of changes

`CHANGELOG.md` has one section for each version, the newest first, under a heading `## <version>`; a date may follow
the version after a space. A section ends at the next line that starts with `## `, so a heading inside a section goes
one level down (`###`). The `changelog` check refuses a workspace version that has no section, so the version in
`Cargo.toml` is raised in the same commit that writes its section. Write there what changes for somebody who uses the
program, when the change is made and not on the day of the release.

`cargo xtask release-notes` prints the section of the workspace version, alone, for the notes of the release. With a
tag after it, it refuses a tag that is not `v` and the workspace version.

## What a version number says

The workspace has one version, `<first>.<second>.<third>`, and every program carries it.

- The third number is raised for a version that only fixes. It does not change the database and does not change what
  `kioku setup` writes.
- The second number is raised for a version that adds something, and for every version that changes the database or
  what `kioku setup` writes. Its section in `CHANGELOG.md` says so in its first lines.
- `1.0.0` is the version that promises that the commands and the database keep working until `2.0.0`. Before it, a
  second number may break them, and its section says what to do.
- A program refuses a database written by a newer one, so going back to an older version needs the database of that
  version.
- `main` can be handed out at any moment: what is not finished stays on its branch.
- A tag is made on a commit of `main` whose run of `.github/workflows/build.yml` is green. A tag is never moved and
  never made again: a version that went out wrong is fixed by the next one.

## Handing out a version

A version is handed out by its tag. With the workspace version raised and its section written, tag the commit
`v<version>` and push the tag. `.github/workflows/release.yml` does the rest: `prepare` refuses a tag that is not the
workspace version or has no section, writes the notes, and looks for a verified push run of `.github/workflows/build.yml`
for that exact commit (waiting if one is still running). When unexpired package artifacts exist for every target in
`RELEASE_TARGETS`, it reuses them; otherwise `build` calls `build.yml`, which runs `cargo xtask check`, builds both
static programs for Linux on x86_64 and aarch64 with `cargo xtask dist`, packs `kioku` and `kioku-mcp` into one archive
for each architecture, tests each Linux archive on a clean runner through `install.sh`, `kioku` and `kioku-mcp`,
builds, ad-hoc signs, tests (`cargo test --workspace --locked` plus the same package check) and packs the universal
macOS archive (`kioku-macos-universal.tar.gz`), and builds, tests (`cargo clippy`, `cargo test`, and `install.ps1` in
PowerShell 7 and Windows PowerShell 5.1 plus `kioku-mcp.exe`) and packs the Windows x86_64 archive
(`kioku-windows-x86_64.zip`). Then `pack` collects the archives, writes `checksums.txt`, checks
`install.sh` against that final folder, generates and checks `kioku.rb` with `packaging/homebrew/formula.sh`, and
`publish` creates the release with the section as its notes. The packages are named without the version,
`kioku-linux-x86_64.tar.gz`, `kioku-linux-aarch64.tar.gz`, `kioku-macos-universal.tar.gz` and
`kioku-windows-x86_64.zip`, so the address of the
newest one does not change. No release is made by hand. `install.sh` and `install.ps1` download a package by that name,
and `checksums.txt`, from the newest release: renaming a package changes them too. `build.yml` (`verify-package`,
`macos` and `windows`) and `release.yml` (`pack`) run the installer against the built archive, and
`crates/kioku-cli/tests/install_script.rs` tests `install.sh` locally.

The release is a draft until every file is in it. When the publish job fails halfway, run that job again: it goes on
with the draft, uploads over what it holds and publishes at the end. It refuses to touch a version that is already
published.

The [MCP registry](https://registry.modelcontextprotocol.io) is a step by hand, after the release is out. The folder
`packaging/mcp-registry` holds the entry (`server.json.in`) and the manifest of the bundle (`manifest.json.in`), and
`bundle.sh` fills both from the archives of the release. The registry asks for the bundle and does not read it, so the
bundle is uploaded first and its sum is checked here:

```sh
gh release download v<version> --dir release
sh packaging/mcp-registry/bundle.sh <version> kioku-mem/kioku release registry
mcp-publisher validate registry/server.json
gh release upload v<version> registry/kioku-<version>.mcpb
mcp-publisher login github
mcp-publisher publish registry/server.json
```

A version of the registry cannot be published twice, so its description changes with the next version. The bundle has
the server of Linux for x86_64 only: on aarch64 the way in is `install.sh`.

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
signatures. Kioku is licensed under Apache-2.0 (`LICENSE`): a contribution is accepted under the same license.

## Pull requests

A pull request goes to `main`, and `.github/workflows/build.yml` runs on it: the job `check` runs `cargo xtask check`
(with `KIOKU_PRIVATE_TERMS=none`, so every built-in check and every workspace test runs), the job `linux` builds the
static programs for Linux on x86_64 and aarch64 with `cargo xtask dist` and packs each archive, and the job
`verify-package` tests each Linux archive on a clean runner through `install.sh`, `kioku` and `kioku-mcp`, and the job
`macos` runs `cargo test --workspace --locked`, builds and ad-hoc signs the universal macOS package and runs the same
package check on macOS, and the job `windows` runs `cargo clippy`, `cargo test` for `kioku-core`, `kioku-cli` and
`kioku-mcp`, builds `kioku-windows-x86_64.zip` and tests `install.ps1` in PowerShell 7 and Windows PowerShell 5.1 with
`kioku.exe` and `kioku-mcp.exe`. A separate workflow, `.github/workflows/tools.yml`, runs on `main` when installer or hook files
change, on a weekly schedule, and by hand, to test `install.sh`, `kioku setup`, `kioku setup --list` and
`kioku setup --undo` against real installations without accounts (Claude Code, OpenCode and Antigravity CLI on Linux,
and Claude Code and OpenCode on macOS). The workflows of a pull request from
outside the project may wait until the maintainer approves them. The maintainer is the one who merges.

GitHub runs `cargo xtask check` without the external private list (`KIOKU_PRIVATE_TERMS=none`): run it locally with your
private list before you push, as the hooks do.

## Contributions made with AI tools

- An AI tool may help to write code, tests or documentation. Whoever opens the pull request is its author: they read
  every line, ran it, and can explain it in the review.
- The pull request says which tool helped and with what part. The commits carry no mark of the tool, as the `message`
  and `private` checks ask.
- The rules do not change: the test first, `cargo xtask check` without any `FAIL`, one commit per change.
- An issue or a pull request that nobody checked before sending it may be closed without a review.

## Security and conduct

A security flaw is reported in private, as [SECURITY.md](SECURITY.md) says, never in an issue. Everybody who takes part
follows the [code of conduct](CODE_OF_CONDUCT.md).

## The release build

`cargo xtask dist` builds the release executables that are handed out, `kioku` and `kioku-mcp`, for the musl target of
the processor of the machine that builds, and checks them: `x86_64-unknown-linux-musl` on x86_64 and
`aarch64-unknown-linux-musl` on aarch64. On any other processor it says so in one line and builds nothing. The
executables are static: they ask for no loader and no library, so they do not depend on the C library of the machine
where they run. They are left in `<target>/release/kioku` and `<target>/release/kioku-mcp` of the build folder (`target`
unless `CARGO_TARGET_DIR` says otherwise), and the command says where. The release workflow builds each one on a runner
of its processor, so that `dist` can run what it built.

It passes `--remap-path-prefix` for the repository folder, the build folder, the cargo folder and the compiler folder,
through `--config build.rustflags`, so the executable holds no path of the machine that built it. It refuses to run when
`RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set, because those would override the mapping. For the same reason no
`[target.<name>] rustflags` entry goes in any cargo configuration file: cargo reads the flags from one source only, and a
target entry would switch the mapping off without a word.

To build for that target the machine needs the standard library of Rust for it (`rustup target add <target>`, or the
package `rust-musl` of a distribution) and the C compiler `musl-gcc` (the package `musl`, or `musl-tools` on Debian and
Ubuntu). The C compiler of the system is not enough: it builds SQLite against the wrong C library and the link fails
with undefined symbols such as `fcntl64` and `pread64`. When something is missing, the command says what in one line and
stops before it builds anything.

The command ends well only when it has checked what it built. For each program: (1) it is static, read from the file
itself (no loader and no library named in it); (2) none of these folders is written inside it: the repository, the build
folder, the cargo folder, the `lib/rustlib` of the compiler and the home folder of whoever builds. Then, with both
programs, a new house in a scratch folder runs `kioku admin init`, `admin agent add`, `brief`, `save` and `search`, and
`search` finds what `save` kept; `kioku-mcp` starts and ends with status 0 when its input is closed. The scratch folder is
removed also when a check fails. A failed check ends the command with status 1 and says which check and which program.
`cargo xtask check` does not build for musl.

What a build for x86_64 gives (the build for aarch64 has not been run on a machine of that processor):

- `file` says `ELF 64-bit LSB pie executable, x86-64, ... static-pie linked, ... stripped` for both programs, and `ldd`
  says `statically linked`.
- `kioku` weighs about 6.7 MB and `kioku-mcp` about 9.4 MB.
- The C code of SQLite leaves no path of the build machine in them, so `dist` needs no extra option for it.
- The programs have not been run on a Linux whose C library is older than 2.39.
