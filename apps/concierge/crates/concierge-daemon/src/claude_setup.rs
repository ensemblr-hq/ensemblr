//! Whether the user's Harnesses are set up for Concierge, and signing in to
//! Claude Code (ADR 0050, ADR 0200): what
//! [`Request::CheckSetup`](concierge_protocol::Request) answers, which the
//! Setup screen and Settings' Diagnostics show.
//!
//! A daemon that started without `claude` looks for it again on each
//! check, as [`ClaudeSearch`] says, and for Codex, Pi and Muse Code the same
//! way. Once it finds one it restarts as soon as no Task is busy (ADR 0025),
//! so the login shell's environment, the sandbox and the warm spare are set up
//! with it the one way they are at any start.
//!
//! Signing in starts `claude auth login`, which opens the browser; Claude
//! Code keeps what the sign-in gives it, and the daemon only waits for it to
//! end (ADR 0001).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use concierge_core::Harness;
use concierge_protocol::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Failure, FailureKind, SetupCheck,
    SignInMethod, SignInProgress,
};
use ensemblr_base::ClaudeSignInFailure;
use ensemblr_claude::{
    Account, AuthMethod as CliAuthMethod, AuthStatus, Cli, OLDEST_SUPPORTED, SignIn, SignInEnd,
    SignInMethod as CliSignInMethod, is_outdated,
};
use ensemblr_codex::Codex;
use ensemblr_muse::Muse;
use ensemblr_pi::Pi;
use ensemblr_sandbox::is_executable;
use tokio::sync::Mutex;

use crate::config::ClaudeSearch;
use crate::connectors;
use crate::diagnostics;
use crate::registry::{Registry, Shared, explain};
use ensemblr_update::daemon::Admitted;

/// How often a daemon without `claude` asks the login shell where it is.
/// In between, a check looks only where the installers put it, and asks
/// the login shell at once when that finds one. A login shell can be slow,
/// and its startup files can start programs of their own.
const LOGIN_SHELL_EVERY: Duration = Duration::from_secs(30);

/// What a sign-in is refused with while the daemon has no `claude` to run.
const NOTHING_TO_SIGN_IN_TO: &str =
    "Concierge can't find Claude Code yet, so there's nothing to sign in to.";

/// What a sign-in is refused with while the daemon restarts to use the
/// `claude` it found.
const RESTARTING: &str =
    "Concierge is restarting to use the Claude Code it found. Sign in once it's back.";

/// The daemon's side of setting `claude` up: finding one it started
/// without, and the sign-in it started.
#[derive(Debug, Default)]
pub(crate) struct ClaudeSetup {
    search: ClaudeSearch,
    /// The search for a `claude` the daemon started without. Held while
    /// searching, so checks that come together search once.
    found: Mutex<Found>,
    sign_in: Mutex<SignInState>,
    /// Whether `claude` already said it was signed in when that sign-in
    /// started, as it does of a login that ran out. Its word then doesn't say
    /// that this one is done.
    renews: AtomicBool,
    /// When the login shell was last asked for each optional Harness
    /// (`codex`, `pi`) the daemon started without. Held while asking, so
    /// one search runs at a time.
    harness_asked: Mutex<HashMap<Harness, Instant>>,
    /// The Harnesses found since the daemon started without them, which
    /// it restarts to use.
    harness_found: std::sync::Mutex<HashSet<Harness>>,
}

/// The `claude` found since the daemon started without one, and when the
/// login shell was last asked.
#[derive(Debug, Default)]
struct Found {
    cli: Option<Cli>,
    asked_login_shell: Option<Instant>,
}

/// The sign-in the daemon started.
#[derive(Debug, Default)]
enum SignInState {
    #[default]
    None,
    /// `claude auth login` runs. Replacing or dropping it stops it. It holds
    /// an admission, so a restart waits for it.
    Waiting {
        method: SignInMethod,
        sign_in: SignIn,
        _admitted: Admitted,
    },
    /// The last one ended without signing in.
    Failed {
        method: SignInMethod,
        failure: ClaudeSignInFailure,
        lines: Vec<String>,
    },
}

