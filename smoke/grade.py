"""Validate Linux Smokepod evidence and write separate CI verdicts."""

import argparse
import hashlib
import json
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


def compare(base: dict, candidate: dict) -> bool:
    for key in ("os", "arch", "suiteDigest", "planDigest", "references", "cases"):
        if base[key] != candidate[key]:
            raise ValueError(f"base and candidate disagree on {key}")

    passed = True
    for before, after in zip(base["results"], candidate["results"], strict=True):
        name = after["id"]
        if after["status"] == "pass":
            if before["status"] == "fail":
                print(f"repaired {name}")
        elif before["status"] == "pass":
            print(f"new failure {name}")
            passed = False
        else:
            changed = [k for k in ("exit", "stdout", "stderr") if before[k] != after[k]]
            changed.extend(
                f"files/{path}" for path, value in before["files"].items()
                if value != after["files"][path]
            )
            if changed:
                print(f"changed failure {name}  {', '.join(changed)}")
                passed = False
            else:
                print(f"inherited failure {name}")
    return passed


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
        verdicts[regression] = compare(collect(directory / "base", suite), candidate)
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
