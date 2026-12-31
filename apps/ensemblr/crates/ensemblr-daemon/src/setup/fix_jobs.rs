//! What each Install and each Sign-in runs (ADR 0199): which program, with
//! what, and how it ends. [`Job::run`] returns when the program has ended,
//! or the user stopped it; `fix_runs` keeps the report in step.
//!
//! No job calls `sudo` or asks for a password. A job reads no credential:
//! the programs sign themselves in.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ensemblr_base::ClaudeSignInFailure;
use ensemblr_claude::{Cli, SignInEnd, SignInMethod, sign_in_end};
use ensemblr_codex::Codex;
use ensemblr_core::HarnessId;
use ensemblr_core::setup::{FixKind, Program, RunState, Way};
use ensemblr_harness::{
    ChildEnd, ChildRun, INSTALL_TIMEOUT, InstallContext, InstallWay, LineSink, LocateError,
    RunOptions, find_brew_in, without_inherited_ensemblr,
};
use ensemblr_muse::Muse;
use tokio::process::Command;
use tokio::sync::oneshot;

use super::{checks, gh_archive, git_identity};
use crate::shared::Shared;
use crate::spawn;

/// How often a stopped-or-finished child is looked for.
const WATCH: Duration = Duration::from_millis(100);

/// How long a stopped archive download is waited for before its row clears.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// How a run ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Ended {
    /// The program did what it was asked.
    Done,
    /// It didn't: why, in a line, a sign-in to Claude Code's also as data, and
    /// the last lines it printed.
    Failed {
        message: String,
        why: Option<ClaudeSignInFailure>,
        lines: Vec<String>,
    },
    /// The user stopped it.
    Stopped,
}

impl Ended {
    /// A run that failed for `message` before it printed anything.
    fn failed(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
            why: None,
            lines: Vec::new(),
        }
    }

    /// A sign-in to Claude Code that failed for `why`, `lines` the last it
    /// printed.
    fn claude_sign_in(why: ClaudeSignInFailure, lines: Vec<String>) -> Self {
        Self::Failed {
            message: why.to_string(),
            why: Some(why),
            lines,
        }
    }

    /// A sign-in to Claude Code whose program no search found, as `error`
    /// says.
    fn claude_not_found(error: LocateError) -> Self {
        let LocateError::NotFound { program, searched } = error;
        let why = ClaudeSignInFailure::NotFound {
            program,
            directories: searched.len(),
        };
        Self::claude_sign_in(why, Vec::new())
    }
}

/// What a sign-in by code hands its code and page to.
pub(super) type CodeSink = Arc<dyn Fn(String, String) + Send + Sync>;

/// One Install or Sign-in the daemon can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Job {
    /// `xcode-select --install`, then waiting for git to appear.
    GitInstall,
    /// `brew install gh`.
    GhBrew,
    /// Installs GitLab CLI through Homebrew.
    GlabBrew,
    /// GitHub's release archive, checked.
    GhArchive,
    /// A Harness's script or cask.
    HarnessInstall(HarnessId, InstallWay),
    /// `gh auth login --web`.
    GhSignIn,
    /// `claude auth login`.
    ClaudeSignIn(SignInMethod),
    /// `codex login`.
    CodexSignIn,
    /// Muse Code's device-code sign-in, over MSP.
    MuseSignIn,
}

impl Job {
    /// The job for what the user asked, or `None` when this daemon doesn't
    /// do it: an Install off macOS, a way the program hasn't, Pi.
    pub(super) fn plan(
        program: Program,
        kind: FixKind,
        way: Way,
        installs_here: bool,
    ) -> Option<Self> {
        match (kind, program, way) {
            (FixKind::Install, Program::Git, Way::Vendor) if installs_here => {
                Some(Self::GitInstall)
            }
            (FixKind::Install, Program::Glab, Way::Homebrew) if installs_here => {
                Some(Self::GlabBrew)
            }
            (FixKind::Install, Program::Gh, Way::Homebrew) if installs_here => Some(Self::GhBrew),
            (FixKind::Install, Program::Gh, Way::Vendor) if installs_here => Some(Self::GhArchive),
            (
                FixKind::Install,
                Program::Harness(
                    harness @ (HarnessId::ClaudeCode | HarnessId::Codex | HarnessId::Muse),
                ),
                Way::Vendor | Way::Homebrew,
            ) if installs_here => {
                let how = if way == Way::Homebrew {
                    InstallWay::Homebrew
                } else {
                    InstallWay::Script
                };
                Some(Self::HarnessInstall(harness, how))
            }
            (FixKind::SignIn, Program::Gh, Way::Vendor) => Some(Self::GhSignIn),
            (FixKind::SignIn, Program::Harness(HarnessId::ClaudeCode), Way::Vendor) => {
                Some(Self::ClaudeSignIn(SignInMethod::Subscription))
            }
            (FixKind::SignIn, Program::Harness(HarnessId::ClaudeCode), Way::Console) => {
                Some(Self::ClaudeSignIn(SignInMethod::Console))
            }
            (FixKind::SignIn, Program::Harness(HarnessId::Codex), Way::Vendor) => {
                Some(Self::CodexSignIn)
            }
            (FixKind::SignIn, Program::Harness(HarnessId::Muse), Way::Vendor) => {
                Some(Self::MuseSignIn)
            }
            _ => None,
        }
    }

