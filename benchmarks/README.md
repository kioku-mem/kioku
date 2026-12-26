# Reproducible Benchmarks

Local benchmarks for Kioku using only the compiled `kioku` binary and the Python 3 standard library. No network access,
no API keys, and no external dependencies are required.

## What it measures

1. **Multi-process WAL concurrency and checkpoint latency (`concurrency`)**
   Spawns parallel `kioku save` processes against one SQLite WAL store (`synchronous=FULL`, `busy_timeout=10s`,
   `BEGIN IMMEDIATE`), counts any `SQLITE_BUSY` errors, measures per-write latency (`p50`, `p95`, `p99`, `max`), and
   times an explicit `PRAGMA wal_checkpoint(TRUNCATE)` on the accumulated WAL file.
2. **Search and brief latency (`search_and_brief`)**
   Seeds a clean store through `kioku save`, then measures `kioku search` and `kioku brief` latency plus brief size
   (lines and characters) and SQLite file size.
3. **Superseded rows and FTS5/BM25 ranking (`superseded_idf`)**
   Records the rank of a current target memory for a multi-word query, then creates a chain of superseded memories
   repeating the query terms and measures whether the target memory's rank shifts.
4. **What closed tasks leave in a search (`closed_task_hygiene`)**
   Saves one lasting decision and opens tasks whose progress notes (memories of kind `task`) repeat its words. Measures,
   before and after closing the tasks, the rows of the index of current memories, the rank of the decision and how many
   of the first five memories are notes of those tasks, and checks that `search --archived` still finds every note.

## Run it

```sh
python3 benchmarks/run.py
```

Useful flags:

- `--kioku ./target/release/kioku`: test a local release build instead of `kioku` on `PATH`.
- `--quick`: fast smoke run with smaller counts.
- `--json`: print machine-readable JSON for tracking changes across versions.
- `--workers 8 --writes-per-worker 25 --memories 400 --supersedes 30 --closed-tasks 8 --notes-per-task 4`: adjust workload sizes.

## Self-test

```sh
python3 -m unittest benchmarks/test_run.py
```
