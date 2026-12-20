//! Table-driven harnesses covering both renderers at once.
//!
//! `tree` has two independent renderers: one walks a real directory, the other
//! renders a listing supplied via `--fromfile`. Both use the same name
//! formatter, but each still decides which entries to render and how.
//! Issue #68 (`--color`) was one symptom of missing flag support;
//! `-r`, `--filelimit` and `--icons` were silently ignored the same way.
//!
//! Rather than hand-writing a `--fromfile` test per flag, these two harnesses
//! assert the two properties that actually matter:
//!
//! * [`flag_changes_output`] - the flag does *something* in each renderer.
//!   Catches silent no-ops.
//! * [`renderers_agree`] - the flag does the *same* thing in both renderers.
//!   Catches divergence.
//!
//! Neither is sufficient alone. Parity passes when both renderers are wrong in
//! the same way; "changes output" passes when the change itself is wrong. Run
//! together they cover both failure modes.
//!
//! Add a row to each table for flags exposed by `TreeOptions`. Exercise
//! CLI-only flags through the executable with the same fixtures.

use glob::Pattern;
use rstest::rstest;
use rust_tree::rust_tree::options::TreeOptions;
use rust_tree::rust_tree::traversal::list_directory_as_string;
use std::fs;
use std::path::PathBuf;
use tempfile::{tempdir, TempDir};

/// One logical tree, materialised twice: as real directories and as a listing.
///
/// The listing file deliberately lives *outside* `root` so the filesystem
/// renderer does not see it as an extra entry.
struct Fixture {
    _tmp: TempDir,
    root: PathBuf,
    listing: PathBuf,
}

/// Shaped so that every flag under test actually changes something:
/// a file sorts between two directories (`--dirsfirst`), the tree is three
/// levels deep (`-L`), and `many/` holds four children (`--filelimit`).
const ENTRIES: &[(&str, bool)] = &[
    ("adir", true),
    ("adir/x.rs", false),
    ("b.txt", false),
    ("cdir", true),
    ("cdir/deep", true),
    ("cdir/deep/z.rs", false),
    ("cdir/y.rs", false),
    ("many", true),
    ("many/f1.txt", false),
    ("many/f2.txt", false),
    ("many/f3.txt", false),
    ("many/f4.txt", false),
    ("zz.log", false),
];

