//! The fixes the daemon runs when the user asks from the Setup screen or
//! Settings' Diagnostics (ADR 0199): installing Claude Code, Codex or Muse Code
//! on macOS, and signing in to Codex or Muse Code. Claude Code's sign-in is
//! `claude_setup`'s.
//!
//! An Install runs the vendor's own script, or its Homebrew cask when
//! Homebrew is found, never with `sudo`. One runs at a time for a program,
//! and the user can stop it. When it ends the daemon looks again for the
//! program and restarts once no Task is busy, the way it takes in any
//! program it started without (ADR 0050, ADR 0025). `~/.local/bin` is added
//! last to the `PATH` it runs with, and no shell startup file is written.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex, PoisonError, Weak};
use std::time::Duration;

use concierge_core::Harness;
use concierge_protocol::{
    Failure, FailureKind, FixAction, Fixes, HarnessFix, InstallProgress, InstallWay, SignInCode,
    SignInMethod, SignInProgress,
};
use ensemblr_harness::{
    ChildEnd, ChildRun, InstallContext, InstallError, InstallPlan, InstallWay as RunWay,
    LoginStatus,
};
use tokio::sync::Mutex;
use tokio::task::{JoinError, JoinHandle};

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

/// What a Sign-in to Muse Code is refused with while the daemon has no `muse`.
const NO_MUSE: &str = "Concierge can't find Muse Code yet, so there's nothing to sign in to.";

/// What a Sign-in to Muse Code is refused with while the daemon restarts to use
/// the `muse` it found.
const MUSE_RESTARTING: &str =
    "Concierge is restarting to use the Muse Code it found. Sign in once it's back.";

/// How long the Muse Code sign-in waits for the user.
const MUSE_SIGN_IN_LIMIT: Duration = Duration::from_mins(15);

/// The daemon's side of installing a program and of Codex's and Muse Code's
/// sign-ins.
#[derive(Debug, Default)]
pub(crate) struct SetupFixes {
    setting: InstallSetting,
    installs: Mutex<HashMap<Harness, InstallState>>,
    sign_ins: Mutex<HashMap<Harness, HarnessSignIn>>,
    /// The Harnesses that already said they were signed in when their sign-in
    /// started, as they do of a login that ran out. Their word then doesn't say
    /// that this one is done.
    renewed: StdMutex<HashSet<Harness>>,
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

/// The sign-in to one Harness the daemon started, other than Claude Code's.
#[derive(Debug, Default)]
enum HarnessSignIn {
    #[default]
    None,
    /// The sign-in runs and waits for the user. Dropping it stops it. It
    /// holds an admission, like a running Install.
    Waiting(
        SignInRun,
        #[expect(dead_code, reason = "held for its drop")] Admitted,
    ),
    /// The last one ended without signing in.
    Failed { message: String, lines: Vec<String> },
}

/// A running sign-in.
#[derive(Debug)]
enum SignInRun {
    /// `codex login`, which waits for the browser.
    Codex(ChildRun),
    /// Muse Code's code and page sign-in, over `muse serve`.
    Muse(MuseRun),
}

/// Muse Code's sign-in on its own task, stopped when dropped.
#[derive(Debug)]
struct MuseRun {
    task: JoinHandle<Result<(), String>>,
    code: Arc<StdMutex<Option<SignInCode>>>,
}

impl Drop for MuseRun {
    /// Stops the sign-in, which ends its `muse serve`.
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl SignInRun {
    /// Whether it has ended.
    fn is_finished(&self) -> bool {
        match self {
            Self::Codex(run) => run.is_finished(),
            Self::Muse(run) => run.task.is_finished(),
        }
    }

    /// Stops it, and returns once it has stopped.
    async fn stop(self) {
        match self {
            Self::Codex(run) => run.stop().await,
            Self::Muse(mut run) => {
                run.task.abort();
                if let Err(error) = (&mut run.task).await
                    && !error.is_cancelled()
                {
                    tracing::warn!(%error, "the Muse Code sign-in failed while stopping");
                }
            }
        }
    }

    /// What the UIs show while it waits.
    fn waiting(&self) -> SignInProgress {
        match self {
            Self::Codex(run) => SignInProgress::Waiting {
                method: SignInMethod::Browser,
                lines: run.lines(),
                code: None,
            },
            Self::Muse(run) => SignInProgress::Waiting {
                method: SignInMethod::DeviceCode,
                lines: Vec::new(),
                code: run
                    .code
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
            },
        }
    }

    /// Takes in how it ended.
    async fn ended(self) -> HarnessSignIn {
        match self {
            Self::Codex(run) => codex_ended(run.end().await),
            Self::Muse(mut run) => muse_ended((&mut run.task).await),
        }
    }
}

/// What a Muse Code sign-in that ended with `outcome` leaves behind.
fn muse_ended(outcome: Result<Result<(), String>, JoinError>) -> HarnessSignIn {
    let message = match outcome {
        Ok(Ok(())) => {
            tracing::info!("signed in to Muse Code");
            return HarnessSignIn::None;
        }
        Ok(Err(message)) => message,
        Err(error) => error.to_string(),
    };
    tracing::warn!(%message, "signing in to Muse Code failed");
    HarnessSignIn::Failed {
        message,
        lines: Vec::new(),
    }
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
                if from_homebrew(shared, harness).await {
                    vec![InstallWay::Homebrew, InstallWay::Vendor]
                } else {
                    vec![InstallWay::Vendor, InstallWay::Homebrew]
                }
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

    /// Notes whether the sign-in to `harness` that starts `renews` a login: the
    /// Harness didn't say that it is signed out. One that couldn't be asked may
    /// claim its old login the next time.
    fn note_renews(&self, harness: Harness, renews: bool) {
        let mut renewed = self.renewed.lock().unwrap_or_else(PoisonError::into_inner);
        if renews {
            renewed.insert(harness);
        } else {
            renewed.remove(&harness);
        }
    }

    /// Whether the last sign-in to `harness` renews one it still claims.
    fn renews(&self, harness: Harness) -> bool {
        self.renewed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&harness)
    }

