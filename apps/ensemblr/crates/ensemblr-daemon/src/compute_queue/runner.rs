//! How a job runs (departure 24): with the environment phase 9's terminal
//! service gives a Workspace's terminals, as its archive script does, but
//! with no pane, so nothing it runs gets to prompt: `nice -n <niceness> sh
//! -c <command>` in its own process group, its output to
//! `<worktree>/.context/compute-queue/<job>.log`. When the environment
//! holds secrets, the output goes through a pipe and phase 14's redactor
//! before it reaches the log, so neither the log nor a tail an agent reads
//! carries one.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use ensemblr_core::queue::JobId;
use ensemblr_core::terminal::Redactor;
use tokio::process::{Child, ChildStdin};
use tokio::sync::oneshot;

use crate::config::Config;
use crate::context_files;

/// How long a job that exited waits for the rest of its output to reach
/// the log: a process it left running may hold the pipe open.
pub(super) const LOG_PATIENCE: Duration = Duration::from_secs(2);

/// Where the queue's logs go, relative to the worktree.
pub(super) const LOG_DIR: &str = ".context/compute-queue";

/// A job's log, relative to the worktree.
pub(super) fn log_path(job: JobId) -> String {
    format!("{LOG_DIR}/{job}.log")
}

/// What a job that [`Run::waits`] runs first, in the system's own shell: it
/// waits for [`GO`] on its input, then becomes the shell and command it was
/// given, in the same process. The end of its input ends it, so a daemon that
/// dies before it said so leaves nothing running (ADR 0276).
const WAIT: &str = r#"IFS= read -r go && [ "$go" = go ] && exec "$0" -c "$1" </dev/null; exit 125"#;

/// What lets a waiting job run its command.
const GO: &[u8] = b"go\n";

/// Tells the job that waits on `input` to run its command.
///
/// # Errors
///
/// When the process is gone.
pub(super) async fn let_go(mut input: ChildStdin) -> io::Result<()> {
    use tokio::io::AsyncWriteExt as _;
    input.write_all(GO).await?;
    input.flush().await
}

/// What a job runs.
pub(super) struct Run<'a> {
    pub(super) job: JobId,
    pub(super) command: &'a str,
    pub(super) cwd: &'a Path,
    pub(super) worktree: &'a Path,
    /// The Workspace's terminals' environment (`terminals::environment`).
    pub(super) env: &'a [(OsString, Option<OsString>)],
    /// What its output loses on the way to the log.
    pub(super) redactor: &'a Redactor,
    pub(super) niceness: u8,
    /// An automation run's log, an absolute path outside any worktree that
    /// is made, or truncated, here; `None` for the worktree's own log.
    pub(super) log: Option<&'a Path>,
    /// The absolute shell to run the command in, as a run script is; `None`
    /// runs `sh`, found on the job's own `PATH`.
    pub(super) shell: Option<&'a Path>,
    /// It waits for [`let_go`] on its input before it runs the command.
    pub(super) waits: bool,
}

/// A job that started.
pub(super) struct Started {
    /// Its process.
    pub(super) child: Child,
    /// Settles once its redacted output is all in the log; `None` when it
    /// writes the log itself.
    pub(super) copied: Option<oneshot::Receiver<()>>,
}

