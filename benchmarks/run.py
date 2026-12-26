#!/usr/bin/env python3
"""Reproducible local benchmarks for Kioku (WAL concurrency, search/brief, FTS5 IDF, closed tasks)."""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import platform
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

TOPICS = ("billing", "shipping", "auth", "cache", "deploy", "backup", "search", "queue")
SUBSYSTEMS = (
    "ledger", "courier", "oauth", "redis", "canary", "snapshot", "lexer", "broker",
    "invoice", "parcel", "session", "evict", "rollback", "archive", "index", "worker",
)


def pct(values: list[float], p: float) -> float:
    ordered = sorted(values)
    if not ordered:
        return 0.0
    idx = min(len(ordered) - 1, max(0, int(round((p / 100.0) * (len(ordered) - 1)))))
    return round(ordered[idx], 2)


def run_kioku(binary: str, home: Path, args: list[str], agent: str | None = "bench") -> tuple[int, str, str, float]:
    env = os.environ.copy()
    env["KIOKU_HOME"] = str(home)
    env.pop("KIOKU_SESSION", None)
    if agent is None:
        env.pop("KIOKU_AGENT", None)
    else:
        env["KIOKU_AGENT"] = agent
    t0 = time.perf_counter()
    proc = subprocess.run([binary, *args], capture_output=True, text=True, env=env, check=False)
    return proc.returncode, proc.stdout, proc.stderr, (time.perf_counter() - t0) * 1000.0


def init_house(binary: str, home: Path) -> None:
    code, _, err, _ = run_kioku(binary, home, ["admin", "init", "--owner", "bench"], agent=None)
    if code != 0:
        raise RuntimeError(f"kioku admin init failed ({code}): {err.strip()}")


def save_one(
    binary: str, home: Path, title: str, body: str, kind: str = "knowledge", task: str | None = None
) -> tuple[int, str, float]:
    base = ["save", "--kind", kind, *(["--task", task] if task else ["--drawer", "home"])]
    code, out, err, ms = run_kioku(binary, home, [*base, "--", title, body])
    if code == 4 and (match := re.search(r"--new\s+([0-9a-fA-F]+)", out)):
        code, out, err, ms2 = run_kioku(binary, home, [*base, "--new", match.group(1), "--", title, body])
        ms += ms2
    return code, (out if code == 0 else err), ms


def parse_saved_id(stdout: str) -> str:
    if match := re.search(r"saved #(\d+)", stdout):
        return match.group(1)
    raise RuntimeError(f"could not parse saved memory id from: {stdout.strip()}")


def bench_concurrency(binary: str, workers: int, writes_per_worker: int) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="kioku-bench-wal-") as tmp:
        home = Path(tmp)
        init_house(binary, home)
        db_path, wal_path = home / ".kioku" / "kioku.db", home / ".kioku" / "kioku.db-wal"
        total = workers * writes_per_worker
        jobs = [(w, i) for w in range(workers) for i in range(writes_per_worker)]

        def writer(item: tuple[int, int]) -> tuple[int, str, float]:
            w, i = item
            seq = w * writes_per_worker + i
            sub = SUBSYSTEMS[seq % len(SUBSYSTEMS)]
            return save_one(
                binary, home, f"Unit k{seq:04d} {sub} w{w}s{i}",
                f"Unique event u{seq:04d} for {sub} shard z{w}x{i} hash h{seq * 7919:06x}.",
            )

        holder = sqlite3.connect(str(db_path), timeout=10.0, isolation_level=None)
        try:
            holder.execute("BEGIN")
            holder.execute("SELECT count(*) FROM sqlite_master").fetchone()
            t0 = time.perf_counter()
            with ThreadPoolExecutor(max_workers=workers) as pool:
                results = list(pool.map(writer, jobs))
            wall_s = time.perf_counter() - t0
            wal_bytes = wal_path.stat().st_size if wal_path.exists() else 0
            holder.execute("COMMIT")
            ckpt_t0 = time.perf_counter()
            row = holder.execute("PRAGMA wal_checkpoint(FULL)").fetchone()
            holder.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()
            ckpt_ms = round((time.perf_counter() - ckpt_t0) * 1000.0, 2)
        finally:
            holder.close()

        latencies = [ms for _, _, ms in results]
        succeeded = sum(1 for code, _, _ in results if code == 0)
        busy = sum(1 for code, msg, _ in results if code != 0 and ("busy" in msg.lower() or "locked" in msg.lower()))
        ckpt_busy, ckpt_log, ckpt_moved = row if row else (0, 0, 0)
        return {
            "workers": workers, "writes_per_worker": writes_per_worker, "total_writes": total,
            "succeeded": succeeded, "busy_errors": busy, "other_errors": total - succeeded - busy,
            "wall_s": round(wall_s, 3), "writes_per_sec": round(succeeded / wall_s, 1) if wall_s > 0 else 0.0,
            "write_p50_ms": pct(latencies, 50), "write_p95_ms": pct(latencies, 95),
            "write_p99_ms": pct(latencies, 99), "write_max_ms": round(max(latencies), 2) if latencies else 0.0,
            "wal_bytes_before_checkpoint": wal_bytes, "wal_checkpoint_truncate_ms": ckpt_ms,
            "wal_checkpoint_pages": {"busy": ckpt_busy, "log": ckpt_log, "checkpointed": ckpt_moved},
        }