impl ClaudeSetup {
    /// Setting up a `claude` the daemon looks for again as `search` says.
    pub(crate) fn new(search: ClaudeSearch) -> Self {
        Self {
            search,
            ..Self::default()
        }
    }

    /// Stops the sign-in the daemon started for Claude Code, and forgets how
    /// the last one failed.
    pub(crate) async fn stop_sign_in(&self) {
        // Held until `claude auth login` has stopped, so a new one can't
        // start and race it for the browser (ADR 0199).
        let mut state = self.sign_in.lock().await;
        if let SignInState::Waiting { sign_in, .. } = std::mem::take(&mut *state) {
            sign_in.stop().await;
            tracing::info!("stopped claude auth login");
        }
    }

    /// The `claude` found since the daemon started without one, searching
    /// again unless one was found already.
    async fn find(&self) -> Option<Cli> {
        let mut found = self.found.lock().await;
        if found.cli.is_none() {
            let cli = search(&self.search, &mut found.asked_login_shell).await;
            if let Some(cli) = cli.as_ref() {
                tracing::info!(
                    program = %cli.program().display(),
                    "found claude; the daemon restarts to use it once no Task is busy"
                );
            }
            found.cli = cli;
        }
        found.cli.clone()
    }

    /// Looks for an optional Harness's program (`codex`, `pi`) the daemon
    /// started without, as it looks for `claude` from the login shell, and
    /// whether it found one. It is optional, so this runs only when
    /// something wants it: at most once per [`LOGIN_SHELL_EVERY`] for each,
    /// and never when the daemon doesn't search the login shell, as in
    /// tests (ADR 0087, ADR 0089).
    async fn find_harness(&self, harness: Harness) -> bool {
        if self.search != ClaudeSearch::LoginShell || harness == Harness::ClaudeCode {
            return false;
        }
        if self.found_harness(harness) {
            return true;
        }
        let Ok(mut asked) = self.harness_asked.try_lock() else {
            return false;
        };
        if asked
            .get(&harness)
            .is_some_and(|at| at.elapsed() < LOGIN_SHELL_EVERY)
        {
            return false;
        }
        asked.insert(harness, Instant::now());
        let located = match harness {
            Harness::Codex => Codex::locate()
                .await
                .map(|codex| codex.program().to_owned()),
            Harness::Pi => Pi::locate().await.map(|pi| pi.program().to_owned()),
            Harness::Muse => Muse::locate().await.map(|muse| muse.program().to_owned()),
            Harness::ClaudeCode => return false,
        };
        match located {
            Ok(program) => {
                tracing::info!(
                    program = %program.display(),
                    %harness,
                    "found the harness; the daemon restarts to use it once no Task is busy"
                );
                if let Ok(mut found) = self.harness_found.lock() {
                    found.insert(harness);
                }
                true
            }
            Err(error) => {
                tracing::debug!(%error, %harness, "still not installed");
                false
            }
        }
    }

    /// Looks for `harness` at once after an Install, in the places the daemon
    /// searches and then in `places`, where the Install puts programs: the
    /// login shell may not list them. Whether it found one, which the daemon
    /// then restarts to use (ADR 0199).
    pub(crate) async fn took_in_install(&self, harness: Harness, places: &[PathBuf]) -> bool {
        let direct = |places: &[PathBuf]| -> Vec<PathBuf> {
            places
                .iter()
                .map(|place| place.join(program_name(harness)))
                .collect()
        };
        match harness {
            Harness::ClaudeCode => {
                let mut found = self.found.lock().await;
                found.asked_login_shell = None;
                if found.cli.is_none() {
                    found.cli = search(&self.search, &mut found.asked_login_shell).await;
                }
                if found.cli.is_none() {
                    for program in direct(places) {
                        if is_executable(&program).await {
                            found.cli = Some(Cli::at(program));
                            break;
                        }
                    }
                }
                found.cli.is_some()
            }
            Harness::Codex | Harness::Pi | Harness::Muse => {
                self.harness_asked.lock().await.remove(&harness);
                if self.find_harness(harness).await {
                    return true;
                }
                for program in direct(places) {
                    if is_executable(&program).await {
                        tracing::info!(program = %program.display(), %harness, "found the installed program");
                        if let Ok(mut found) = self.harness_found.lock() {
                            found.insert(harness);
                        }
                        return true;
                    }
                }
                false
            }
        }
    }