    /// Whether a sign-in to `harness` was waiting when it was last looked at.
    pub(crate) async fn is_signing_in(&self, harness: Harness) -> bool {
        matches!(
            self.sign_ins.lock().await.get(&harness),
            Some(HarnessSignIn::Waiting(..))
        )
    }

    /// Where the sign-in to `harness` stands, taking in how it ended if it
    /// has. Once the Harness is `logged_in`, one still waiting is stopped,
    /// since finishing it later would sign in over that, and one that failed
    /// is forgotten. One that renews a login runs to its own end.
    pub(crate) async fn harness_sign_in_progress(
        &self,
        harness: Harness,
        logged_in: bool,
    ) -> Option<SignInProgress> {
        let mut sign_ins = self.sign_ins.lock().await;
        let logged_in = logged_in && !self.renews(harness);
        let state = sign_ins.remove(&harness).unwrap_or_default();
        let state = match state {
            HarnessSignIn::Waiting(run, _) if run.is_finished() => run.ended().await,
            HarnessSignIn::Waiting(run, _) if logged_in => {
                run.stop().await;
                tracing::info!(%harness, "stopped the sign-in: it is signed in");
                HarnessSignIn::None
            }
            HarnessSignIn::Failed { .. } if logged_in => HarnessSignIn::None,
            other => other,
        };
        let progress = match &state {
            HarnessSignIn::None => None,
            HarnessSignIn::Waiting(run, _) => Some(run.waiting()),
            HarnessSignIn::Failed { message, lines } => Some(SignInProgress::Failed {
                method: sign_in_method(harness),
                message: message.clone(),
                why: None,
                lines: lines.clone(),
            }),
        };
        if !matches!(state, HarnessSignIn::None) {
            sign_ins.insert(harness, state);
        }
        progress
    }