/// Starts `run`: the process leads its own group. A worktree's log goes in
/// a `.context/` that is a real folder: one an agent made a link refuses the
/// job's log.
///
/// With a redactor the output goes through a copying thread, which sends its
/// completion signal without caring whether anybody still waits for it: the
/// job may have been forgotten. With no pane nothing can answer a prompt, so
/// the process runs with the quieting variables and doesn't get to ask.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `run` - what to run, where, with which environment and priority.
///
/// # Returns
///
/// The process and, when the output is redacted, the signal that its log is
/// complete.
///
/// # Errors
///
/// An [`io::Error`] when the log can't be made, the output pipe or its
/// thread can't be set up, or the process can't be spawned.
pub(super) fn start(config: &Config, run: &Run<'_>) -> io::Result<Started> {
    let log = if let Some(path) = run.log {
        context_files::create_nofollow(path)?
    } else {
        let directory = context_files::dir_inside(run.worktree, Path::new(LOG_DIR), 0o777)?;
        context_files::create_nofollow(&directory.join(format!("{}.log", run.job)))?
    };
    let (stdout, stderr, copied) = if run.redactor.is_empty() {
        (Stdio::from(log.try_clone()?), Stdio::from(log), None)
    } else {
        let (reader, writer) = io::pipe()?;
        let (done, copied) = oneshot::channel();
        let redactor = run.redactor.clone();
        std::thread::Builder::new()
            .name("queue-log".to_owned())
            .spawn(move || {
                copy(reader, log, redactor);
                let _waited = done.send(());
            })?;
        (
            Stdio::from(writer.try_clone()?),
            Stdio::from(writer),
            Some(copied),
        )
    };
    let mut command = crate::spawn::base_command(config, "nice");
    command.arg("-n").arg(run.niceness.to_string());
    let shell = run.shell.map_or(OsStr::new("sh"), Path::as_os_str);
    if run.waits {
        command
            .args(["/bin/sh", "-c", WAIT])
            .arg(shell)
            .arg(run.command)
            .stdin(Stdio::piped());
    } else {
        command.arg(shell).args(["-c", run.command]);
    }
    command
        .current_dir(run.cwd)
        .stdout(stdout)
        .stderr(stderr)
        .process_group(0);
    for (name, value) in run.env {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    command.envs(crate::spawn::QUIET);
    let child = command.spawn()?;
    Ok(Started { child, copied })
}

/// Copies `output` into `log` through `redactor` until it ends.
fn copy(mut output: io::PipeReader, mut log: File, mut redactor: Redactor) {
    let mut chunk = vec![0_u8; 16 * 1024];
    let mut redacted = Vec::with_capacity(chunk.len());
    loop {
        let read = match output.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                tracing::warn!(%error, "a queued job's output couldn't be read");
                break;
            }
        };
        redactor.apply(chunk.get(..read).unwrap_or_default(), &mut redacted);
        if let Err(error) = log.write_all(&redacted) {
            tracing::warn!(%error, "a queued job's log couldn't be written");
            return;
        }
        redacted.clear();
    }
    redactor.flush(&mut redacted);
    if let Err(error) = log.write_all(&redacted) {
        tracing::warn!(%error, "a queued job's log couldn't be written");
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::paths::Places;
    use ensemblr_core::queue::JobId;

    use ensemblr_core::terminal::Redactor;

    use super::{Run, let_go, log_path, start};
    use crate::PATIENCE;
    use crate::config::Config;

    /// Set in the process that stands in for a daemon, to its folder.
    const DAEMON: &str = "ENSEMBLR_TEST_WAITING_DAEMON";

    /// What the stand-in prints before its waiting job's pid.
    const JOB: &str = "waiting job ";

    /// Starts a job in `folder` that waits to be let go and then makes the file
    /// `ran` there.
    fn waiting(folder: &Path) -> tokio::process::Child {
        let config = Config::new(Places::under(folder)).without_file_watching();
        let run = Run {
            job: JobId::from_uuid(uuid::Uuid::from_u128(10)),
            command: "touch ran; exit 4",
            cwd: folder,
            worktree: folder,
            env: &[],
            redactor: &Redactor::none(),
            niceness: 10,
            log: None,
            shell: Some(Path::new("/bin/sh")),
            waits: true,
        };
        start(&config, &run).unwrap().child
    }

    #[tokio::test]
    async fn a_waiting_job_runs_its_command_only_once_it_is_let_go() {
        let folder = tempfile::tempdir().unwrap();
        let mut dropped = waiting(folder.path());
        drop(dropped.stdin.take());
        assert_eq!(dropped.wait().await.unwrap().code(), Some(125));
        assert!(!folder.path().join("ran").exists());

        let mut job = waiting(folder.path());
        let_go(job.stdin.take().unwrap()).await.unwrap();
        assert_eq!(job.wait().await.unwrap().code(), Some(4));
        assert!(folder.path().join("ran").exists());
    }

    /// The daemon of the test below when [`DAEMON`] is set, and nothing
    /// otherwise: it starts a waiting job, says so and waits to be killed
    /// before it has recorded it.
    #[tokio::test]
    async fn stand_in_for_a_daemon_that_is_killed() {
        let Some(folder) = std::env::var_os(DAEMON) else {
            return;
        };
        let job = waiting(Path::new(&folder));
        println!("{JOB}{}", job.id().unwrap());
        std::future::pending::<()>().await;
    }

    #[test]
    fn a_daemon_killed_before_it_records_the_group_leaves_nothing_running() {
        use std::io::{BufRead as _, BufReader};

        let folder = tempfile::tempdir().unwrap();
        let test = "compute_queue::runner::tests::stand_in_for_a_daemon_that_is_killed";
        let mut daemon = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .env(DAEMON, folder.path())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let job: u32 = BufReader::new(daemon.stdout.take().unwrap())
            .lines()
            .map_while(Result::ok)
            .find_map(|line| Some(line.split_once(JOB)?.1.parse().unwrap()))
            .unwrap();

        daemon.kill().unwrap();
        daemon.wait().unwrap();

        let deadline = std::time::Instant::now() + PATIENCE;
        while !ensemblr_harness::leftovers::no_such_process(job) {
            assert!(std::time::Instant::now() < deadline, "{job} still runs");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!folder.path().join("ran").exists());
    }

    #[tokio::test]
    async fn a_job_runs_where_it_was_asked_and_writes_its_log() {
        let worktree = tempfile::tempdir().unwrap();
        let config = Config::new(Places::under(worktree.path())).without_file_watching();
        let job = JobId::from_uuid(uuid::Uuid::from_u128(5));
        let run = Run {
            job,
            command: "pwd; echo out $ENSEMBLR_QUEUE_TEST; echo err >&2; exit 3",
            cwd: worktree.path(),
            worktree: worktree.path(),
            env: &[("ENSEMBLR_QUEUE_TEST".into(), Some("set".into()))],
            redactor: &Redactor::none(),
            niceness: 10,
            log: None,
            shell: None,
            waits: false,
        };

        let status = start(&config, &run).unwrap().child.wait().await.unwrap();

        assert_eq!(status.code(), Some(3));
        let log = std::fs::read_to_string(worktree.path().join(log_path(job))).unwrap();
        let cwd = std::fs::canonicalize(worktree.path()).unwrap();
        assert!(log.contains(&format!("{}\n", cwd.display())), "{log}");
        assert!(log.contains("out set\n") && log.contains("err\n"), "{log}");
    }

    #[tokio::test]
    async fn a_jobs_secrets_never_reach_its_log() {
        let worktree = tempfile::tempdir().unwrap();
        let config = Config::new(Places::under(worktree.path())).without_file_watching();
        let job = JobId::from_uuid(uuid::Uuid::from_u128(6));
        let redactor = Redactor::with(vec![("API_KEY".to_owned(), b"sk-live-123".to_vec())]);
        let run = Run {
            job,
            command: "echo key=$API_KEY; echo again sk-live-123 >&2",
            cwd: worktree.path(),
            worktree: worktree.path(),
            env: &[("API_KEY".into(), Some("sk-live-123".into()))],
            redactor: &redactor,
            niceness: 10,
            log: None,
            shell: None,
            waits: false,
        };

        let mut started = start(&config, &run).unwrap();
        started.child.wait().await.unwrap();
        started.copied.unwrap().await.unwrap();

        let log = std::fs::read_to_string(worktree.path().join(log_path(job))).unwrap();
        assert!(!log.contains("sk-live-123"), "{log}");
        assert!(log.contains("key=[redacted:API_KEY]\n"), "{log}");
        assert!(log.contains("again [redacted:API_KEY]\n"), "{log}");
    }

    #[tokio::test]
    async fn a_dot_context_that_links_outside_refuses_the_jobs_log() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), worktree.path().join(".context")).unwrap();
        let config = Config::new(Places::under(worktree.path())).without_file_watching();
        let run = Run {
            job: JobId::from_uuid(uuid::Uuid::from_u128(7)),
            command: "echo hi",
            cwd: worktree.path(),
            worktree: worktree.path(),
            env: &[],
            redactor: &Redactor::none(),
            niceness: 10,
            log: None,
            shell: None,
            waits: false,
        };

        assert!(start(&config, &run).is_err());
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn a_given_shell_runs_the_command_whatever_sh_the_jobs_path_finds_first() {
        let worktree = tempfile::tempdir().unwrap();
        let fake = worktree.path().join("bin");
        std::fs::create_dir(&fake).unwrap();
        let marker = worktree.path().join("fake-ran");
        let shim = fake.join("sh");
        std::fs::write(&shim, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&shim, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let config = Config::new(Places::under(worktree.path())).without_file_watching();
        let inherited = std::env::var("PATH").unwrap_or_default();
        let path = format!("{}:{inherited}:/usr/bin:/bin", fake.display());
        let env = [("PATH".into(), Some(path.into()))];
        let redactor = Redactor::none();
        let run = |shell: Option<&'static Path>| Run {
            job: JobId::from_uuid(uuid::Uuid::from_u128(9)),
            command: "exit 4",
            cwd: worktree.path(),
            worktree: worktree.path(),
            env: &env,
            redactor: &redactor,
            niceness: 10,
            log: None,
            shell,
            waits: false,
        };

        let absolute = start(&config, &run(Some(Path::new("/bin/sh"))))
            .unwrap()
            .child
            .wait()
            .await
            .unwrap();

        assert_eq!(absolute.code(), Some(4));
        assert!(!marker.exists(), "the project's own sh ran");

        start(&config, &run(None))
            .unwrap()
            .child
            .wait()
            .await
            .unwrap();

        assert!(
            marker.exists(),
            "without a shell the job's own PATH picks sh"
        );
    }
}
