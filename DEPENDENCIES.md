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
| serde_json | Reads and writes JSON as loose values (no derive macros), with the default features off and `std` on. `kioku-cli` uses it to read the JSON that a platform sends to a hook and to write the JSON answer, and `kioku-mcp` uses it to read the arguments of a call and to write the status of a command in the result; `rmcp` needs it too. The lock file gains seven packages with it. | Dependency checks (audit, deny, outdated) before each commit; a read of its manifest, its features and its documentation; a check of the packages that the lock file gains. |
| frostem | Reduces a word to its stem with the Snowball algorithms, so that two forms of the same word count as one. Only the `spanish` and `english` features are on, and it has no dependencies of its own. | Dependency checks (audit, deny, outdated) before each commit; a read of its manifest, its features and its documentation; a check that the lock file gains no other package. |
| rmcp | The official library of the Model Context Protocol, only its `server` and `transport-io` features: it reads and writes the messages of the protocol on the standard input and output for `kioku-mcp`. The default features are off because they pull `chrono`, which has a notice of an unmaintained package. Pinned to an exact version. | Dependency checks (audit, deny, outdated) before each commit; a read of its manifest, its features and the code of the parts the server uses; a count of the packages it adds (57 with these two features, now that the terminal already loads `serde_json` for the hooks); the owner confirms before release. |
| tokio | The engine that `rmcp` needs: a runtime of one thread with timers (`rt` and `time` only) and the pool of threads that run the commands, which block on the database. No network or signal features. | Dependency checks (audit, deny, outdated) before each commit and a read of its documentation on blocking tasks; a check that the lock file gains no other package; the owner confirms before release. |
