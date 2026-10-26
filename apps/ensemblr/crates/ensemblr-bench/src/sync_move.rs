//! `ensemblr-bench sync-move [--files N] [--root DIR]` (phase 16, Builder
//! B; plan §4.2 #9, §4.5): the `sync-move-1000` scenario. Makes a bare
//! origin and two clones of it in a temporary directory, changes `--files`
//! files in a worktree of the first, then moves that worktree to the second
//! as the daemon's hand-over does (`ensemblr-daemon/src/handover/`) and
//! judges the whole against ten seconds.
//!
//! The writer commits the worktree's files through a copy of its index
//! (`add --all`, `rm --cached .context`, `write-tree`, `commit-tree
//! --no-gpg-sign -p HEAD`), points the WIP ref at it, and bundles the
//! branch and the WIP with origin's tip left out, the list on standard
//! input. The bundle is cut into 64 MiB chunks and put together again, as
//! the Sync server keeps and gives them. The reader checks the bundle,
//! takes its objects in, adds a detached worktree and puts the branch and
//! the WIP back, unstaged (`clean`, `checkout --force -B`, `read-tree -u
//! --reset`, `reset`). Every command runs with `--no-optional-locks` and
//! without hooks. Keep the two alike.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};

use clap::Parser;

use crate::checkpoint::{RACY, command, git, output, text};

/// Moves a worktree with many changed files between two clones.
#[derive(Debug, Parser)]
#[command(name = "ensemblr-bench sync-move")]
struct Args {
    /// How many files the worktree changes.
    #[arg(long, default_value_t = 1000)]
    files: usize,
    /// Where the temporary directory goes (default `/var/tmp`).
    #[arg(long)]
    root: Option<PathBuf>,
}

/// The move's budget (plan §4.2 #9).
const BUDGET: Duration = Duration::from_secs(10);

/// The largest chunk of a bundle.
const CHUNK: u64 = 64 * 1024 * 1024;

/// What every command runs with before its own arguments.
const QUIET: [&str; 7] = [
    "--no-optional-locks",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "gc.auto=0",
    "-c",
    "maintenance.auto=false",
];

/// The branch the moved worktree is on, and its WIP ref.
const BRANCH: &str = "bench/move";
const WIP: &str = "refs/ensemblr/wip/bench";

/// Runs the bench: 0 within budget, 1 on a miss, 2 when it couldn't
/// measure.
pub(crate) fn main() -> ExitCode {
    let args = Args::parse_from(std::env::args_os().skip(1));
    match run(&args) {
        Ok(took) => {
            let seconds = took.as_secs_f64();
            println!(
                "| measure | value | budget |\n|---|---|---|\n| sync_move_{} | {seconds:.2} s | ≤ {} s |",
                args.files,
                BUDGET.as_secs()
            );
            if took <= BUDGET {
                ExitCode::SUCCESS
            } else {
                eprintln!("sync_move_{} missed its budget: {seconds:.2} s", args.files);
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("ensemblr-bench sync-move: {error}");
            ExitCode::from(2)
        }
    }
}

/// `git` with [`QUIET`] and `args` in `dir`.
fn quiet<I, S>(dir: &Path, args: I) -> Result<Vec<u8>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let quieted: Vec<_> = QUIET
        .iter()
        .map(|arg| OsStr::new(arg).to_owned())
        .chain(args.into_iter().map(|arg| arg.as_ref().to_owned()))
        .collect();
    git(dir, quieted)
}

/// The bare origin, its first commit pushed, and two clones of it.
fn world(top: &Path) -> Result<(PathBuf, PathBuf), String> {
    let (origin, seed) = (top.join("origin.git"), top.join("seed"));
    fs::create_dir_all(&origin).map_err(|error| error.to_string())?;
    quiet(
        &origin,
        ["init", "--quiet", "--bare", "--initial-branch", "main"],
    )?;
    quiet(
        top,
        [
            OsStr::new("clone"),
            OsStr::new("--quiet"),
            origin.as_os_str(),
            seed.as_os_str(),
        ],
    )?;
    quiet(&seed, ["checkout", "--quiet", "-b", "main"])?;
    fs::write(seed.join("README.md"), "bench\n").map_err(|error| error.to_string())?;
    quiet(&seed, ["add", "."])?;
    quiet(&seed, ["commit", "--quiet", "--no-gpg-sign", "-m", "first"])?;
    quiet(&seed, ["push", "--quiet", "origin", "main"])?;
    let clones = (top.join("one"), top.join("two"));
    for clone in [&clones.0, &clones.1] {
        quiet(
            top,
            [
                OsStr::new("clone"),
                OsStr::new("--quiet"),
                origin.as_os_str(),
                clone.as_os_str(),
            ],
        )?;
    }
    Ok(clones)
}