def bench_search_and_brief(binary: str, memories: int, queries: int) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="kioku-bench-scale-") as tmp:
        home = Path(tmp)
        init_house(binary, home)

        def seed(i: int) -> tuple[int, str]:
            topic, sub = TOPICS[i % len(TOPICS)], SUBSYSTEMS[i % len(SUBSYSTEMS)]
            code, msg, _ = save_one(
                binary, home, f"Record r{i:04d} {topic} q{i * 13:05d}",
                f"Signal s{i:04d} in {topic} pipeline {sub} tag g{i * 3571:06x}.",
            )
            return code, msg

        with ThreadPoolExecutor(max_workers=8) as pool:
            seeded_res = list(pool.map(seed, range(memories)))
        failed = [(c, m) for c, m in seeded_res if c != 0]
        if failed:
            raise RuntimeError(f"seeding failed for {len(failed)}/{memories} rows (first: {failed[0][1].strip()})")

        search_ms: list[float] = []
        for i in range(queries):
            code, _, err, ms = run_kioku(
                binary, home, ["search", "--drawer", "home", "--", TOPICS[i % len(TOPICS)], "pipeline"]
            )
            if code != 0:
                raise RuntimeError(f"search failed ({code}): {err.strip()}")
            search_ms.append(ms)

        brief_ms, brief_lines, brief_chars = [], 0, 0
        for _ in range(max(3, min(10, queries))):
            code, out, err, ms = run_kioku(binary, home, ["brief", "--drawer", "home"])
            if code != 0:
                raise RuntimeError(f"brief failed ({code}): {err.strip()}")
            brief_ms.append(ms)
            brief_lines, brief_chars = len(out.splitlines()), len(out)

        db_path = home / ".kioku" / "kioku.db"
        return {
            "memories_seeded": len(seeded_res),
            "db_size_kb": round(db_path.stat().st_size / 1024.0, 1) if db_path.exists() else 0.0,
            "search_runs": len(search_ms), "search_p50_ms": pct(search_ms, 50),
            "search_p95_ms": pct(search_ms, 95), "search_max_ms": round(max(search_ms), 2) if search_ms else 0.0,
            "brief_p50_ms": pct(brief_ms, 50), "brief_p95_ms": pct(brief_ms, 95),
            "brief_lines": brief_lines, "brief_chars": brief_chars,
        }


def search_rank(binary: str, home: Path, query: list[str], target_id: str, runs: int = 5) -> tuple[int | None, float, int]:
    latencies, rank, returned = [], None, 0
    for _ in range(runs):
        code, out, err, ms = run_kioku(binary, home, ["search", "--drawer", "home", "--limit", "10", "--", *query])
        if code != 0:
            raise RuntimeError(f"search failed ({code}): {err.strip()}")
        latencies.append(ms)
        ids = re.findall(r"^#(\d+)\s+\|", out, flags=re.MULTILINE)
        returned = len(ids)
        rank = (ids.index(target_id) + 1) if target_id in ids else None
    return rank, pct(latencies, 50), returned


def must_save(
    binary: str, home: Path, title: str, body: str, kind: str = "knowledge", task: str | None = None
) -> str:
    code, out, _ = save_one(binary, home, title, body, kind, task)
    if code != 0:
        raise RuntimeError(f"failed to save '{title}' ({code}): {out.strip()}")
    return parse_saved_id(out)