    /// Where a run of it starts: a Sign-in that opens a browser says so at
    /// once; `gh`'s and Muse Code's wait for their code.
    pub(super) const fn first_state(self) -> RunState {
        match self {
            Self::ClaudeSignIn(_) | Self::CodexSignIn => RunState::WaitingForBrowser,
            _ => RunState::Running,
        }
    }

    /// Runs it until it ends or `stop` fires. `sink` hears what the program
    /// prints, and `code` the one-time code to approve, when the job has one.
    pub(super) async fn run(
        self,
        shared: &Arc<Shared>,
        sink: LineSink,
        code: CodeSink,
        mut stop: oneshot::Receiver<()>,
    ) -> Ended {
        match self {
            Self::GitInstall => git_install(shared, sink, stop).await,
            Self::GhBrew => brew_install(shared, "gh", sink, stop).await,
            Self::GlabBrew => brew_install(shared, "glab", sink, stop).await,
            Self::GhArchive => gh_archive(shared, sink, stop).await,
            Self::HarnessInstall(harness, way) => {
                harness_install(shared, harness, way, sink, stop).await
            }
            Self::GhSignIn => gh_sign_in(shared, sink, stop).await,
            Self::ClaudeSignIn(method) => claude_sign_in(shared, method, sink, &mut stop).await,
            Self::CodexSignIn => codex_sign_in(shared, sink, &mut stop).await,
            Self::MuseSignIn => muse_sign_in(shared, code, &mut stop).await,
        }
    }
}

/// Waits for `run` to end, or for `stop`, which stops it. A Stop that lands
/// just after the program ended keeps its end: it did what it was asked.
async fn wait(run: ChildRun, stop: &mut oneshot::Receiver<()>) -> Option<ChildEnd> {
    wait_for(run, stop, true).await
}

/// [`wait`]; with `finished_wins` false a Stop always wins, for a caller
/// that goes on to wait on `stop` again (a spent receiver can't be).
async fn wait_for(
    run: ChildRun,
    stop: &mut oneshot::Receiver<()>,
    finished_wins: bool,
) -> Option<ChildEnd> {
    loop {
        tokio::select! {
            _ = &mut *stop => {
                if finished_wins && run.is_finished() {
                    return Some(run.end().await);
                }
                run.stop().await;
                return None;
            }
            () = tokio::time::sleep(WATCH) => {
                if run.is_finished() {
                    return Some(run.end().await);
                }
            }
        }
    }
}

/// What a finished child came to: done when it exited well.
fn outcome(end: Option<ChildEnd>, what: &str) -> Ended {
    let Some(end) = end else {
        return Ended::Stopped;
    };
    match end.problem(what) {
        None => Ended::Done,
        Some(message) => Ended::Failed {
            message,
            why: None,
            lines: end.lines,
        },
    }
}

fn install_options(sink: LineSink) -> RunOptions {
    RunOptions::new(INSTALL_TIMEOUT)
        .keeping(200)
        .in_own_group()
        .on_line(sink)
}

/// What an Install's programs are given: the user's home and the daemon's
/// `PATH`, `~/.local/bin` on it last.
fn context(shared: &Shared) -> InstallContext {
    let config = &shared.config;
    let home = config.harness_homes.home.clone();
    let path = ensemblr_harness::with_local_bin(&config.path, &home);
    InstallContext::new(home, path).with_curl(&config.installs.curl)
}

async fn brew_of(shared: &Shared) -> Option<PathBuf> {
    find_brew_in(&shared.config.installs.brew_directories).await
}

async fn git_install(
    shared: &Arc<Shared>,
    sink: LineSink,
    mut stop: oneshot::Receiver<()>,
) -> Ended {
    let mut command = Command::new(&shared.config.installs.xcode_select);
    command.arg("--install").stdin(std::process::Stdio::null());
    without_inherited_ensemblr(&mut command);
    let run = match ChildRun::start(&mut command, install_options(sink)) {
        Ok(run) => run,
        Err(error) => return Ended::failed(format!("Couldn't start xcode-select: {error}")),
    };
    let ended = wait_for(run, &mut stop, false).await;
    // "Already installed" is the answer to a second ask, not a failure.
    let already = ended.as_ref().is_some_and(|end| {
        end.lines
            .iter()
            .any(|line| line.contains("already installed"))
    });
    match outcome(ended, "xcode-select") {
        Ended::Done => wait_for_git(shared, &mut stop).await,
        _ if already => wait_for_git(shared, &mut stop).await,
        other => other,
    }
}

