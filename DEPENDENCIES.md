# Dependencies

Every direct dependency from outside this repository has one row here: what it is for and who reviewed it.
`cargo xtask check` compares this table with the manifests and fails when a direct dependency has no complete
row (crate, purpose, reviewed by).

Crates that live in this repository (listed under `[workspace.dependencies]` with a `path`) are not external and do
not belong here.

| Crate | Purpose | Reviewed by |
|---|---|---|
| rusqlite | The SQLite database. The `bundled` feature puts SQLite inside the executable, `limits` lowers its limits and `hooks` installs the guards that refuse structure changes and stop long queries. Also used by the tests of `kioku-cli` to write into a database without the commands. | Dependency checks (audit, deny, outdated) before each commit and a read of its documentation; the owner confirms before release. |
| lexopt | Reads the command line arguments, with no dependencies of its own. | Dependency checks (audit, deny, outdated) before each commit and a read of its documentation; the owner confirms before release. |
| serde_json | Reads the JSON that a platform sends to a hook and writes the JSON answer. It is used only by `kioku-cli`, only as loose values (no derive macros), and with the default features off and `std` on. The lock file gains seven packages with it. | Dependency checks (audit, deny, outdated) before each commit; a read of its manifest, its features and its documentation; a check of the packages that the lock file gains. |
| frostem | Reduces a word to its stem with the Snowball algorithms, so that two forms of the same word count as one. Only the `spanish` and `english` features are on, and it has no dependencies of its own. | Dependency checks (audit, deny, outdated) before each commit; a read of its manifest, its features and its documentation; a check that the lock file gains no other package. |
