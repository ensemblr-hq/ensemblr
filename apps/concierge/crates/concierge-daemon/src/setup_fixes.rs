//! The fixes the daemon runs when the user asks from the Setup screen or
//! Settings' Diagnostics (ADR 0199): installing Claude Code or Codex on
//! macOS, and signing in to Codex. Claude Code's sign-in is
//! `claude_setup`'s.
//!
//! An Install runs the vendor's own script, or its Homebrew cask when
//! Homebrew is found, never with `sudo`. One runs at a time for a program,
//! and the user can stop it. When it ends the daemon looks again for the
//! program and restarts once no Task is busy, the way it takes in any
//! program it started without (ADR 0050, ADR 0025). `~/.local/bin` is added
//! last to the `PATH` it runs with, and no shell startup file is written.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;

use concierge_core::Harness;
use concierge_protocol::{
    Failure, FailureKind, FixAction, Fixes, HarnessFix, InstallProgress, InstallWay, SignInMethod,
    SignInProgress,
};
use ensemblr_harness::{
    ChildEnd, ChildRun, InstallContext, InstallError, InstallPlan, InstallWay as RunWay,
};
use tokio::sync::Mutex;

use crate::config::InstallSetting;
use crate::registry::{Registry, Shared, explain};
use ensemblr_update::daemon::Admitted;

/// How often a running Install is looked at, so the daemon looks for the
/// program as soon as it ends even when no client asks.
const WATCH_EVERY: Duration = Duration::from_millis(500);

/// What an Install or a Sign-in is refused with for a program that has none.
const NO_FIX: &str = "Concierge has no install or sign-in to run for that program.";

/// What an Install is refused with where the daemon installs nothing.
const NOT_HERE: &str = "Concierge installs programs on macOS only. Follow the program's setup \
                        guide, and Concierge carries on once it's installed.";

/// What a Sign-in to Codex is refused with while the daemon has no `codex`.
const NO_CODEX: &str = "Concierge can't find Codex yet, so there's nothing to sign in to.";

/// What a Sign-in to Codex is refused with while the daemon restarts to use
/// the `codex` it found.
const CODEX_RESTARTING: &str =
    "Concierge is restarting to use the Codex it found. Sign in once it's back.";

/// The daemon's side of installing a program and of Codex's sign-in.
#[derive(Debug, Default)]
pub(crate) struct SetupFixes {
    setting: InstallSetting,
    installs: Mutex<HashMap<Harness, InstallState>>,
    codex_sign_in: Mutex<CodexSignIn>,
}

/// The Install the daemon started for one program.
#[derive(Debug)]
enum InstallState {
    /// The installer runs. Dropping it stops it. It holds an admission, so
    /// a restart waits for it and no Install starts once one is due.
    Running {
        way: InstallWay,
        run: ChildRun,
        _admitted: Admitted,
    },
    /// The last one ended without installing the program.
    Failed {
        way: InstallWay,
        message: String,
        lines: Vec<String>,
        command: String,
    },
}

/// The sign-in to Codex the daemon started.
#[derive(Debug, Default)]
enum CodexSignIn {
    #[default]
    None,
    /// `codex login` runs and waits for the browser. Dropping it stops it.
    /// It holds an admission, like a running Install.
    Waiting(
        ChildRun,
        #[expect(dead_code, reason = "held for its drop")] Admitted,
    ),
    /// The last one ended without signing in.
    Failed { message: String, lines: Vec<String> },
}

/// How an Install stands after the daemon took in its end.
enum Settled {
    /// It still runs, or none was started.
    Open,
    /// It ended and installed the program.
    Installed,
    /// It ended without.
    Failed,
}

impl SetupFixes {
    /// Fixes run as `setting` says.
    pub(crate) fn new(setting: InstallSetting) -> Self {
        Self {
            setting,
            ..Self::default()
        }
    }

    /// Where an Install runs, or `None` where the daemon installs nothing:
    /// anywhere but macOS, unless a test fixed one.
    async fn context(&self, login_path: Option<&OsString>) -> Option<InstallContext> {
        match &self.setting {
            InstallSetting::Fixed(context) => Some(context.clone()),
            InstallSetting::System if cfg!(target_os = "macos") => {
                let home = PathBuf::from(std::env::var_os("HOME")?);
                let path = login_path
                    .cloned()
                    .or_else(|| std::env::var_os("PATH"))
                    .unwrap_or_default();
                let path = ensemblr_harness::with_local_bin(&path, &home);
                let context = InstallContext::new(&home, path);
                Some(match ensemblr_harness::find_brew().await {
                    Some(brew) => context.with_brew(brew),
                    None => context,
                })
            }
            InstallSetting::System => None,
        }
    }

