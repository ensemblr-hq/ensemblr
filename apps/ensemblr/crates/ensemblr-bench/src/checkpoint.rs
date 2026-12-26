//! `ensemblr-bench checkpoint [--repo DIR] [--captures N] [--root DIR]`
//! (phase 11, Builder C; plan §5): clones the checkout at `--repo`
//! (`git clone --local`) into a temporary directory, dirties 20 of its
//! tracked files and adds 5 untracked ones, then takes `--captures`
//! checkpoints and judges their p99 against `checkpoint_p99`.
//!
//! Each capture runs the git commands the daemon's
//! `checkpoints/plumbing.rs` runs, in its order and with its options:
//! the index copied, `add --all`, `rm --cached .context`, `write-tree`,
//! `commit-tree --no-gpg-sign -p HEAD`, `update-ref` with
//! `core.hooksPath=/dev/null`. Keep the two alike.

use std::ffi::OsStr;
use std::fs;
use std::io::Write as _;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use clap::Parser;
use ensemblr_bench::{Budget, percentile};
use ensemblr_core::env::GIT_ELSEWHERE;

/// Times a checkpoint of a dirty clone of a checkout.
#[derive(Debug, Parser)]
#[command(name = "ensemblr-bench checkpoint")]
struct Args {
    /// The checkout to clone.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// How many checkpoints to take.
    #[arg(long, default_value = "200")]
    captures: NonZeroUsize,
    /// Where the temporary clone goes (default `/var/tmp`).
    #[arg(long)]
    root: Option<PathBuf>,
}

/// Past git's racy-clean window (one second) after the clone.
pub(crate) const RACY: Duration = Duration::from_millis(1_100);

/// Tracked files the bench dirties, and untracked ones it adds.
const DIRTY: usize = 20;
const UNTRACKED: usize = 5;

/// Runs the bench: 0 when the p99 is within budget, 1 on a miss, 2 when
/// it couldn't measure.
pub(crate) fn main() -> ExitCode {
    let args = Args::parse_from(std::env::args_os().skip(1));
    match run(&args) {
        Ok(times) => report(&times),
        Err(error) => {
            eprintln!("ensemblr-bench checkpoint: {error}");
            ExitCode::from(2)
        }
    }
}

/// Clones `args.repo`, dirties it and takes `args.captures` checkpoints,
/// returning how long each took, or why it couldn't.
///
/// Files written in the same second as an index are "racily clean": git
/// hashes them all again on every add. A fresh clone's are and a worktree in
/// use isn't, so it waits [`RACY`] out before timing.
fn run(args: &Args) -> Result<Vec<Duration>, String> {
    let root = args
        .root
        .clone()
        .unwrap_or_else(|| PathBuf::from("/var/tmp"));
    let temp = tempfile::Builder::new()
        .prefix("ensemblr-bench-checkpoint-")
        .tempdir_in(&root)
        .map_err(|error| format!("couldn't make a directory in {}: {error}", root.display()))?;
    let clone = temp.path().join("clone");
    let repo = std::path::absolute(&args.repo).map_err(|error| error.to_string())?;
    git(
        temp.path(),
        [
            OsStr::new("clone"),
            OsStr::new("--quiet"),
            OsStr::new("--local"),
            repo.as_os_str(),
            clone.as_os_str(),
        ],
    )?;
    dirty(&clone)?;
    std::thread::sleep(RACY);
    let git_dir = clone.join(".git");
    let mut times = Vec::with_capacity(args.captures.get());
    for n in 0..args.captures.get() {
        let started = Instant::now();
        capture(&clone, &git_dir, n)?;
        times.push(started.elapsed());
    }
    Ok(times)
}