    /// Whether `harness` was found since the daemon started without it, so
    /// the daemon restarts to use it.
    pub(crate) fn found_harness(&self, harness: Harness) -> bool {
        self.harness_found
            .lock()
            .is_ok_and(|found| found.contains(&harness))
    }

    /// Whether a sign-in was waiting when it was last looked at.
    async fn is_signing_in(&self) -> bool {
        matches!(&*self.sign_in.lock().await, SignInState::Waiting { .. })
    }

    /// Where the sign-in stands, taking in how it ended if it has. Once
    /// Claude Code is `logged_in`, by this sign-in or from a terminal, one
    /// still waiting is stopped, since finishing it later would sign in over
    /// that, and one that failed is forgotten. One that renews a login runs to
    /// its own end.
    pub(crate) async fn sign_in_progress(&self, logged_in: bool) -> Option<SignInProgress> {
        let mut state = self.sign_in.lock().await;
        let logged_in = logged_in && !self.renews.load(Ordering::Relaxed);
        *state = match std::mem::take(&mut *state) {
            SignInState::Waiting {
                method, sign_in, ..
            } if sign_in.is_finished() => {
                let lines = sign_in.lines();
                ended(method, lines, sign_in.end().await)
            }
            SignInState::Waiting { sign_in, .. } if logged_in => {
                sign_in.stop().await;
                tracing::info!("stopped claude auth login: Claude Code is signed in");
                SignInState::None
            }
            other => other,
        };
        if logged_in && matches!(&*state, SignInState::Failed { .. }) {
            *state = SignInState::None;
        }
        match &*state {
            SignInState::None => None,
            SignInState::Waiting {
                method, sign_in, ..
            } => Some(SignInProgress::Waiting {
                method: *method,
                lines: sign_in.lines(),
                code: None,
            }),
            SignInState::Failed {
                method,
                failure,
                lines,
            } => Some(SignInProgress::Failed {
                method: *method,
                message: failure.to_string(),
                why: Some(failure.clone()),
                lines: lines.clone(),
            }),
        }
    }
}

impl Shared {
    /// Looks for `harness` in the background when the daemon started
    /// without it, and restarts once no Task is busy if it finds it, the
    /// way a late `claude` is taken in (ADR 0050, ADR 0087, ADR 0089).
    pub(crate) fn look_for(self: &Arc<Self>, harness: Harness) {
        self.look_for_each(vec![harness]);
    }

    /// [`Shared::look_for`] every optional Harness this Machine lacks, one
    /// after the other.
    pub(crate) fn look_for_missing(self: &Arc<Self>) {
        self.look_for_each(Harness::ALL.to_vec());
    }

    /// Looks on a task of its own for each of `harnesses` this Machine lacks,
    /// in turn, but Claude Code, and asks for a restart once one is found.
    fn look_for_each(self: &Arc<Self>, harnesses: Vec<Harness>) {
        let missing: Vec<Harness> = harnesses
            .into_iter()
            .filter(|harness| *harness != Harness::ClaudeCode && !self.has_harness(*harness))
            .collect();
        if missing.is_empty() {
            return;
        }
        let shared = Arc::clone(self);
        shared.tasks.clone().spawn(async move {
            for harness in missing {
                if shared.claude_setup.find_harness(harness).await {
                    shared.restart.request(false);
                    return;
                }
            }
        });
    }
}