/// Asks `git --version` every [`Installs::poll`] until it answers: the
/// Command Line Tools install in a window of macOS's own.
///
/// [`Installs::poll`]: crate::config::Installs::poll
async fn wait_for_git(shared: &Shared, stop: &mut oneshot::Receiver<()>) -> Ended {
    let config = &shared.config;
    let give_up = tokio::time::Instant::now() + INSTALL_TIMEOUT;
    loop {
        // Not while it is still the stub: that would raise Apple's dialog again.
        let probe = async {
            if checks::git_is_stub(config).await {
                false
            } else {
                let mut command = spawn::command(config, &config.git);
                command.arg("--version").kill_on_drop(true);
                matches!(command.output().await, Ok(out) if out.status.success())
            }
        };
        // A probe that hangs (git on a stalled disk) neither outlasts Stop
        // nor the deadline.
        let works = tokio::select! {
            _ = &mut *stop => return Ended::Stopped,
            works = tokio::time::timeout_at(give_up, probe) => works.unwrap_or(false),
        };
        if works {
            return Ended::Done;
        }
        if tokio::time::Instant::now() >= give_up {
            return Ended::failed("git didn't appear within 15 minutes.");
        }
        tokio::select! {
            _ = &mut *stop => return Ended::Stopped,
            () = tokio::time::sleep(config.installs.poll) => {}
        }
    }
}

/// Installs `formula` with Homebrew for `shared`.
///
/// `sink` receives the output lines and `stop` cancels the run. Returns how it ended.
async fn brew_install(
    shared: &Arc<Shared>,
    formula: &str,
    sink: LineSink,
    mut stop: oneshot::Receiver<()>,
) -> Ended {
    let Some(brew) = brew_of(shared).await else {
        return Ended::failed("Homebrew isn't installed.");
    };
    let context = context(shared);
    let mut command = Command::new(brew);
    command
        .args(["install", formula])
        .env("HOME", &context.home)
        .env("PATH", &context.path);
    without_inherited_ensemblr(&mut command);
    match ChildRun::start(&mut command, install_options(sink)) {
        Ok(run) => outcome(wait(run, &mut stop).await, "Homebrew"),
        Err(error) => Ended::failed(format!("Couldn't start Homebrew: {error}")),
    }
}

async fn gh_archive(
    shared: &Arc<Shared>,
    sink: LineSink,
    mut stop: oneshot::Receiver<()>,
) -> Ended {
    let installs = shared.config.installs.clone();
    let home = shared.config.harness_homes.home.clone();
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    let mut work = tokio::task::spawn_blocking(move || {
        gh_archive::install(
            &installs,
            &home,
            gh_archive::arch(),
            &|line| sink(line),
            &flag,
        )
    });
    tokio::select! {
        _ = &mut stop => {
            cancelled.store(true, Ordering::Relaxed);
            // Keep the run until its thread has seen the flag, so a second
            // Install can't start beside it. shortcut: a stalled connection
            // holds the thread until its request times out, so wait only so long.
            let _ended = tokio::time::timeout(STOP_WAIT, &mut work).await;
            Ended::Stopped
        }
        done = &mut work => match done {
            Ok(Ok(())) => Ended::Done,
            Ok(Err(gh_archive::ArchiveError::Stopped)) => Ended::Stopped,
            Ok(Err(error)) => Ended::failed(format!("{error}.")),
            Err(error) => Ended::failed(format!("The download stopped unexpectedly: {error}.")),
        },
    }
}

/// Runs `harness`'s installer the way `way` says, lines going to `sink`,
/// until it ends or `stop` fires. Returns how it ended.
async fn harness_install(
    shared: &Arc<Shared>,
    harness: HarnessId,
    way: InstallWay,
    sink: LineSink,
    mut stop: oneshot::Receiver<()>,
) -> Ended {
    let mut context = context(shared);
    if way == InstallWay::Homebrew {
        match brew_of(shared).await {
            Some(brew) => context = context.with_brew(brew),
            None => return Ended::failed("Homebrew isn't installed."),
        }
    }
    let started = match harness {
        HarnessId::ClaudeCode => ensemblr_claude::install(way, &context, Some(sink)),
        HarnessId::Codex => ensemblr_codex::install(way, &context, Some(sink)),
        HarnessId::Muse => ensemblr_muse::install(way, &context, Some(sink)),
        HarnessId::Pi | HarnessId::Fake => {
            return Ended::failed("Ensemblr doesn't install this one.");
        }
    };
    match started {
        Ok(run) => outcome(wait(run, &mut stop).await, "The installer"),
        Err(error) => Ended::failed(format!("{error}.")),
    }
}

