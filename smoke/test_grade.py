"""Run on Linux amd64 with the pinned smokepod on PATH."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class GradeTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        shutil.copyfile(Path(__file__).with_name("grade.py"), self.root / "grade.py")
        self.suite = self.root / "suite.json"
        self.cases = []
        self.case = {
            "id": "preserve",
            "args": ["-s", "0", "report"],
            "input": {"report": "saved\n"},
            "expect": {"exit": 0},
        }

    def check(self, role, executable, *extra):
        self.suite.write_text(
            json.dumps({"version": 1, "cases": [self.case, *self.cases]}), encoding="utf-8"
        )
        directory = self.root / role
        directory.mkdir()
        shutil.copy(Path("/usr/bin") / executable, directory / "tree")
        result = subprocess.run(
            [
                "smokepod", "check", "--suite", self.root, "--target", "./tree",
                "--json", "--summary", *extra,
            ],
            cwd=directory, capture_output=True, timeout=30,
        )
        self.assertIn(result.returncode, (0, 1), result.stdout)
        (directory / "check.json").write_bytes(result.stdout)
        (directory / "status").write_bytes(f"{result.returncode}\n".encode())
        return result.stderr

    def grade(self, correct, regression=None):
        command = [sys.executable, "grade.py", "."]
        if regression is not None:
            command.append("--compare")
        result = subprocess.run(
            command, cwd=self.root, capture_output=True, timeout=60,
            env={**os.environ, "GITHUB_STEP_SUMMARY": str(self.root / "summary.md")},
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "correctness").read_bytes(), correct)
        if regression is not None:
            self.assertEqual((self.root / "regression").read_bytes(), regression)
        else:
            self.assertFalse((self.root / "regression").exists())
        return result.stdout

    def reject(self):
        for name in ("correctness", "regression"):
            (self.root / name).write_bytes(b"pass\n")
        result = subprocess.run(
            [sys.executable, "grade.py", ".", "--compare"],
            cwd=self.root, capture_output=True, timeout=60,
        )
        self.assertNotEqual(result.returncode, 0)
        for name in ("correctness", "regression"):
            self.assertFalse((self.root / name).exists())

    def test_identical_binaries_with_inherited_failure(self):
        self.check("base", "truncate")
        summary = self.check("candidate", "truncate")
        self.assertIn(b"fail preserve", summary)
        self.assertIn(b"files/report", summary)
        self.assertNotIn(b"saved", summary)
        self.assertIn(b"0 changed cases", self.grade(b"fail\n", b"pass\n"))

    def test_changed_failure_only_in_file(self):
        self.case["expect"]["exit"] = 1
        self.check("base", "true")
        self.check("candidate", "truncate")
        self.assertIn(b"preserve  files/report", self.grade(b"fail\n", b"pass\n"))
        summary = (self.root / "summary.md").read_text(encoding="utf-8")
        self.assertIn("1 changed cases", summary)
        self.assertIn("preserve  files/report", summary)
        changes = json.loads((self.root / "changes.json").read_bytes())
        field = changes[0]["fields"]["files/report"]
        self.assertEqual(field["base"]["bytes"], 6)
        self.assertEqual(field["candidate"]["bytes"], 0)

    def test_repair_and_candidate_only(self):
        self.check("base", "false")
        self.check("candidate", "true")
        self.assertIn(b"preserve  exit", self.grade(b"pass\n", b"pass\n"))
        self.grade(b"pass\n")

    def test_new_failure(self):
        self.check("base", "true")
        self.check("candidate", "false")
        self.assertIn(b"preserve  exit", self.grade(b"fail\n", b"pass\n"))

    def test_candidate_suite_requires_output_and_source(self):
        runner = Path(__file__).resolve().with_name("run.sh")
        result = subprocess.run(
            ["bash", runner, "--candidate-suite", "."],
            cwd=self.root, capture_output=True, timeout=5,
        )
        self.assertEqual(result.returncode, 2)
        self.assertFalse((self.root / "--candidate-suite").exists())

    def test_added_candidate_case(self):
        self.cases.append({"id": "extra", "args": [], "expect": {"exit": 1}})
        self.check("candidate", "true")
        self.assertIn(b"failed extra", self.grade(b"fail\n"))

    def test_untrusted_evidence(self):
        self.check("base", "true")
        self.check("candidate", "true")
        base = self.root / "base"
        for name, data in (
            ("status", b"3\n"),
            ("status", b"1\n"),
            ("check.json", b"{}"),
            ("tree", b"different binary"),
        ):
            with self.subTest(name=name, data=data):
                path = base / name
                original = path.read_bytes()
                path.write_bytes(data)
                self.reject()
                path.write_bytes(original)
        (base / "check.json").unlink()
        self.reject()

    def test_same_filtered_runs(self):
        for role in ("base", "candidate"):
            self.check(role, "true", "--case", "preserve")
        self.reject()


if __name__ == "__main__":
    unittest.main()