impl Registry {
    /// Whether each Harness, `claude`, `codex`, `pi` and `muse`, is installed,
    /// recent enough and signed in. It never fails: one that won't say is
    /// `Unknown`.
    pub(crate) async fn check_setup(&self) -> SetupCheck {
        let (claude, codex, pi, muse) = tokio::join!(
            self.check_claude(),
            diagnostics::check_codex(&self.shared),
            diagnostics::check_pi(&self.shared),
            diagnostics::check_muse(&self.shared),
        );
        SetupCheck {
            claude,
            harnesses: vec![codex, pi, muse],
        }
    }

    /// Whether the user's `claude` is installed, recent enough and signed
    /// in, and how a sign-in the daemon started goes. It never fails: a
    /// `claude` that won't say is [`ClaudeStatus::Unknown`].
    ///
    /// A sign-in that ends while `claude` is asked may do so just after it said
    /// that it is signed out, so `claude` is asked again.
    pub(crate) async fn check_claude(&self) -> ClaudeCheck {
        let was_waiting = self.shared.claude_setup.is_signing_in().await;
        let check = Box::pin(self.look_at_claude()).await;
        if was_waiting && check.sign_in.is_none() && check.status == ClaudeStatus::LoggedOut {
            Box::pin(self.look_at_claude()).await
        } else {
            check
        }
    }

    /// What [`Registry::check_claude`] finds at one look. Diagnostics and the
    /// setup screen check from time to time, so a Codex or Pi installed since the
    /// daemon started is found too. The probe after the daemon started skips a
    /// Claude Code that isn't signed in, and the first look that finds it ready
    /// runs it (ADR 0056).
    async fn look_at_claude(&self) -> ClaudeCheck {
        let setup = &self.shared.claude_setup;
        self.shared.look_for_missing();
        let (cli, restarting) = match &self.shared.backend {
            Some(backend) => (Some(backend.cli().clone()), false),
            None => match setup.find().await {
                Some(cli) => {
                    self.shared.restart.request(false);
                    (Some(cli), true)
                }
                None => (None, false),
            },
        };
        let Some(cli) = cli else {
            return ClaudeCheck {
                status: ClaudeStatus::Missing,
                program: None,
                version: None,
                oldest_supported: OLDEST_SUPPORTED.to_string(),
                outdated: false,
                account: None,
                sign_in: setup.sign_in_progress(false).await,
                fixes: self
                    .shared
                    .setup_fixes
                    .fixes(&self.shared, Harness::ClaudeCode)
                    .await,
                restarting,
            };
        };
        let (version, auth) = tokio::join!(cli.version(), cli.auth_status());
        let version = version
            .inspect_err(|error| tracing::debug!(%error, "couldn't read the version of claude"))
            .ok();
        let (status, account) = match auth {
            Ok(AuthStatus::LoggedIn(account)) => (ClaudeStatus::Ready, Some(account_of(account))),
            Ok(AuthStatus::LoggedOut) => (ClaudeStatus::LoggedOut, None),
            Err(error) => (
                ClaudeStatus::Unknown {
                    message: explain(&error),
                },
                None,
            ),
        };
        let outdated = version.is_some_and(is_outdated);
        if status == ClaudeStatus::Ready && !outdated && !restarting {
            connectors::probe_after_sign_in(&self.shared);
        }
        ClaudeCheck {
            sign_in: setup.sign_in_progress(account.is_some()).await,
            status,
            program: Some(cli.program().to_path_buf()),
            version: version.map(|version| version.to_string()),
            oldest_supported: OLDEST_SUPPORTED.to_string(),
            outdated,
            account,
            fixes: self
                .shared
                .setup_fixes
                .fixes(&self.shared, Harness::ClaudeCode)
                .await,
            restarting,
        }
    }