/// Appends a line to the first [`DIRTY`] tracked files and writes
/// [`UNTRACKED`] new ones.
fn dirty(clone: &Path) -> Result<(), String> {
    let listed = git(clone, ["ls-files", "-z"])?;
    let files: Vec<PathBuf> = listed
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| clone.join(String::from_utf8_lossy(name).as_ref()))
        .filter(|path| fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file()))
        .take(DIRTY)
        .collect();
    for path in &files {
        let mut text = fs::read(path).map_err(|error| error.to_string())?;
        text.extend_from_slice(b"\n// ensemblr-bench\n");
        fs::write(path, text).map_err(|error| error.to_string())?;
    }
    for n in 0..UNTRACKED {
        let path = clone.join(format!("bench-untracked-{n}.txt"));
        // A new file only: a tracked symlink of that name isn't followed.
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut file| file.write_all(format!("new {n}\n").as_bytes()))
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}

/// One checkpoint, as the daemon takes it.
fn capture(clone: &Path, git_dir: &Path, n: usize) -> Result<(), String> {
    let index = git_dir.join(format!("ensemblr-ckpt-bench-{n}.index"));
    fs::copy(git_dir.join("index"), &index).map_err(|error| error.to_string())?;
    let indexed = |args: &[&str]| {
        let mut command = command(clone);
        command.env("GIT_INDEX_FILE", &index).args(args);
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
    let _removed = fs::remove_file(&index);
    let message = format!("ensemblr checkpoint bench/{n}");
    let commit = text(&git(
        clone,
        [
            "commit-tree",
            "--no-gpg-sign",
            "-p",
            "HEAD",
            "-m",
            &message,
            &tree,
        ],
    )?);
    let name = format!("refs/ensemblr/checkpoints/bench/{n:04}");
    git(
        clone,
        [
            "-c",
            "core.hooksPath=/dev/null",
            "update-ref",
            "--no-deref",
            &name,
            &commit,
            "",
        ],
    )?;
    Ok(())
}

/// Returns `git` in `dir`, with Ensemblr's identity and none of the inherited
/// `ENSEMBLR_*` variables.
pub(crate) fn command(dir: &Path) -> Command {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_")
            || GIT_ELSEWHERE.iter().any(|elsewhere| name == *elsewhere)
        {
            command.env_remove(name);
        }
    }
    command
        .current_dir(dir)
        .envs([
            ("GIT_AUTHOR_NAME", "Ensemblr"),
            ("GIT_AUTHOR_EMAIL", "howdy@ensemblr.dev"),
            ("GIT_COMMITTER_NAME", "Ensemblr"),
            ("GIT_COMMITTER_EMAIL", "howdy@ensemblr.dev"),
            ("GIT_TERMINAL_PROMPT", "0"),
        ])
        .stdin(Stdio::null());
    command
}

pub(crate) fn git<I, S>(dir: &Path, args: I) -> Result<Vec<u8>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = command(dir);
    command.args(args);
    output(command)
}

pub(crate) fn output(mut command: Command) -> Result<Vec<u8>, String> {
    let output = command
        .output()
        .map_err(|error| format!("couldn't run git: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "git {:?} failed: {}",
            command.get_args().collect::<Vec<_>>(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub(crate) fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).trim().to_owned()
}

/// Prints p50, p99 and the slowest; a p99 past the budget is a miss.
fn report(times: &[Duration]) -> ExitCode {
    let mut ms: Vec<f64> = times
        .iter()
        .map(|time| time.as_secs_f64() * 1000.0)
        .collect();
    ms.sort_by(f64::total_cmp);
    let at = |per_mille: usize| percentile(&ms, per_mille).unwrap_or(f64::NAN);
    let (p50, p99, max) = (at(500), at(990), at(1000));
    let budget = Budget::CheckpointP99;
    println!(
        "| measure | value | budget |\n|---|---|---|\n| {} | {p99:.1} {unit} | ≤ {} {unit} |\n| checkpoint_p50 | {p50:.1} {unit} | |\n| checkpoint_max | {max:.1} {unit} | |\n\n{} captures",
        budget.id(),
        budget.limit(),
        ms.len(),
        unit = budget.unit(),
    );
    if p99 <= budget.limit() {
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "{}: {p99:.1} {} over {}",
            budget.id(),
            budget.unit(),
            budget.limit()
        );
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_no_checkpoints_is_refused() {
        assert!(Args::try_parse_from(["checkpoint", "--captures", "0"]).is_err());
    }
}