def bench_superseded_idf(binary: str, supersede_chain: int) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="kioku-bench-idf-") as tmp:
        home = Path(tmp)
        init_house(binary, home)
        target_id = must_save(binary, home, "Checkout release cadence policy", "Checkout release cadence runs every Tuesday morning with automated rollback checks.")
        must_save(binary, home, "Checkout seasonal audit note", "Checkout coupon checklist for quarterly finance audits and invoice exports.")
        for i in range(15):
            sub = SUBSYSTEMS[i % len(SUBSYSTEMS)]
            must_save(binary, home, f"Ops log n{i:02d} {sub}", f"Warehouse ledger row r{i:02d} for {sub} zone z{i}.")
        query = ["release", "cadence", "checkout"]
        before_rank, before_ms, before_hits = search_rank(binary, home, query, target_id)
        chain_id = must_save(binary, home, "Draft release cadence experiment 0", "Early release cadence trial 0 exploring nightly windows before final approval.")
        for step in range(1, supersede_chain + 1):
            final = step == supersede_chain
            title = "Completed quarterly logistics review" if final else f"Draft release cadence experiment {step}"
            body = "Finalized warehouse checklist without deployment terms." if final else f"Updated release cadence trial {step} adjusting rollout timing."
            code, out, err, _ = run_kioku(binary, home, ["supersede", chain_id, "--reason", f"Iteration {step} update", "--", title, body])
            if code != 0:
                raise RuntimeError(f"supersede step {step} failed ({code}): {err.strip()}")
            chain_id = parse_saved_id(out)
        after_rank, after_ms, after_hits = search_rank(binary, home, query, target_id)
        return {
            "superseded_rows_added": supersede_chain, "query": " ".join(query), "target_id": int(target_id),
            "before_rank": before_rank, "after_rank": after_rank, "rank_shifted": before_rank != after_rank,
            "before_p50_ms": before_ms, "after_p50_ms": after_ms, "before_hits": before_hits, "after_hits": after_hits,
        }


def indexed_rows(home: Path) -> int:
    """How many memories the index of the current ones holds (its own rows, not the ones of the table it reads)."""
    conn = sqlite3.connect(str(home / ".kioku" / "kioku.db"), timeout=10.0)
    try:
        return int(conn.execute("SELECT count(*) FROM memory_fts_docsize").fetchone()[0])
    finally:
        conn.close()


def bench_closed_task_hygiene(binary: str, closed_tasks: int, notes_per_task: int) -> dict[str, object]:
    with tempfile.TemporaryDirectory(prefix="kioku-bench-hygiene-") as tmp:
        home = Path(tmp)
        init_house(binary, home)
        query = ["checkout", "rollback", "window"]
        durable = must_save(
            binary, home, "Checkout deploy policy",
            "Every checkout deploy keeps a rollback window of thirty minutes, because payments settle late.", "decision",
        )
        tasks: list[str] = []
        notes: set[str] = set()
        for t in range(closed_tasks):
            sub = SUBSYSTEMS[t % len(SUBSYSTEMS)]
            code, out, err, _ = run_kioku(
                binary, home, ["open", "--new", "--why", f"Release number {t} needs it", "--", f"Ship {sub} batch {t}"]
            )
            match = re.search(r"^opened (\S+)", out)
            if code != 0 or match is None:
                raise RuntimeError(f"open failed ({code}): {(err or out).strip()}")
            tasks.append(match.group(1))
            for n in range(notes_per_task):
                notes.add(must_save(
                    binary, home, f"Checkout rollback window step {t}.{n}",
                    f"Checkout rollback window {sub} progress {t}.{n}.", "task", match.group(1),
                ))
        # Room for every memory of the house, so that the rank is known however low it is.
        room = str(2 * (len(notes) + 1))

        def look(*options: str) -> tuple[list[str], float]:
            code, out, err, ms = run_kioku(
                binary, home, ["search", "--drawer", "home", "--limit", room, *options, "--", *query]
            )
            if code != 0:
                raise RuntimeError(f"search failed ({code}): {err.strip()}")
            return re.findall(r"^#(\d+)\s+\|", out, flags=re.MULTILINE), ms

        def measure(when: str) -> dict[str, object]:
            runs = [look() for _ in range(5)]
            ids = runs[-1][0]
            return {
                f"{when}_fts_rows": indexed_rows(home),
                f"{when}_rank": ids.index(durable) + 1 if durable in ids else None,
                f"{when}_closed_task_hits": sum(1 for number in ids[:5] if number in notes),
                f"{when}_p50_ms": pct([ms for _, ms in runs], 50),
            }

        before = measure("before")
        for task in tasks:
            code, out, err, _ = run_kioku(
                binary, home, ["close", task, "--done", "--reason", "It shipped", "--proof", durable]
            )
            if code != 0:
                raise RuntimeError(f"close failed ({code}): {(err or out).strip()}")
        after = measure("after")
        try:
            recoverable = notes <= set(look("--archived")[0])
        except RuntimeError:  # a kioku with no archive to search
            recoverable = False
        return {
            "closed_tasks": closed_tasks, "notes_per_task": notes_per_task, "query": " ".join(query),
            "target_id": int(durable), **before, **after, "archived_recoverable": recoverable,
        }


