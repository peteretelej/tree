# Testing the tree executable

The [core suite](suite.json) checks literal arguments, stdin, exit status, exact stdout and stderr, and the final state of named files. Each invocation starts in a private working directory. Omitted streams must be empty, exit defaults to zero, and declared inputs must survive byte-for-byte unless the case specifies a replacement. A case can fail even if the program exits successfully.

## Run the Linux checks

Use Linux x86-64, Bash, Docker, Python 3.11 or newer, curl, awk and GNU coreutils. From the repository root, build a trusted checkout and run both suites. Choose a fresh output directory each time.

```sh
cargo build --release --locked --bin tree
bash smoke/run.sh target/smoke-run ./target/release/tree
```

To compare two Linux executables, put the candidate first and the base last. From the candidate checkout, invoke the base checkout's script so that both builds use its cases and grader.

```sh
bash ../base/smoke/run.sh target/comparison ./target/release/tree ../base/target/release/tree
```

The runner also accepts a source directory in either binary position. It mounts that directory read-only in a disposable Rust build container. Use clean source directories without secrets. The build needs registry access. The checks run offline. Set `CONTAINER_ENGINE=podman` for Podman or `SMOKEPOD=/path/to/smokepod` to reuse the Linux release binary. The runner verifies the same v1.4.0 SHA-256 in both download and reuse modes.

Each `smokepod check --json --summary` run saves its report in `check.json` and its summary and container diagnostics in `check.log`. On failure, the runner prints the suite and role (for example, `core/candidate` or `linux/base`) and the SmokePod summary. The summary shows up to five distinct differences without output previews. The JSON report includes previews.

Open `core/candidate/check.json` or `linux/candidate/check.json` under the results directory. The corresponding `status` is the SmokePod exit code. Codes 0 and 1 mean a completed check, with 1 identifying mismatches. Treat a missing report, a missing verdict, or any other check status as incomplete. See `check.log` for container diagnostics and `build.log` for source builds. A single-build run returns nonzero on any failed assertion or incomplete evidence. A two-build run returns success for a complete comparison, including differences. Read each suite's `changes.json` for the base and candidate observations of every changed field.

## Reproduce one case

The core suite needs only the [SmokePod v1.4.0 executable](https://github.com/peteretelej/smokepod/releases/tag/v1.4.0) and a trusted build. Copy the Cargo output first. SmokePod rejects multiply linked files and the name affects help and usage text.

```sh
mkdir -p target/smoke-bin
cp target/release/tree target/smoke-bin/tree
smokepod check --suite smoke --target ./target/smoke-bin/tree --case import.missing
```

On Windows, use PowerShell and the Windows release of SmokePod.

```powershell
cargo build --release --locked --bin tree
New-Item -ItemType Directory -Force target/smoke-bin
Copy-Item target/release/tree.exe target/smoke-bin/tree.exe
smokepod check --suite smoke --target ./target/smoke-bin/tree.exe --case windows.import.missing
```

Omit `--case` to run all eligible core cases. Some diagnostics are specific to Linux or English-language Windows. The [Linux suite](linux/suite.json) also needs the runner's [fixtures](linux/fixtures.sh). It uses a fixed path inside the container for symlinks, pipes, sockets, permission errors, absolute paths, unusual names and controlled modification times. Use the full Linux runner for those cases. Rust tests still own the library API and internal invariants. Packaging, installer behavior and platform-specific integrations require their own checks.

## Read the two CI checks

[GitHub Actions](../.github/workflows/smokepod.yml) runs independently of lint. On main it tests the pushed release build. Pull requests have two independent jobs.

- **SmokePod correctness** builds the proposed merge and tests it against its own cases, samples, Linux fixtures and expectations. Every case must pass. To reproduce this check, run `bash ../base/smoke/run.sh --candidate-suite target/correctness .` from the proposed source checkout. Suite files must be regular files in the checkout.
- **SmokePod regression** builds the event base and proposed merge and runs both against the base suite and fixtures. It compares exit status, stdout, stderr and named files for every case. The job summary lists changed cases and fields by suite and links to the complete comparisons and raw reports. Reviewers judge whether changes are intended. Incomplete or invalid evidence fails the job.

Both jobs use the base runner and grader. Linux fixture scripts run in a separate offline container that exits before testing. Each observation has a private fixture filesystem and runs with an unprivileged user ID. This preserves the permission errors visible to the executable. Review changes to tests, fixtures and the workflow alongside the executable. Exercise runner and grader changes locally before merging.

The [grader](grade.py) validates each role independently using `smokepod reports` against the full suite and a separately measured binary digest. This allows identical builds and rejects two identically filtered runs. To exercise the grader itself, run `python3 smoke/test_grade.py` on Linux with the pinned CLI on PATH.

To enforce both checks, require **SmokePod correctness** and **SmokePod regression** in branch rules and protect workflow and contract edits. A pull request can modify its own workflow. A base checkout alone cannot enforce repository policy. Do not pass credentials into test containers or run a submitted binary directly on a trusted host.

## Change a contract

Keep each case small and give it a stable ID. Derive expectations from the user-visible behavior being specified. Include a negative control for selection rules and a saved file or explicit absence check when a failing operation might truncate or create a file. Review changes to expected bytes, including help and version text on a release bump. Generated observations need the same review as handwritten expectations.