    /// What an Install of `harness` can do from here, and where it stands,
    /// taking in how it ended if it has.
    pub(crate) async fn fixes(&self, shared: &Shared, harness: Harness) -> Fixes {
        if plan(harness).is_none() {
            return Fixes::default();
        }
        settle(shared, harness).await;
        let ways = match self.context(shared.login_path()).await {
            Some(context) if context.brew.is_some() => {
                vec![InstallWay::Vendor, InstallWay::Homebrew]
            }
            Some(_) => vec![InstallWay::Vendor],
            None => Vec::new(),
        };
        let install = match self.installs.lock().await.get(&harness) {
            None => None,
            Some(InstallState::Running { way, run, .. }) => Some(InstallProgress::Running {
                way: *way,
                lines: run.lines(),
            }),
            Some(InstallState::Failed {
                way,
                message,
                lines,
                command,
            }) => Some(InstallProgress::Failed {
                way: *way,
                message: message.clone(),
                lines: lines.clone(),
                command: command.clone(),
            }),
        };
        Fixes {
            install_ways: ways,
            install,
        }
    }

    /// Where the sign-in to Codex stands, taking in how it ended if it has.
    /// Once Codex is `logged_in`, one still waiting is stopped, since
    /// finishing it later would sign in over that, and one that failed is
    /// forgotten.
    pub(crate) async fn codex_sign_in_progress(&self, logged_in: bool) -> Option<SignInProgress> {
        let mut state = self.codex_sign_in.lock().await;
        *state = match std::mem::take(&mut *state) {
            CodexSignIn::Waiting(run, _) if run.is_finished() => codex_ended(run.end().await),
            CodexSignIn::Waiting(run, _) if logged_in => {
                run.stop().await;
                tracing::info!("stopped codex login: Codex is signed in");
                CodexSignIn::None
            }
            CodexSignIn::Failed { .. } if logged_in => CodexSignIn::None,
            other => other,
        };
        match &*state {
            CodexSignIn::None => None,
            CodexSignIn::Waiting(run, _) => Some(SignInProgress::Waiting {
                method: SignInMethod::Browser,
                lines: run.lines(),
            }),
            CodexSignIn::Failed { message, lines } => Some(SignInProgress::Failed {
                method: SignInMethod::Browser,
                message: message.clone(),
                lines: lines.clone(),
            }),
        }
    }

    /// Stops the sign-in to Codex, and forgets how the last one failed.
    pub(crate) async fn stop_codex_sign_in(&self) {
        // Held until `codex login` has stopped, so a new one can't start
        // and race it for the browser's callback port (ADR 0199).
        let mut state = self.codex_sign_in.lock().await;
        if let CodexSignIn::Waiting(run, _) = std::mem::take(&mut *state) {
            run.stop().await;
            tracing::info!("stopped codex login");
        }
    }

    /// Stops the Install of `harness`, and forgets how the last one failed.
    pub(crate) async fn stop_install(&self, harness: Harness) {
        // Held until the installer has stopped, so no new Install of it
        // starts on the same paths while it still runs (ADR 0199).
        let mut installs = self.installs.lock().await;
        if let Some(InstallState::Running { run, .. }) = installs.remove(&harness) {
            run.stop().await;
            tracing::info!(%harness, "stopped the install");
        }
    }
}

/// What is left of a sign-in to Codex that ended as `end`: nothing when it
/// worked, else why not and the last lines it printed.
fn codex_ended(end: ChildEnd) -> CodexSignIn {
    match end.problem("codex login") {
        None => {
            tracing::info!("signed in to Codex");
            CodexSignIn::None
        }
        Some(message) => {
            tracing::warn!(%message, "signing in to Codex failed");
            CodexSignIn::Failed {
                message,
                lines: end.lines,
            }
        }
    }
}