def resolve_binary(requested: str | None) -> str:
    if requested:
        path = Path(requested)
        if path.is_file() and os.access(path, os.X_OK):
            return str(path)
        if found := shutil.which(requested):
            return found
        raise ValueError(f"kioku binary not found or not executable: {requested}")
    if found := shutil.which("kioku"):
        return found
    name = "kioku.exe" if os.name == "nt" else "kioku"
    local = Path(__file__).resolve().parent.parent / "target" / "release" / name
    if local.is_file() and os.access(local, os.X_OK):
        return str(local)
    raise ValueError(f"kioku binary not found on PATH or at target/release/{name}; pass --kioku <path>")


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Run reproducible local benchmarks for Kioku.")
    parser.add_argument("--kioku", help="Path to the kioku binary (default: PATH or target/release/kioku)")
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--writes-per-worker", type=int, default=25)
    parser.add_argument("--memories", type=int, default=400)
    parser.add_argument("--queries", type=int, default=20)
    parser.add_argument("--supersedes", type=int, default=30)
    parser.add_argument("--closed-tasks", type=int, default=8)
    parser.add_argument("--notes-per-task", type=int, default=4)
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--json", action="store_true", dest="as_json")
    args = parser.parse_args(argv)
    if args.quick:
        args.workers, args.writes_per_worker = min(args.workers, 4), min(args.writes_per_worker, 5)
        args.memories, args.queries, args.supersedes = min(args.memories, 40), min(args.queries, 6), min(args.supersedes, 8)
        args.closed_tasks, args.notes_per_task = min(args.closed_tasks, 3), min(args.notes_per_task, 2)
    for name in ("workers", "writes_per_worker", "memories", "queries", "supersedes", "closed_tasks", "notes_per_task"):
        if getattr(args, name) < 1:
            raise ValueError(f"--{name.replace('_', '-')} must be >= 1")
    return args


def print_summary(report: dict[str, object]) -> None:
    wal, scale, idf = report["concurrency"], report["search_and_brief"], report["superseded_idf"]
    hygiene = report["closed_task_hygiene"]
    print(f"Kioku benchmark | {report['kioku_version']} | {report['platform']}")
    print(
        f"1) Concurrency (WAL): {wal['succeeded']}/{wal['total_writes']} ok (busy={wal['busy_errors']}) "
        f"in {wal['wall_s']}s ({wal['writes_per_sec']} writes/s) | p50={wal['write_p50_ms']}ms "
        f"p95={wal['write_p95_ms']}ms max={wal['write_max_ms']}ms | "
        f"checkpoint(TRUNCATE)={wal['wal_checkpoint_truncate_ms']}ms "
        f"(wal={wal['wal_bytes_before_checkpoint']} B, pages={wal['wal_checkpoint_pages']['checkpointed']})"
    )
    print(
        f"2) Search & brief ({scale['memories_seeded']} memories, {scale['db_size_kb']} KB): "
        f"search p50={scale['search_p50_ms']}ms p95={scale['search_p95_ms']}ms max={scale['search_max_ms']}ms | "
        f"brief p50={scale['brief_p50_ms']}ms ({scale['brief_lines']} lines, {scale['brief_chars']} chars)"
    )
    print(
        f"3) Superseded FTS5/BM25 ({idf['superseded_rows_added']} superseded rows): "
        f"target rank {idf['before_rank']} -> {idf['after_rank']} (shifted={idf['rank_shifted']}) | "
        f"p50 {idf['before_p50_ms']}ms -> {idf['after_p50_ms']}ms"
    )
    print(
        f"4) Closed tasks ({hygiene['closed_tasks']} tasks, {hygiene['notes_per_task']} notes each): "
        f"index rows {hygiene['before_fts_rows']} -> {hygiene['after_fts_rows']} | "
        f"decision rank {hygiene['before_rank']} -> {hygiene['after_rank']} | "
        f"task notes in top 5: {hygiene['before_closed_task_hits']} -> {hygiene['after_closed_task_hits']} | "
        f"archived_recoverable={hygiene['archived_recoverable']}"
    )


def main(argv: list[str] | None = None) -> int:
    try:
        args = parse_args(sys.argv[1:] if argv is None else argv)
        binary = resolve_binary(args.kioku)
        ver = subprocess.run([binary, "--version"], capture_output=True, text=True, check=False)
        report = {
            "kioku_version": ver.stdout.strip() if ver.returncode == 0 else "unknown",
            "platform": f"{platform.system()} {platform.machine()} (Python {platform.python_version()})",
            "concurrency": bench_concurrency(binary, args.workers, args.writes_per_worker),
            "search_and_brief": bench_search_and_brief(binary, args.memories, args.queries),
            "superseded_idf": bench_superseded_idf(binary, args.supersedes),
            "closed_task_hygiene": bench_closed_task_hygiene(binary, args.closed_tasks, args.notes_per_task),
        }
    except (ValueError, RuntimeError, OSError, sqlite3.Error) as exc:
        print(f"benchmark error: {exc}", file=sys.stderr)
        return 2
    print(json.dumps(report, indent=2)) if args.as_json else print_summary(report)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