/// Runs GitHub's web sign-in for `shared`, streaming output to `sink` until
/// completion or `stop`, and returns the sign-in and Git identity setup outcome.
/// Identity setup failures remain visible as failures because completed slots
/// disappear immediately, including their explanation of password prompts.
async fn gh_sign_in(
    shared: &Arc<Shared>,
    sink: LineSink,
    mut stop: oneshot::Receiver<()>,
) -> Ended {
    let config = &shared.config;
    let mut command = spawn::command(config, &config.gh);
    command
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .args([
            "auth",
            "login",
            "--hostname",
            "github.com",
            "--git-protocol",
            "https",
            "--web",
        ]);
    let options = RunOptions::new(config.installs.sign_in_limit).on_line(Arc::clone(&sink));
    let run = match ChildRun::start(&mut command, options) {
        Ok(run) => run,
        Err(error) => return Ended::failed(format!("Couldn't start gh: {error}")),
    };
    let ended = outcome(wait(run, &mut stop).await, "GitHub sign-in");
    if ended == Ended::Done
        && let Err(problem) = git_identity::after_sign_in(config).await
    {
        tracing::warn!(%problem, "signed in to GitHub, but git isn't set up to use it");
        return Ended::failed(format!(
            "Signed in, but git isn't set up to use it: {problem}. Run `gh auth setup-git` yourself."
        ));
    }
    ended
}

/// Where a Harness's program is: a test's, else the probe's, else the login
/// shell's search.
fn harness_program(shared: &Shared, harness: HarnessId) -> Option<PathBuf> {
    let config = &shared.config;
    config
        .installs
        .harness_programs
        .iter()
        .find(|(id, _)| *id == harness)
        .map(|(_, path)| path.clone())
        .or_else(|| {
            shared
                .live
                .hub
                .harnesses()
                .into_iter()
                .find(|info| info.harness == harness)
                .and_then(|info| info.program)
        })
}

/// Runs `claude auth login` for `method`, each line it prints going to `sink`,
/// until it ends or `stop` hears. Returns how it ended.
async fn claude_sign_in(
    shared: &Arc<Shared>,
    method: SignInMethod,
    sink: LineSink,
    stop: &mut oneshot::Receiver<()>,
) -> Ended {
    let cli = match harness_program(shared, HarnessId::ClaudeCode) {
        Some(program) => Cli::at(program),
        None => match Cli::locate().await {
            Ok(cli) => cli,
            Err(error) => return Ended::claude_not_found(error),
        },
    };
    let limit = shared.config.installs.sign_in_limit;
    let run = match cli.sign_in_run_for(method, limit, Some(sink)) {
        Ok(run) => run,
        Err(why) => return Ended::claude_sign_in(why, Vec::new()),
    };
    let Some(end) = wait(run, stop).await else {
        return Ended::Stopped;
    };
    match sign_in_end(&end) {
        SignInEnd::SignedIn => Ended::Done,
        SignInEnd::Failed(why) => Ended::claude_sign_in(why, end.lines),
    }
}

async fn codex_sign_in(
    shared: &Arc<Shared>,
    sink: LineSink,
    stop: &mut oneshot::Receiver<()>,
) -> Ended {
    let codex = match harness_program(shared, HarnessId::Codex) {
        Some(program) => Codex::at(program),
        None => match Codex::locate().await {
            Ok(codex) => codex,
            Err(error) => return Ended::failed(format!("Codex isn't installed: {error}")),
        },
    };
    match codex.sign_in_for(shared.config.installs.sign_in_limit, Some(sink)) {
        Ok(run) => outcome(wait(run, stop).await, "Codex sign-in"),
        Err(error) => Ended::failed(format!("Couldn't start Codex: {error}")),
    }
}

/// Signs Muse Code in by device code: `code` gets the code and the page to
/// approve it on. Ends when the program says it is signed in, fails, or
/// `stop` fires.
async fn muse_sign_in(
    shared: &Arc<Shared>,
    code: CodeSink,
    stop: &mut oneshot::Receiver<()>,
) -> Ended {
    let muse = match harness_program(shared, HarnessId::Muse) {
        Some(program) => Muse::new(program),
        None => match Muse::locate().await {
            Ok(muse) => muse,
            Err(error) => return Ended::failed(format!("Muse Code isn't installed: {error}")),
        },
    };
    let signing_in = muse.sign_in(shared.config.installs.sign_in_limit, move |found| {
        code(found.code, found.url);
    });
    tokio::select! {
        _ = stop => Ended::Stopped,
        signed_in = signing_in => match signed_in {
            Ok(()) => Ended::Done,
            Err(error) => Ended::failed(format!("Muse Code sign-in failed: {error}")),
        },
    }
}

#[cfg(test)]
mod tests;
