# tree - Cross-Platform tree cli written in Rust

[![GitHub release (latest by date)](https://img.shields.io/github/v/release/peteretelej/tree)](https://github.com/peteretelej/tree/releases)
[![Rust Crate](https://img.shields.io/crates/v/rust_tree.svg)](https://crates.io/crates/rust_tree)
[![CI](https://github.com/peteretelej/tree/actions/workflows/ci.yml/badge.svg)](https://github.com/peteretelej/tree/actions/workflows/ci.yml)
[![codecov](https://codecov.io/gh/peteretelej/tree/graph/badge.svg)](https://codecov.io/gh/peteretelej/tree)
[![MIT License](https://img.shields.io/badge/License-MIT-blue.svg)](https://github.com/peteretelej/tree/blob/main/LICENSE)

`tree` is an open-source `tree` command-line application that recursively displays the directory structure of a given path in a tree-like format, inspired by the Unix `tree` command. It is implemented in Rust and aims to provide a fast and efficient alternative with additional features, especially useful on platforms with no or limited `tree` cli features. Available for most platforms.

Website: [https://peteretelej.github.io/tree/](https://peteretelej.github.io/tree/)

![tree Example](./example.png)

## Features

- [x] Display directory structure in a tree-like format
- [x] Control the depth of recursion (`-L` or `--level`)
- [x] Show full path (`-f` or `--full-path`)
- [x] No indentation (`-i` or `--no-indent`)
- [x] Display hidden files (`-a` or `--all`)
- [x] Include specific files matching patterns (`-P` or `--pattern`)
- [x] Display the size of each file (`-s` or `--size`)
- [x] Display file sizes in human-readable units (`-H` or `--human-readable`)
- [x] Colorize output with built-in colors (`-C` or `--color`)
- [x] Underline names matching `-P` (`--highlight`)
- [x] Exclude files matched by `.gitignore` and `.ignore` (`--gitignore`)
- [x] Turn Colorization off (`-n` or `--no-color`)
- [x] Use ASCII characters for tree display (`-A` or `--ascii`)
- [x] List directories only (`-d` or `--directories`)
- [x] Exclude specific files matching patterns (`-I` or `--exclude`)
- [x] Prune directories with no matching files when -P or -I is used (`--prune`)
- [x] Apply -P pattern to directory names (`--matchdirs`)
- [x] Send output to filename with `-o` flag
- [x] Do not descend directories that contain more than # entries with `--filelimit` flag
- [x] List directories before files (`--dirsfirst`)
- [x] Show file and directory icons based on type and extension (`--icons`)
- [x] Sort output by last modification time (`-t`)
- [x] Reverse sort order (`-r`)
- [x] Print last modification date (`-D`)
- [x] Append file type indicators (`/`, `*`, etc.) (`-F`)
- [x] Omit summary report (`--noreport`)
- [x] Print permissions (`-p`)
- [x] Read directory listing from a file or stdin (`--fromfile`)

Please feel to open PR requests in case interested in implementing some of the pending features.

## Installation

### Download Binaries

You can easily download binaries for different platforms from the [Releases Page](https://github.com/peteretelej/tree/releases) (Windows, MacOS, Linux).

- Download and unzip for your platform
- Add to your PATH: place in `/usr/local/bin` or `~/.local/bin` (Unix/macOS), or add the folder to PATH (Windows)
- Your system may have a built-in `tree` command; consider renaming this binary (e.g., `treecli`)

#### Antivirus detections

See the scan results linked in each release. Report suspected false positives to your antivirus vendor and suspected tampering to the project.

### Install with Cargo (Rust)

You can also install via crates.io (stable releases):

```sh
cargo install rust_tree --locked
```

Or from GitHub (latest development version):

```sh
cargo install --git https://github.com/peteretelej/tree.git --locked
```

The binary will be installed as `tree` in `~/.cargo/bin/`.

### Build from Source

Alternatively, if you have Rust and Cargo installed, you can build the project by running:

```sh
git clone https://github.com/peteretelej/tree.git
cd tree
cargo build --release

./target/release/tree -L 2 .  # or use --level=2
# copy tree binary to a PATH directory
```

The resulting binary will be located at ./target/release/tree.

#### Windows 7 Support

For Windows 7 compatibility, use Rust 1.75 with the provided lockfile:

```sh
rustup install 1.75.0
cp Cargo-win7.lock Cargo.lock
rustup run 1.75.0 cargo build --release

# restore default rust toolchain version
rustup default stable
```

## Usage

```sh
./tree [FLAGS] [OPTIONS] [PATH]

# Get help and see all available options
./tree --help
```

Repeated options use the last value, except `-P` and `-I`, which accumulate patterns.

`--exclude` (`-I`) matches names at any depth. Use `/` to match a path relative
to the directory being listed, including on Windows. For example,
`tree --exclude "rust/target" project` skips `project/rust/target` and its
contents but keeps `project/other/target`. In a path pattern, `*` matches
within one component and `**` spans levels. The same rules apply to paths
in a `--fromfile` listing.

For example:

```sh
# Using short flags
./tree -L 2 .
./tree -a -f -s .
./tree -P "*.txt" -I "*.log" .

# Using long flags
./tree --level=2 .
./tree --all --full-path --size .
./tree --pattern="*.txt" --exclude="*.log" .

# Hide directories that have no matching files
./tree --pattern="*.txt" --exclude="*.log" --prune .

# Underline matching files and directories while keeping file-type colors
./tree -P "src|*.rs" --matchdirs --highlight --color .
```

`--highlight` works with or without `--color`, including in `--fromfile` listings. Only names that match `-P` directly are underlined. Files shown because their parent matched keep their usual appearance. Without `-P` the flag has no effect. `--no-color` disables both colors and underlining.

### Using as Rust Crate

```rust
use rust_tree::{list_directory, TreeOptions};

fn main() {
    let path = ".";
    let options = TreeOptions {
        full_path: true,
        no_indent: true,
        ..Default::default()
    };
    list_directory(path, &options).unwrap();
}
```

The library now also provides `list_directory_as_string` function that returns the tree output as a `String` instead of writing to stdout, useful when you need to capture the output for further processing.

When upgrading from 1.3 to 1.4, check patterns passed to `run_with_args`.
It now uses the command-line pattern syntax. In 1.3, passing `"-P", "a|b"`
matched the literal filename `a|b`. In 1.4 it matches either `a` or `b`.
Pass `"-P", "a[|]b"` to match the literal name. If you set `Cli.pattern`
and call `cli_to_options`, `"a|b"` still matches the literal name.

Using the `bytes_to_human_readable` function to print human readable file sizes

```rust
use rust_tree::bytes_to_human_readable;
use std::fs;

fn main() {
    let metadata = fs::metadata("Cargo.toml").unwrap();
    let size = metadata.len();
    let size_str = bytes_to_human_readable(size);
    println!("File size: {}", size_str);
}
```

## Development

### Release executable tests

[SmokePod](https://github.com/peteretelej/smokepod) runs the [black-box tests](smoke/README.md) against the release executable, checking exit codes, exact output and file changes. On Linux x86-64 with Docker and Python 3.11 or newer, run `bash smoke/run.sh target/smoke-run ./target/release/tree` after a release build. Use a new results directory for each run.

### Contributing

Contributions are welcome! If you have any suggestions, feature requests, or bug reports, please feel free to open an issue or submit a pull request on the [GitHub repository](https://github.com/peteretelej/tree).

#### Code Formatting

This project uses standard Rust formatting. Before submitting a PR:

```bash
# Format your code
cargo fmt

# Verify formatting
cargo fmt --check
# run the pre-push script to ensure code quality
./scripts/pre-push
```

Consider copying the `pre-push` script to your git hooks directory:

```bash
cp scripts/pre-push .git/hooks/pre-push
```

The hook checks each distinct commit tip in a temporary directory and reuses build output in `target/pre-push` by default. It respects `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET_DIR`, and `build.target-dir` in Cargo configuration files visible from the snapshot.

With Python 3 available, the hook reuses snapshot-local target directories in your checkout. For example, `target-dir = "build-cache"` puts the cache in `build-cache` at the root of your checkout. Without Python 3, Cargo uses the configured directory inside each temporary snapshot.

#### VS Code Settings

For VS Code users, add this to your settings.json:

```json
{
  "[rust]": {
    "editor.formatOnSave": true,
    "editor.defaultFormatter": "rust-lang.rust-analyzer"
  }
}
```

#### Releasing a new version

<details>
<summary>tree cli Release Process</summary>

Update the package version in `Cargo.toml`. Refresh `Cargo.lock` with stable Cargo and `Cargo-win7.lock` in a separate copy using Rust 1.75 and the Windows 7 build steps above. Keep the two lockfiles separate.

```bash
# Update version in Cargo.toml to 1.2.3
git add Cargo.toml Cargo.lock Cargo-win7.lock
git commit -m "version 1.2.3"
```

Push your branch and merge the version change into `main` through the usual review process. Wait for the [CI workflow](https://github.com/peteretelej/tree/actions/workflows/ci.yml) to pass on the resulting push to `main`. Copy the full commit SHA from that successful run. A squash merge, for example, changes the commit SHA.

```bash
git fetch origin main &&
read -r -p "Tested main commit SHA: " release_commit &&
[[ "$release_commit" =~ ^[0-9a-f]{40}$ ]] &&
git merge-base --is-ancestor "$release_commit" FETCH_HEAD &&
git tag -a v1.2.3 -m "tree v1.2.3" "$release_commit" &&
git push origin v1.2.3
```

GitHub Actions will automatically build binaries and publish to GitHub releases and crates.io.

If a draft upload or crate publication fails, re-run the failed jobs in the same workflow run. Each attempt checks all 13 downloads. If crates.io already accepted the version, the retry skips the upload only after confirming the version is still available and its checksum matches a fresh `cargo package --locked` build. A yanked version or checksum mismatch stops the release for investigation.

If only the final GitHub release publication fails, re-run just that failed job.

</details>

## Docs

- [Privacy Policy](./docs/privacy.md)
- [Terms of Use](./docs/terms.md)
- [Support](./docs/support.md)

## License

MIT