/// What is left of an Install of `harness` that ended as `end`: `None` when
/// it worked, else why not, the last lines it printed and the command to
/// copy.
fn install_ended(harness: Harness, way: InstallWay, end: ChildEnd) -> Option<InstallState> {
    let message = end.problem("The installer")?;
    let command = plan(harness)
        .map(|plan| plan.command_line(run_way(way)))
        .unwrap_or_default();
    Some(InstallState::Failed {
        way,
        message,
        lines: end.lines,
        command,
    })
}

/// What differs between the programs the daemon installs.
const fn plan(harness: Harness) -> Option<&'static InstallPlan> {
    match harness {
        Harness::ClaudeCode => Some(&ensemblr_claude::INSTALL_PLAN),
        Harness::Codex => Some(&ensemblr_codex::INSTALL_PLAN),
        Harness::Pi => None,
    }
}

const fn run_way(way: InstallWay) -> RunWay {
    match way {
        InstallWay::Vendor => RunWay::Script,
        InstallWay::Homebrew => RunWay::Homebrew,
    }
}

/// Takes in how the Install of `harness` ended, if it has. One that worked
/// makes the daemon look for the program again at once and restart once no
/// Task is busy.
async fn settle(shared: &Shared, harness: Harness) -> Settled {
    let settled = {
        let mut installs = shared.setup_fixes.installs.lock().await;
        match installs.remove(&harness) {
            Some(InstallState::Running { way, run, .. }) if run.is_finished() => {
                match install_ended(harness, way, run.end().await) {
                    None => Settled::Installed,
                    Some(failed) => {
                        tracing::warn!(%harness, "the install failed");
                        installs.insert(harness, failed);
                        Settled::Failed
                    }
                }
            }
            Some(other) => {
                installs.insert(harness, other);
                Settled::Open
            }
            None => Settled::Open,
        }
    };
    if matches!(settled, Settled::Installed) {
        tracing::info!(%harness, "installed; looking for it");
        took_in(shared, harness).await;
    }
    settled
}

/// Looks for the program an Install put on this Machine, at once, and has
/// the daemon restart to use it once no Task is busy.
async fn took_in(shared: &Shared, harness: Harness) {
    let places = shared.setup_fixes.places(shared.login_path()).await;
    if shared.claude_setup.took_in_install(harness, &places).await {
        shared.restart.request(false);
    }
}

impl SetupFixes {
    /// Where an Install puts a program: `~/.local/bin`, and Homebrew's
    /// `bin`, when there is a context to say.
    async fn places(&self, login_path: Option<&OsString>) -> Vec<PathBuf> {
        let Some(context) = self.context(login_path).await else {
            return Vec::new();
        };
        let mut places = vec![context.home.join(".local/bin")];
        if let Some(brew) = context.brew.as_ref().and_then(|brew| brew.parent()) {
            places.push(brew.to_path_buf());
        }
        places
    }
}

/// Watches the Install of `harness` until it ends, so the program is taken
/// in even when no client asks. It holds the state weakly: a daemon that
/// stops doesn't wait for an installer.
fn watch(shared: &Arc<Shared>, harness: Harness) {
    let shared: Weak<Shared> = Arc::downgrade(shared);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            let Some(shared) = shared.upgrade() else {
                return;
            };
            if !matches!(settle(&shared, harness).await, Settled::Open) {
                return;
            }
            let running = matches!(
                shared.setup_fixes.installs.lock().await.get(&harness),
                Some(InstallState::Running { .. })
            );
            if !running {
                return;
            }
        }
    });
}

/// Watches the Sign-in of `harness` until it ends, so its admission drops and
/// a restart that waited for it goes ahead even when no client asks. Weak,
/// like [`watch`].
pub(crate) fn watch_sign_in(shared: &Arc<Shared>, harness: Harness) {
    let shared: Weak<Shared> = Arc::downgrade(shared);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            let Some(shared) = shared.upgrade() else {
                return;
            };
            let progress = match harness {
                Harness::Codex => shared.setup_fixes.codex_sign_in_progress(false).await,
                _ => shared.claude_setup.sign_in_progress(false).await,
            };
            if !matches!(progress, Some(SignInProgress::Waiting { .. })) {
                return;
            }
        }
    });
}

/// Runs `stop` on a task of its own: a client that hangs up while it waits
/// stops only its wait, never the stop part-way, so what the stop holds
/// stays held until the program has stopped (ADR 0199).
async fn to_the_end(stop: impl Future<Output = ()> + Send + 'static) {
    if let Err(error) = tokio::spawn(stop).await {
        tracing::error!(%error, "stopping an Install or a Sign-in failed");
    }
}