    /// Starts `claude auth login` for `method`, stopping one already
    /// waiting. [`Registry::check_claude`] says how it goes. The one waiting
    /// stops before the next starts, as both would want the browser.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the daemon has no `claude` to run or is stopping, or,
    /// with why as data, when `claude` can't be run.
    pub(crate) async fn sign_in_claude(&self, method: SignInMethod) -> Result<(), Failure> {
        let Some(backend) = &self.shared.backend else {
            let found = self.shared.claude_setup.found.lock().await.cli.is_some();
            let message = if found {
                RESTARTING
            } else {
                NOTHING_TO_SIGN_IN_TO
            };
            return Err(Failure::new(FailureKind::Unsupported, message));
        };
        let admitted = self.shared.admit()?;
        let renews = !matches!(backend.cli().auth_status().await, Ok(AuthStatus::LoggedOut));
        let mut state = self.shared.claude_setup.sign_in.lock().await;
        if let SignInState::Waiting { sign_in, .. } = std::mem::take(&mut *state) {
            sign_in.stop().await;
        }
        let sign_in = backend
            .cli()
            .sign_in(cli_method(method))
            .map_err(Failure::claude_sign_in)?;
        tracing::info!(?method, renews, "started claude auth login");
        self.shared
            .claude_setup
            .renews
            .store(renews, Ordering::Relaxed);
        *state = SignInState::Waiting {
            method,
            sign_in,
            _admitted: admitted,
        };
        drop(state);
        crate::setup_fixes::watch_sign_in(&self.shared, Harness::ClaudeCode);
        Ok(())
    }
}

/// What is left of a sign-in for `method` that ended as `end`.
fn ended(method: SignInMethod, lines: Vec<String>, end: SignInEnd) -> SignInState {
    match end {
        SignInEnd::SignedIn => {
            tracing::info!("signed in to Claude Code");
            SignInState::None
        }
        SignInEnd::Failed(failure) => {
            tracing::warn!(message = %failure, "signing in to Claude Code failed");
            SignInState::Failed {
                method,
                failure,
                lines,
            }
        }
    }
}

/// Looks for `claude` as `search` says. The login shell is asked when it
/// was last `asked` [`LOGIN_SHELL_EVERY`] ago or more, or when the
/// installers' places have a `claude`.
async fn search(search: &ClaudeSearch, asked: &mut Option<Instant>) -> Option<Cli> {
    match search {
        ClaudeSearch::Off => None,
        ClaudeSearch::LoginShell => {
            let due = asked.is_none_or(|at| at.elapsed() >= LOGIN_SHELL_EVERY);
            if !due && Cli::find_without_login_shell().await.is_none() {
                return None;
            }
            *asked = Some(Instant::now());
            Cli::locate()
                .await
                .inspect_err(|error| tracing::debug!(%error, "still no claude"))
                .ok()
        }
        ClaudeSearch::At(program) => is_executable(program).await.then(|| Cli::at(program)),
    }
}

/// The name of `harness`'s program.
const fn program_name(harness: Harness) -> &'static str {
    match harness {
        Harness::ClaudeCode => "claude",
        Harness::Codex => "codex",
        Harness::Pi => "pi",
        Harness::Muse => "muse",
    }
}

/// Returns how `claude` signs in for `method`: a Console account for
/// [`SignInMethod::Console`], a subscription for every other one.
const fn cli_method(method: SignInMethod) -> CliSignInMethod {
    match method {
        SignInMethod::Subscription | SignInMethod::Browser | SignInMethod::DeviceCode => {
            CliSignInMethod::Subscription
        }
        SignInMethod::Console => CliSignInMethod::Console,
    }
}

fn account_of(account: Account) -> ClaudeAccount {
    ClaudeAccount {
        method: match account.method {
            CliAuthMethod::ClaudeAi => AuthMethod::ClaudeAi,
            CliAuthMethod::ApiKey { source } => AuthMethod::ApiKey { source },
            CliAuthMethod::CloudProvider { provider } => AuthMethod::CloudProvider { provider },
            CliAuthMethod::Other(name) => AuthMethod::Other { name },
        },
        email: account.email,
        organization: account.organization,
        subscription: account.subscription,
    }
}
