"""Self-tests for benchmarks/run.py (happy path and invalid input handling)."""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "benchmarks" / "run.py"
BUILT = [path for path in (ROOT / "target" / kind / "kioku" for kind in ("release", "debug")) if path.is_file()]
# The newest build, so that an old one left behind is not what is tested.
BINARY = max(BUILT, key=lambda path: path.stat().st_mtime, default=None)


class BenchmarkScriptTests(unittest.TestCase):
    def test_quick_json_happy_path(self) -> None:
        if BINARY is None:
            self.skipTest("kioku is not built in target/")
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "--kioku", str(BINARY), "--quick", "--json"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        data = json.loads(proc.stdout)
        self.assertEqual(data["concurrency"]["busy_errors"], 0)
        self.assertEqual(data["concurrency"]["succeeded"], data["concurrency"]["total_writes"])
        self.assertGreater(data["concurrency"]["wal_bytes_before_checkpoint"], 0)
        self.assertGreater(data["concurrency"]["wal_checkpoint_pages"]["checkpointed"], 0)
        self.assertGreaterEqual(data["concurrency"]["wal_checkpoint_truncate_ms"], 0.0)
        self.assertGreater(data["search_and_brief"]["memories_seeded"], 0)
        self.assertIsNotNone(data["superseded_idf"]["before_rank"])
        self.assertIsNotNone(data["superseded_idf"]["after_rank"])
        self.assertFalse(data["superseded_idf"]["rank_shifted"])
        hygiene = data["closed_task_hygiene"]
        self.assertEqual((hygiene["closed_tasks"], hygiene["notes_per_task"]), (3, 2))
        self.assertGreater(hygiene["before_closed_task_hits"], 0)
        self.assertEqual(hygiene["after_closed_task_hits"], 0)
        self.assertEqual(hygiene["before_fts_rows"] - hygiene["after_fts_rows"], 6)
        self.assertEqual(hygiene["after_rank"], 1)
        self.assertTrue(hygiene["archived_recoverable"])

    def test_invalid_workers_rejected_cleanly(self) -> None:
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "--workers", "0"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("must be >= 1", proc.stderr)
        self.assertNotIn("Traceback", proc.stderr)

    def test_invalid_closed_tasks_rejected_cleanly(self) -> None:
        for flag in ("--closed-tasks", "--notes-per-task"):
            proc = subprocess.run(
                [sys.executable, str(SCRIPT), flag, "0"],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(proc.returncode, 0)
            self.assertIn(f"{flag} must be >= 1", proc.stderr)
            self.assertNotIn("Traceback", proc.stderr)

    def test_missing_binary_rejected_cleanly(self) -> None:
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "--kioku", "/nonexistent/kioku-bin"],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("not found", proc.stderr)
        self.assertNotIn("Traceback", proc.stderr)


if __name__ == "__main__":
    unittest.main()