impl Registry {
    /// Runs `fix`: an Install or a Sign-in for a Harness, or stops one.
    pub(crate) async fn fix_harness(&self, fix: HarnessFix) -> Result<(), Failure> {
        let HarnessFix { harness, action } = fix;
        match action {
            FixAction::Install { way } => self.install(harness, way).await,
            FixAction::StopInstall => {
                let shared = Arc::clone(&self.shared);
                to_the_end(async move { shared.setup_fixes.stop_install(harness).await }).await;
                Ok(())
            }
            FixAction::SignIn { method } => match harness {
                Harness::ClaudeCode => self.sign_in_claude(method).await,
                Harness::Codex => self.sign_in_codex().await,
                Harness::Pi => Err(Failure::new(FailureKind::Unsupported, NO_FIX)),
            },
            FixAction::StopSignIn => {
                let shared = Arc::clone(&self.shared);
                match harness {
                    Harness::ClaudeCode => {
                        to_the_end(async move { shared.claude_setup.stop_sign_in().await }).await;
                    }
                    Harness::Codex => {
                        to_the_end(async move { shared.setup_fixes.stop_codex_sign_in().await })
                            .await;
                    }
                    Harness::Pi => {}
                }
                Ok(())
            }
        }
    }

    /// Stops every sign-in the daemon started.
    pub(crate) async fn cancel_sign_in(&self) {
        self.shared.claude_setup.stop_sign_in().await;
        self.shared.setup_fixes.stop_codex_sign_in().await;
    }

    /// Starts the Install of `harness` the way `way` says, unless one runs.
    async fn install(&self, harness: Harness, way: InstallWay) -> Result<(), Failure> {
        let fixes = &self.shared.setup_fixes;
        let Some(plan) = plan(harness) else {
            return Err(Failure::new(FailureKind::Unsupported, NO_FIX));
        };
        let Some(context) = fixes.context(self.shared.login_path()).await else {
            return Err(Failure::new(FailureKind::Unsupported, NOT_HERE));
        };
        let mut installs = fixes.installs.lock().await;
        if matches!(installs.get(&harness), Some(InstallState::Running { .. })) {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!("{harness} is already being installed."),
            ));
        }
        let admitted = self.shared.admit()?;
        let started = match harness {
            Harness::ClaudeCode => ensemblr_claude::install(run_way(way), &context, None),
            _ => ensemblr_codex::install(run_way(way), &context, None),
        };
        let run = started.map_err(|error| match error {
            InstallError::NoHomebrew => Failure::new(
                FailureKind::InvalidRequest,
                "Homebrew isn't installed, so it can't install this.",
            ),
            InstallError::Start(_) => Failure::new(
                FailureKind::Internal,
                format!("Couldn't start the installer. ({})", explain(&error)),
            ),
        })?;
        tracing::info!(%harness, ?way, command = %plan.command_line(run_way(way)), "started the install");
        installs.insert(
            harness,
            InstallState::Running {
                way,
                run,
                _admitted: admitted,
            },
        );
        drop(installs);
        watch(&self.shared, harness);
        Ok(())
    }

    /// Starts `codex login`, which opens the browser, stopping one already
    /// waiting. [`Registry::check_setup`] says how it goes.
    async fn sign_in_codex(&self) -> Result<(), Failure> {
        let Some(backend) = &self.shared.codex else {
            let found = self.shared.claude_setup.found_harness(Harness::Codex);
            let message = if found { CODEX_RESTARTING } else { NO_CODEX };
            return Err(Failure::new(FailureKind::Unsupported, message));
        };
        let admitted = self.shared.admit()?;
        let mut state = self.shared.setup_fixes.codex_sign_in.lock().await;
        // The one waiting stops before the next starts: both would want the
        // browser, and the port it listens on.
        if let CodexSignIn::Waiting(run, _) = std::mem::take(&mut *state) {
            run.stop().await;
        }
        let run = backend.codex().sign_in(None).map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't start codex login. ({})", explain(&error)),
            )
        })?;
        tracing::info!("started codex login");
        *state = CodexSignIn::Waiting(run, admitted);
        drop(state);
        watch_sign_in(&self.shared, Harness::Codex);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