fn fixture() -> Fixture {
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir(&root).unwrap();

    let mut listing = String::new();
    for (rel, is_dir) in ENTRIES {
        if *is_dir {
            fs::create_dir_all(root.join(rel)).unwrap();
            listing.push_str(&format!("{rel}/\n"));
        } else {
            // Distinct sizes so `-s` has something to render in filesystem mode.
            fs::write(root.join(rel), "x".repeat(rel.len())).unwrap();
            listing.push_str(&format!("{rel}\n"));
        }
    }

    fs::File::options()
        .write(true)
        .open(root.join("zz.log"))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    let listing_path = tmp.path().join("listing.txt");
    fs::write(&listing_path, listing).unwrap();

    Fixture {
        _tmp: tmp,
        root,
        listing: listing_path,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Filesystem,
    FromFile,
}

fn apply(options: &mut TreeOptions, flag: &str) {
    match flag {
        "" => {}
        "-r" => options.reverse = true,
        "--dirsfirst" => options.dirs_first = true,
        "-r --dirsfirst" => {
            options.reverse = true;
            options.dirs_first = true;
        }
        "-F" => options.classify = true,
        "-A" => options.ascii = true,
        "--no-indent" => options.no_indent = true,
        "-L 2" => options.level = Some(2),
        "-d" => options.dir_only = true,
        "-f" => options.full_path = true,
        "-D" => options.print_mod_date = true,
        "-t" => options.sort_by_time = true,
        "-p" => options.print_permissions = true,
        "-H" => options.human_readable = true,
        "-C --no-color" => {
            options.color = true;
            options.no_color = true;
        }
        "-P adir" | "--matchdirs -P adir" => {
            options.pattern_glob = vec![Pattern::new("adir").unwrap()];
            options.match_dirs = flag.starts_with("--matchdirs");
        }
        "-s" => options.print_size = true,
        "-C" => options.color = true,
        "--icons" => options.icons = true,
        "--filelimit 3" => options.file_limit = Some(3),
        "-P *.rs" => options.pattern_glob = vec![Pattern::new("*.rs").unwrap()],
        "-I *.log" => options.exclude_patterns = vec![Pattern::new("*.log").unwrap()],
        "--prune -P *.rs" => {
            options.prune = true;
            options.pattern_glob = vec![Pattern::new("*.rs").unwrap()];
        }
        other => panic!("harness has no mapping for flag {other:?}"),
    }
}

fn render(fx: &Fixture, mode: Mode, flag: &str) -> String {
    let mut options = TreeOptions {
        no_report: true,
        ..Default::default()
    };
    let target = match mode {
        Mode::Filesystem => &fx.root,
        Mode::FromFile => {
            options.from_file = true;
            &fx.listing
        }
    };
    apply(&mut options, flag);
    list_directory_as_string(target, &options)
        .unwrap_or_else(|e| panic!("render failed for {mode:?} {flag:?}: {e}"))
}

/// Everything below the root line. The root label legitimately differs - the
/// filesystem renderer prints the directory path, the virtual one prints `.`.
fn body(output: &str) -> String {
    output
        .lines()
        .skip(1)
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_string()
}

// ---------------------------------------------------------------------------
// Layer 1: does the flag do anything at all?
// ---------------------------------------------------------------------------

/// Which renderers a flag is expected to visibly affect.
#[derive(Clone, Copy)]
enum Effect {
    /// The flag must change output in both renderers.
    Both,
    /// The flag cannot affect `--fromfile` because a plain listing lacks the
    /// underlying data. The reason is recorded so the exemption stays honest.
    FilesystemOnly(&'static str),
}

/// A flag that leaves output byte-identical is doing nothing. This is the
/// shape of bug that made `--color`, `-r` and `--filelimit` silent no-ops
/// under `--fromfile` - each was "supported" but unobservable.
#[rstest]
#[case("-r", Effect::Both)]
#[case("--dirsfirst", Effect::Both)]
#[case("-F", Effect::Both)]
#[case("-A", Effect::Both)]
#[case("--no-indent", Effect::Both)]
#[case("-L 2", Effect::Both)]
#[case("-d", Effect::Both)]
#[case("-f", Effect::Both)]
#[case("-C", Effect::Both)]
#[case("--icons", Effect::Both)]
#[case("--filelimit 3", Effect::Both)]
#[case("-P *.rs", Effect::Both)]
#[case("-I *.log", Effect::Both)]
#[case("-D", Effect::FilesystemOnly("no timestamps"))]
#[case("-t", Effect::FilesystemOnly("no timestamps"))]
#[case("-p", Effect::FilesystemOnly("no permissions"))]
#[case("-H", Effect::FilesystemOnly("no sizes"))]
#[case("-s", Effect::FilesystemOnly("a plain path listing carries no sizes"))]
fn flag_changes_output(#[case] flag: &str, #[case] effect: Effect) {
    if flag == "-p" && !cfg!(unix) {
        return;
    }
    let fx = fixture();

    for mode in [Mode::Filesystem, Mode::FromFile] {
        let plain = render(&fx, mode, "");
        let flagged = render(&fx, mode, flag);

        let expect_change = !matches!((mode, effect), (Mode::FromFile, Effect::FilesystemOnly(_)));

        if expect_change {
            assert_ne!(
                plain, flagged,
                "{flag} is a silent no-op in {mode:?} mode - output is unchanged"
            );
        } else if let Effect::FilesystemOnly(why) = effect {
            assert_eq!(
                plain, flagged,
                "{flag} was exempted from {mode:?} mode because {why}, but it now \
                 changes output - promote this row to Effect::Both"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Layer 2: does the flag do the *same* thing in both renderers?
// ---------------------------------------------------------------------------

/// Whether the two renderers are expected to agree for a flag.
#[derive(Clone, Copy)]
enum Parity {
    /// Output below the root line must match byte for byte.
    Same,
    /// A divergence that exists today. The string documents why; when the
    /// underlying issue is fixed this row must become `Parity::Same`.
    Known(&'static str),
}

/// With no flags the two renderers already agree byte for byte below the root
/// line, which makes this a tight invariant rather than a loose smoke test.
///
/// Every `Known` row is a recorded defect, and the assertion is inverted for
/// them: fixing the defect fails this test and tells you to update the table.
#[rstest]
#[case("", Parity::Same)]
#[case("-r", Parity::Same)]
#[case("--dirsfirst", Parity::Same)]
#[case("-r --dirsfirst", Parity::Same)]
#[case("-F", Parity::Same)]
#[case("--no-indent", Parity::Same)]
#[case("-L 2", Parity::Same)]
#[case("-d", Parity::Same)]
#[case("-C", Parity::Same)]
#[case("--icons", Parity::Same)]
#[case("--filelimit 3", Parity::Same)]
#[case("-P *.rs", Parity::Same)]
#[case("-I *.log", Parity::Same)]
#[case("--prune -P *.rs", Parity::Same)]
#[case("-C --no-color", Parity::Same)]
#[case("--matchdirs -P adir", Parity::Same)]
#[case("-A", Parity::Same)]
#[case(
    "-s",
    Parity::Known(
        "a plain path listing carries no sizes, so the virtual renderer prints \
         none. Size-bearing listings additionally disagree on placement: virtual \
         prepends '[123]  ', filesystem appends ' [  123B]'."
    )
)]
#[case(
    "-f",
    Parity::Known(
        "the filesystem renderer prints an absolute path; a listing only ever \
         knows listing-relative paths. Inherent to --fromfile, not a defect."
    )
)]
fn renderers_agree(#[case] flag: &str, #[case] expected: Parity) {
    let fx = fixture();
    let filesystem = body(&render(&fx, Mode::Filesystem, flag));
    let from_file = body(&render(&fx, Mode::FromFile, flag));

    match expected {
        Parity::Same => assert_eq!(
            filesystem, from_file,
            "renderers disagree for {flag:?}\n--- filesystem ---\n{filesystem}\n\
             --- fromfile ---\n{from_file}\n"
        ),
        Parity::Known(why) => assert_ne!(
            filesystem, from_file,
            "{flag:?} is recorded as a known divergence but the renderers now \
             agree. If this was fixed deliberately, change the row to \
             Parity::Same. Recorded reason: {why}"
        ),
    }
}

#[test]
fn flags_modify_their_companion_option() {
    let fx = fixture();
    for mode in [Mode::Filesystem, Mode::FromFile] {
        assert_eq!(render(&fx, mode, "-C --no-color"), render(&fx, mode, ""));
        assert!(!render(&fx, mode, "-P adir").contains("x.rs"));
        assert!(render(&fx, mode, "--matchdirs -P adir").contains("x.rs"));
    }
}

#[rstest]
#[case(Mode::Filesystem)]
#[case(Mode::FromFile)]
fn highlight_only_direct_matches(#[case] mode: Mode) {
    let fx = fixture();
    let run = |args: &[&str]| {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_tree"));
        match mode {
            Mode::Filesystem => cmd.arg(&fx.root),
            Mode::FromFile => cmd.arg("--fromfile").arg(&fx.listing),
        };
        let output = cmd.args(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        body(&String::from_utf8(output.stdout).unwrap())
    };
    let filtered = |extra: &[&str]| {
        let mut args = vec![
            "--matchdirs",
            "--prune",
            "-F",
            "-P",
            "adir|b.txt",
            "-P",
            "*.rs",
            "-I",
            "x.rs",
        ];
        args.extend_from_slice(extra);
        run(&args)
    };
    let plain = "├── adir/
├── b.txt
└── cdir/
    ├── deep/
    │   └── z.rs
    └── y.rs

3 directories, 3 files";
    assert_eq!(filtered(&[]), plain);
    assert!(filtered(&["-C"]).starts_with("├── \x1b[1;34madir\x1b[0m/\n├── b.txt\n"));
    assert_eq!(filtered(&["--highlight", "--no-color", "-C"]), plain);
    assert_eq!(filtered(&["--no-color", "-C", "--highlight"]), plain);
    assert_eq!(run(&["--highlight"]), run(&[]));
    assert_eq!(run(&["--highlight", "-C"]), run(&["-C"]));
    assert_eq!(run(&["--highlight", "-I", "*.rs"]), run(&["-I", "*.rs"]));

    let highlighted = plain
        .replace("adir", "\x1b[4madir\x1b[0m")
        .replace("b.txt", "\x1b[4mb.txt\x1b[0m")
        .replace("z.rs", "\x1b[4mz.rs\x1b[0m")
        .replace("y.rs", "\x1b[4my.rs\x1b[0m");
    assert_eq!(filtered(&["--highlight"]), highlighted);
    assert_eq!(
        filtered(&["--highlight", "-C"]),
        highlighted
            .replace("\x1b[4madir", "\x1b[1;4;34madir")
            .replace("cdir", "\x1b[1;34mcdir\x1b[0m")
            .replace("deep", "\x1b[1;34mdeep\x1b[0m")
    );
    assert_eq!(
        run(&[
            "--highlight",
            "--matchdirs",
            "-P",
            "adir",
            "-A",
            "--noreport"
        ]),
        "|-- \x1b[4madir\x1b[0m\n|   `-- x.rs\n|-- cdir\n|   `-- deep\n`-- many"
    );
    let full = run(&["--highlight", "-P", "adir|x.rs", "-i", "-f", "--icons"]);
    assert_eq!(full.matches('\x1b').count(), 2);
    assert!(full.contains("\x1b[4mx.rs\x1b[0m"));
}

#[test]
fn highlight_preserves_archive_color_and_ignore_rules() {
    let fx = fixture();
    fs::write(fx.root.join(".gitignore"), "skip.zip\n").unwrap();
    fs::write(fx.root.join("skip.zip"), "").unwrap();
    fs::write(fx.root.join("keep.zip"), "x").unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_tree"))
        .args([
            "-P",
            "*.zip",
            "--prune",
            "--gitignore",
            "--highlight",
            "-C",
            "-s",
        ])
        .arg(&fx.root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        body(&String::from_utf8(output.stdout).unwrap()),
        "└── \x1b[4;31mkeep.zip\x1b[0m [    1B]\n\n0 directories, 1 file"
    );
}

#[rstest]
#[case("../note.txt\n", "..", "..\nnote.txt\n", "..\nnote.txt\n")]
#[case("outer/./child.txt\n", "outer", "outer\n.\n", "outer\n")]
#[case(
    "outer/./child.txt\n",
    ".",
    "outer\n.\nchild.txt\n",
    "outer\n.\nchild.txt\n"
)]
fn virtual_dot_directories_match_literal_names(
    #[case] listing: &str,
    #[case] pattern: &str,
    #[case] plain: &str,
    #[case] pruned: &str,
    #[values(false, true)] prune: bool,
    #[values(false, true)] highlight: bool,
) {
    let mut cmd = assert_cmd::Command::new(env!("CARGO_BIN_EXE_tree"));
    cmd.args([
        "--fromfile",
        "-a",
        "--matchdirs",
        "-i",
        "--noreport",
        "-P",
        pattern,
    ]);
    let mut expected = if prune { pruned } else { plain }.to_owned();
    if prune {
        cmd.arg("--prune");
    }
    if highlight {
        cmd.arg("--highlight");
        expected = expected.replacen(pattern, &format!("\x1b[4m{pattern}\x1b[0m"), 1);
    }
    cmd.write_stdin(listing)
        .assert()
        .success()
        .stdout(format!(".\n{expected}"));
}
