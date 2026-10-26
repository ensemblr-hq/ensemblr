//! How a job runs (departure 24): phase 9's terminal service has no
//! headless start in this tree, so through `spawn::command`, as `nice -n
//! <niceness> sh -c <command>` in its own process group, its output to
//! `<worktree>/.context/compute-queue/<job>.log`.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ensemblr_core::queue::JobId;
use tokio::process::Child;

use crate::config::Config;

/// Where the queue's logs go, relative to the worktree.
pub(super) const LOG_DIR: &str = ".context/compute-queue";

/// A job's log, relative to the worktree.
pub(super) fn log_path(job: JobId) -> String {
    format!("{LOG_DIR}/{job}.log")
}

/// What a job runs.
pub(super) struct Run<'a> {
    pub(super) job: JobId,
    pub(super) command: &'a str,
    pub(super) cwd: &'a Path,
    pub(super) worktree: &'a Path,
    pub(super) niceness: u8,
}

/// Starts `run`: the process leads its own group.
pub(super) fn start(config: &Config, run: &Run<'_>) -> io::Result<Child> {
    tracing::info!(job = %run.job, "a queued job runs through spawn::command: the terminal service has no headless start");
    let directory: PathBuf = run.worktree.join(LOG_DIR);
    fs::create_dir_all(&directory)?;
    let log = File::create(run.worktree.join(log_path(run.job)))?;
    let mut command = crate::spawn::command(config, "nice");
    command
        .arg("-n")
        .arg(run.niceness.to_string())
        .args(["sh", "-c", run.command])
        .current_dir(run.cwd)
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .process_group(0);
    command.spawn()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::paths::Places;
    use ensemblr_core::queue::JobId;

    use super::{Run, log_path, start};
    use crate::config::Config;

    #[tokio::test]
    async fn a_job_runs_where_it_was_asked_and_writes_its_log() {
        let worktree = tempfile::tempdir().unwrap();
        let config = Config::new(Places::under(worktree.path()));
        let job = JobId::from_uuid(uuid::Uuid::from_u128(5));
        let run = Run {
            job,
            command: "pwd; echo out; echo err >&2; exit 3",
            cwd: worktree.path(),
            worktree: worktree.path(),
            niceness: 10,
        };

        let status = start(&config, &run).unwrap().wait().await.unwrap();

        assert_eq!(status.code(), Some(3));
        let log = std::fs::read_to_string(worktree.path().join(log_path(job))).unwrap();
        let cwd = std::fs::canonicalize(worktree.path()).unwrap();
        assert!(log.contains(&format!("{}\n", cwd.display())), "{log}");
        assert!(log.contains("out\n") && log.contains("err\n"), "{log}");
    }
}
