"""Self-tests for benchmarks/run.py (happy path and invalid input handling)."""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "benchmarks" / "run.py"
RELEASE_BIN = ROOT / "target" / "release" / "kioku"


class BenchmarkScriptTests(unittest.TestCase):
    def test_quick_json_happy_path(self) -> None:
        if not RELEASE_BIN.is_file():
            self.skipTest("target/release/kioku not built")
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "--kioku", str(RELEASE_BIN), "--quick", "--json"],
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
