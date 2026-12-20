"""Validate Linux Smokepod evidence and write separate CI verdicts."""

import argparse
import hashlib
import html
import json
import os
from pathlib import Path
import subprocess
import tempfile


def collect(role: Path, suite: Path) -> dict:
    status = (role / "status").read_bytes()
    if status not in (b"0\n", b"1\n"):
        raise ValueError(f"{role.name} check did not complete with exit 0 or 1")

    with (role / "tree").open("rb") as binary:
        digest = hashlib.file_digest(binary, "sha256").hexdigest()
    run = {"os": "linux", "arch": "amd64", "sha256": digest}
    # Identical builds would be duplicate runs in a single collection.
    with tempfile.TemporaryDirectory() as temp:
        expected = Path(temp) / "expected.json"
        expected.write_text(json.dumps({"version": 1, "runs": [run]}), encoding="utf-8")
        result = subprocess.run(
            [
                "smokepod", "reports", "--suite", suite,
                "--expected", expected, "--report", "check.json", "--json",
            ],
            cwd=role, capture_output=True, timeout=30,
        )
    if result.returncode != int(status):
        raise ValueError(
            f"{role.name} check exited {int(status)}, reports exited {result.returncode}"
        )

    # Use only the collector's validated copy of the full suite results.
    collection = json.loads(result.stdout)
    if collection["version"] != 1 or collection["errors"] or len(collection["reports"]) != 1:
        raise ValueError(f"invalid {role.name} collection")
    report = collection["reports"][0]
    results = report["results"]
    if report["errors"] or not results or any("mcp" in case for case in results):
        raise ValueError(f"expected a complete {role.name} CLI report")
    passed = sum(case["status"] == "pass" for case in results)
    print(f"{role.name} {digest}  {passed}/{len(results)} passed")
    return report


def compare(base: dict, candidate: dict) -> list:
    for key in ("os", "arch", "suiteDigest", "planDigest", "references", "cases"):
        if base[key] != candidate[key]:
            raise ValueError(f"base and candidate disagree on {key}")

    changes = []
    for before, after in zip(base["results"], candidate["results"], strict=True):
        fields = {}
        for key in ("exit", "stdout", "stderr"):
            if before[key] != after[key]:
                fields[key] = {"base": before[key], "candidate": after[key]}
        for path, value in before["files"].items():
            observed = after["files"][path]
            if value != observed:
                fields[f"files/{path}"] = {"base": value, "candidate": observed}
        if fields:
            changes.append({"id": after["id"], "variant": after["variant"], "fields": fields})
    return changes


def report_changes(directory: Path, changes: list) -> None:
    (directory / "changes.json").write_text(json.dumps(changes, indent=2) + "\n", encoding="utf-8")
    heading = f"{directory.name}: {len(changes)} changed cases"
    rows = []
    for change in changes:
        name = change["id"]
        if change["variant"]:
            name += f" ({change['variant']})"
        rows.append(f"{name}  {', '.join(change['fields'])}")
    print(heading, *rows, sep="\n")
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as stream:
            print(f"### {html.escape(heading)}\n", file=stream)
            if rows:
                print("<pre>" + html.escape("\n".join(rows[:100])) + "</pre>\n", file=stream)
                if len(rows) > 100:
                    print("See changes.json for the complete list.\n", file=stream)


def grade(directory: Path, suite: Path, compare_base: bool) -> None:
    correctness = directory / "correctness"
    regression = directory / "regression"
    correctness.unlink(missing_ok=True)
    regression.unlink(missing_ok=True)
    candidate = collect(directory / "candidate", suite)
    print(f"Suite {candidate['suiteDigest']}  Plan {candidate['planDigest']}")
    correct = True
    for case in candidate["results"]:
        if case["status"] == "fail":
            correct = False
            fields = ", ".join(diff["field"] for diff in case["differences"])
            print(f"failed {case['id']}  {fields}")
    verdicts = {correctness: correct}
    if compare_base:
        changes = compare(collect(directory / "base", suite), candidate)
        report_changes(directory, changes)
        verdicts[regression] = True
    for path, passed in verdicts.items():
        verdict = "pass" if passed else "fail"
        print(f"{path.name} {verdict}")
        path.write_text(verdict + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--suite", type=Path, default=Path(__file__).resolve().parent)
    parser.add_argument("--compare", action="store_true")
    args = parser.parse_args()
    try:
        grade(args.directory, args.suite.absolute(), args.compare)
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(f"Cannot grade smoke evidence: {error}") from error