    /// Stops the sign-in to `harness`, and forgets how the last one failed.
    /// Returns once it has stopped.
    ///
    /// The sign-ins stay locked until then, so a new one can't start and race
    /// it for the browser's callback port (ADR 0199).
    pub(crate) async fn stop_harness_sign_in(&self, harness: Harness) {
        let mut sign_ins = self.sign_ins.lock().await;
        if let Some(HarnessSignIn::Waiting(run, _)) = sign_ins.remove(&harness) {
            run.stop().await;
            tracing::info!(%harness, "stopped the sign-in");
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
fn codex_ended(end: ChildEnd) -> HarnessSignIn {
    match end.problem("codex login") {
        None => {
            tracing::info!("signed in to Codex");
            HarnessSignIn::None
        }
        Some(message) => {
            tracing::warn!(%message, "signing in to Codex failed");
            HarnessSignIn::Failed {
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
        Harness::Muse => Some(&ensemblr_muse::INSTALL_PLAN),
        Harness::Pi => None,
    }
}

/// Whether the program the daemon runs for `harness` is one it updates, Codex
/// or Muse Code, and is Homebrew's. The vendor's installer would leave that one
/// as it is and put a second beside it, which the login shell's `PATH` may
/// never reach.
async fn from_homebrew(shared: &Shared, harness: Harness) -> bool {
    let program = match harness {
        Harness::Codex => shared
            .codex
            .as_ref()
            .map(|backend| backend.codex().program()),
        Harness::Muse => shared.muse.as_ref().map(|backend| backend.muse().program()),
        Harness::ClaudeCode | Harness::Pi => None,
    };
    let (Some(program), Some(plan)) = (program, plan(harness)) else {
        return false;
    };
    tokio::fs::canonicalize(program)
        .await
        .is_ok_and(|program| plan.update_way(&program) == RunWay::Homebrew)
}

/// How the sign-in the daemon starts for `harness` works.
const fn sign_in_method(harness: Harness) -> SignInMethod {
    match harness {
        Harness::Muse => SignInMethod::DeviceCode,
        _ => SignInMethod::Browser,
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
/// Task is busy. Returns whether it still runs: `false` when none was
/// started or it has ended.
async fn settle(shared: &Shared, harness: Harness) -> bool {
    {
        let mut installs = shared.setup_fixes.installs.lock().await;
        match installs.remove(&harness) {
            Some(InstallState::Running { way, run, .. }) if run.is_finished() => {
                if let Some(failed) = install_ended(harness, way, run.end().await) {
                    tracing::warn!(%harness, "the install failed");
                    installs.insert(harness, failed);
                    return false;
                }
            }
            Some(other) => {
                let running = matches!(other, InstallState::Running { .. });
                installs.insert(harness, other);
                return running;
            }
            None => return false,
        }
    }
    tracing::info!(%harness, "installed; looking for it");
    took_in(shared, harness).await;
    false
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
            if !settle(&shared, harness).await {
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
                Harness::Codex | Harness::Muse => {
                    shared
                        .setup_fixes
                        .harness_sign_in_progress(harness, false)
                        .await
                }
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
                Harness::Muse => self.sign_in_muse().await,
                Harness::Pi => Err(Failure::new(FailureKind::Unsupported, NO_FIX)),
            },
            FixAction::StopSignIn => {
                let shared = Arc::clone(&self.shared);
                match harness {
                    Harness::ClaudeCode => {
                        to_the_end(async move { shared.claude_setup.stop_sign_in().await }).await;
                    }
                    Harness::Codex | Harness::Muse => {
                        to_the_end(async move {
                            shared.setup_fixes.stop_harness_sign_in(harness).await;
                        })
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
        for harness in [Harness::Codex, Harness::Muse] {
            self.shared.setup_fixes.stop_harness_sign_in(harness).await;
        }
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
            Harness::Muse => ensemblr_muse::install(run_way(way), &context, None),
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
    ///
    /// The one waiting stops before the next starts: both would want the
    /// browser, and the port it listens on.
    ///
    /// # Errors
    ///
    /// Codex isn't installed or ready, new work isn't admitted, or
    /// `codex login` doesn't start.
    async fn sign_in_codex(&self) -> Result<(), Failure> {
        let Some(backend) = &self.shared.codex else {
            let found = self.shared.claude_setup.found_harness(Harness::Codex);
            let message = if found { CODEX_RESTARTING } else { NO_CODEX };
            return Err(Failure::new(FailureKind::Unsupported, message));
        };
        let admitted = self.shared.admit()?;
        let renews = !matches!(
            backend.codex().login_status().await,
            Ok(LoginStatus::LoggedOut)
        );
        let mut sign_ins = self.shared.setup_fixes.sign_ins.lock().await;
        if let Some(HarnessSignIn::Waiting(run, _)) = sign_ins.remove(&Harness::Codex) {
            run.stop().await;
        }
        let run = backend.codex().sign_in(None).map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't start codex login. ({})", explain(&error)),
            )
        })?;
        tracing::info!("started codex login");
        let fixes = &self.shared.setup_fixes;
        fixes.note_renews(Harness::Codex, renews);
        sign_ins.insert(
            Harness::Codex,
            HarnessSignIn::Waiting(SignInRun::Codex(run), admitted),
        );
        drop(sign_ins);
        watch_sign_in(&self.shared, Harness::Codex);
        Ok(())
    }

    /// Starts Muse Code's code and page sign-in, stopping one already
    /// waiting. [`Registry::check_setup`] says the code and how it goes.
    async fn sign_in_muse(&self) -> Result<(), Failure> {
        let Some(backend) = &self.shared.muse else {
            let found = self.shared.claude_setup.found_harness(Harness::Muse);
            let message = if found { MUSE_RESTARTING } else { NO_MUSE };
            return Err(Failure::new(FailureKind::Unsupported, message));
        };
        let admitted = self.shared.admit()?;
        let renews = !matches!(backend.muse().signed_in().await, Ok(false));
        let mut sign_ins = self.shared.setup_fixes.sign_ins.lock().await;
        if let Some(HarnessSignIn::Waiting(run, _)) = sign_ins.remove(&Harness::Muse) {
            run.stop().await;
        }
        let code = Arc::new(StdMutex::new(None));
        let (muse, told) = (backend.muse().clone(), Arc::clone(&code));
        let task = tokio::spawn(async move {
            muse.sign_in(MUSE_SIGN_IN_LIMIT, |shown| {
                *told.lock().unwrap_or_else(PoisonError::into_inner) = Some(SignInCode {
                    code: shown.code,
                    url: shown.url,
                });
            })
            .await
            .map_err(|error| explain(&error))
        });
        tracing::info!("started the Muse Code sign-in");
        let fixes = &self.shared.setup_fixes;
        fixes.note_renews(Harness::Muse, renews);
        sign_ins.insert(
            Harness::Muse,
            HarnessSignIn::Waiting(SignInRun::Muse(MuseRun { task, code }), admitted),
        );
        drop(sign_ins);
        watch_sign_in(&self.shared, Harness::Muse);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