fn run(args: &Args) -> Result<Duration, String> {
    let root = args
        .root
        .clone()
        .unwrap_or_else(|| PathBuf::from("/var/tmp"));
    let temp = tempfile::Builder::new()
        .prefix("ensemblr-bench-sync-move-")
        .tempdir_in(&root)
        .map_err(|error| format!("couldn't make a directory in {}: {error}", root.display()))?;
    let (one, two) = world(temp.path())?;
    let here = temp.path().join("here");
    quiet(
        &one,
        [
            OsStr::new("worktree"),
            OsStr::new("add"),
            OsStr::new("--quiet"),
            OsStr::new("-b"),
            OsStr::new(BRANCH),
            here.as_os_str(),
            OsStr::new("origin/main"),
        ],
    )?;
    fs::write(here.join("README.md"), "bench, changed\n").map_err(|error| error.to_string())?;
    for n in 0..args.files {
        let directory = here.join(format!("files/{}", n % 20));
        fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        fs::write(
            directory.join(format!("{n}.txt")),
            format!("file {n}\n").repeat(20),
        )
        .map_err(|error| error.to_string())?;
    }
    std::thread::sleep(RACY);
    let started = Instant::now();
    let (head, wip, bundle) = write(&here, temp.path())?;
    let back = chunks(&bundle, temp.path())?;
    apply(&two, (&head, &wip), &back, &temp.path().join("there"))?;
    let took = started.elapsed();
    let moved = quiet(
        &temp.path().join("there"),
        ["status", "--porcelain", "--untracked-files=all"],
    )?;
    let expected = args.files + 1;
    let lines = text(&moved).lines().count();
    if lines == expected {
        Ok(took)
    } else {
        Err(format!(
            "the moved worktree shows {lines} changes, not {expected}"
        ))
    }
}

/// The writer: the WIP commit and the bundle, as `(head, wip, bundle)`.
fn write(worktree: &Path, top: &Path) -> Result<(String, String, PathBuf), String> {
    let git_dir = PathBuf::from(text(&quiet(worktree, ["rev-parse", "--absolute-git-dir"])?));
    let index = top.join("bundle.index");
    fs::copy(git_dir.join("index"), &index).map_err(|error| error.to_string())?;
    let indexed = |args: &[&str]| {
        let mut command = command(worktree);
        command.env("GIT_INDEX_FILE", &index).args(QUIET).args(args);
        output(command)
    };
    indexed(&["add", "--all", "--", "."])?;
    indexed(&[
        "rm",
        "--cached",
        "-r",
        "-q",
        "--ignore-unmatch",
        "--",
        ".context",
    ])?;
    let tree = text(&indexed(&["write-tree"])?);
    let head = text(&quiet(worktree, ["rev-parse", "HEAD"])?);
    let wip = text(&quiet(
        worktree,
        [
            "commit-tree",
            "--no-gpg-sign",
            "-p",
            "HEAD",
            "-m",
            "ensemblr: bench",
            &tree,
        ],
    )?);
    quiet(worktree, ["update-ref", "--no-deref", WIP, &wip])?;
    let base = text(&quiet(worktree, ["rev-parse", "origin/main"])?);
    let revisions = top.join("revisions");
    fs::write(&revisions, format!("refs/heads/{BRANCH}\n{WIP}\n^{base}\n"))
        .map_err(|error| error.to_string())?;
    let bundle = top.join("part.bundle");
    let mut create = command(worktree);
    create
        .args(QUIET)
        .args([
            OsStr::new("bundle"),
            OsStr::new("create"),
            OsStr::new("--quiet"),
            bundle.as_os_str(),
            OsStr::new("--stdin"),
        ])
        .stdin(Stdio::from(
            File::open(&revisions).map_err(|error| error.to_string())?,
        ));
    output(create)?;
    Ok((head, wip, bundle))
}

/// The bundle cut into chunks on the "server" and put together again.
fn chunks(bundle: &Path, top: &Path) -> Result<PathBuf, String> {
    let server = top.join("server");
    fs::create_dir_all(&server).map_err(|error| error.to_string())?;
    let mut source = File::open(bundle).map_err(|error| error.to_string())?;
    let mut pieces = Vec::new();
    loop {
        let mut piece = Vec::new();
        (&mut source)
            .take(CHUNK)
            .read_to_end(&mut piece)
            .map_err(|error| error.to_string())?;
        if piece.is_empty() {
            break;
        }
        let path = server.join(pieces.len().to_string());
        fs::write(&path, piece).map_err(|error| error.to_string())?;
        pieces.push(path);
    }
    let back = top.join("back.bundle");
    let joined = File::create(&back).and_then(|mut out| {
        for piece in &pieces {
            io::copy(&mut File::open(piece)?, &mut out)?;
        }
        out.flush()
    });
    joined.map_err(|error| error.to_string())?;
    Ok(back)
}

/// The reader: the bundle into `clone`, a worktree at `there` on `head`,
/// and the WIP's files in it, unstaged.
fn apply(
    clone: &Path,
    (head, wip): (&str, &str),
    bundle: &Path,
    there: &Path,
) -> Result<(), String> {
    for step in ["verify", "unbundle"] {
        quiet(
            clone,
            [OsStr::new("bundle"), OsStr::new(step), bundle.as_os_str()],
        )?;
    }
    quiet(
        clone,
        [
            OsStr::new("worktree"),
            OsStr::new("add"),
            OsStr::new("--quiet"),
            OsStr::new("--detach"),
            there.as_os_str(),
            OsStr::new(head),
        ],
    )?;
    quiet(there, ["clean", "-f", "-d", "-q"])?;
    quiet(
        there,
        ["checkout", "--quiet", "--force", "-B", BRANCH, head],
    )?;
    quiet(there, ["read-tree", "-u", "--reset", wip])?;
    quiet(there, ["reset", "--quiet"])?;
    Ok(())
}
