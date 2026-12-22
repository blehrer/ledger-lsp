"""Drives `eval:agents` as the workflow does, with a fake model API behind
the gateway (mise run test:agents)."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from fake_api import KEY, USAGE, FakeApi

ROOT = Path(__file__).resolve().parents[2]
MODEL = "claude-opus-5-6"
ARMS = ["grep", "rg", "lsp-pre-003", "lsp-ast-grep"]


class RunnerTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temp = tempfile.TemporaryDirectory(prefix="agents-test-")
        cls.addClassCleanup(temp.cleanup)
        cls.out = Path(temp.name)
        cls.api = FakeApi()
        cls.addClassCleanup(cls.api.server_close)
        cls.addClassCleanup(cls.api.shutdown)
        ran = cls.cli("run", "--model", MODEL, "--task", "T01", "--task", "T09")
        assert ran.returncode == 0, ran.stdout + ran.stderr
        cls.results = json.loads((cls.out / "results/results.json").read_text())
        cls.runs = cls.results["runs"]

    @classmethod
    def cli(cls, *args):
        upstream = f"http://host.docker.internal:{cls.api.server_port}"
        return subprocess.run(
            [sys.executable, ROOT / "bench/agents/run.py", *args, "--out", cls.out],
            env={**os.environ, "GITHUB_STEP_SUMMARY": "", "ANTHROPIC_API_KEY": KEY, "AGENTS_UPSTREAM": upstream},
            capture_output=True,
            text=True,
        )

    def files(self, folder):
        return [path.read_text() for path in folder.rglob("*") if path.is_file()]

    def test_every_task_runs_under_every_arm_and_records_its_measures(self):
        order = [("T01", arm) for arm in ARMS] + [("T09", arm) for arm in [*ARMS[1:], ARMS[0]]]
        self.assertEqual([(r["task"], r["arm"]) for r in self.runs], order)
        for r in self.runs:
            # Two requests: the tool call, then the answer.
            read = USAGE["input_tokens"] + USAGE["cache_read_input_tokens"] + USAGE["cache_creation_input_tokens"]
            self.assertEqual(r["tokens_read"], 2 * read)
            self.assertEqual(r["cache_read_tokens"], 2 * USAGE["cache_read_input_tokens"])
            self.assertEqual(r["output_tokens"], 2 * USAGE["output_tokens"])
            self.assertEqual(r["tool_calls"], 1)
            self.assertEqual(r["searches"], {"rg": 1, "ledger-lsp": 1, "ast-grep": 1})  # what the probe runs
            self.assertGreater(r["wall_ms"], 0)
            self.assertGreater(r["cost_usd"], 0)
        self.assertEqual(self.results["model"], MODEL)
        self.assertEqual(self.results["arms"]["lsp-pre-003"]["tools"], {"rg": "15.2.0", "ledger-lsp": "0.3.0"})

    def test_a_run_that_the_api_refused_is_discarded_and_run_again(self):
        [discarded] = self.results["discarded"]
        self.assertIn("refused by the fake", discarded["reason"])
        self.assertEqual(self.runs[0]["attempt"], 2)

    def test_each_run_is_a_fresh_session_and_only_the_arm_decides_its_tools(self):
        sessions = {r["session"] for r in self.api.requests}
        self.assertEqual(len(sessions), len(self.runs) + len(self.results["discarded"]))
        for request in self.api.requests:
            self.assertEqual(request["tools"], ["Bash", "Read"])
        missing = "command not found$"
        for r in self.runs:
            arm, answer = r["arm"], r["answer"]
            self.assertRegex(answer, r"(?m)^rg: .*" + (missing if arm == "grep" else r"ripgrep 15\.2\.0"))
            self.assertRegex(answer, r"(?m)^ast-grep: .*" + (r"ast-grep 0\.51\.4$" if arm == "lsp-ast-grep" else missing))
            # 001:FR-009's definition and four citations, or one line of "not found".
            self.assertRegex(answer, r"(?m)^ledger-lsp: " + ("5$" if arm.startswith("lsp-") else "1$"))

    def test_the_agent_sees_no_answer_keys_no_network_and_no_api_key(self):
        for r in self.runs:
            lines = r["answer"].splitlines()
            for line in ["keys in reach: 0", "above: 0", "write: no", "github: no", "ip: no", "host: no", "gateway files: 404"]:
                self.assertIn(line, lines)
        self.assertEqual({r["key"] for r in self.api.requests}, {KEY})
        for text in self.files(self.out):
            self.assertNotIn(KEY, text)

    def test_the_grading_sheet_does_not_name_an_arm(self):
        for text in self.files(self.out / "grading"):
            for arm in ["lsp-pre-003", "lsp-ast-grep"]:
                self.assertNotIn(arm, text)

    def test_the_report_needs_every_grade_then_gives_each_arms_share(self):
        self.assertIn("not graded", self.cli("report").stdout)
        sheet = self.out / "grading/grades.csv"

        def grade(pick):
            sheet.write_text("answer,grade\n" + "".join(f"{r['label']},{pick(r)}\n" for r in self.runs))

        grade(lambda r: "correct" if r["task"] == "T01" else "")
        refused = self.cli("report")
        self.assertEqual(refused.returncode, 1)
        self.assertRegex(refused.stderr, r"T09-[A-D] needs a grade")

        grade(lambda r: "wrong" if (r["task"], r["arm"]) == ("T09", "rg") else "correct")
        graded = self.cli("report").stdout
        self.assertRegex(graded, r"(?m)^\| rg \| 2 of 15 \| 6,420 .* \| 1 \(50%\) \| 0 \(0%\) \| 1 \(50%\) \|$")
        self.assertRegex(graded, r"(?m)^\| lsp-pre-003 \| 2 of 15 .* \| 2 \(100%\) \| 0 \(0%\) \| 0 \(0%\) \|$")


if __name__ == "__main__":
    unittest.main()
