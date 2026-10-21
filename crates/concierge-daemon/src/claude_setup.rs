//! Whether the user's `claude` is set up for Concierge, and signing in to it
//! (ADR 0050): what [`Request::CheckClaude`](concierge_protocol::Request)
//! answers, which the Linux UI's setup screen and Settings' Diagnostics
//! show.
//!
//! A daemon that started without `claude` looks for it again on each
//! check, as [`ClaudeSearch`] says. Once it finds one it restarts as soon as
//! no Task is busy (ADR 0025), so the login shell's environment, the sandbox
//! and the warm spare are set up with it the one way they are at any start.
//!
//! Signing in starts `claude auth login`, which opens the browser; Claude
//! Code keeps what the sign-in gives it, and the daemon only waits for it to
//! end (ADR 0001).

use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use concierge_claude::{
    Account, AuthMethod as CliAuthMethod, AuthStatus, Cli, OLDEST_SUPPORTED, SignIn, SignInEnd,
    SignInMethod as CliSignInMethod, is_outdated,
};
use concierge_codex::Codex;
use concierge_core::Harness;
use concierge_pi::Pi;
use concierge_protocol::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Failure, FailureKind, SignInMethod,
    SignInProgress,
};
use tokio::sync::Mutex;

use crate::config::ClaudeSearch;
use crate::connectors;
use crate::registry::{Registry, Shared, explain};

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
    /// When the login shell was last asked for each optional Harness
    /// (`codex`, `pi`) the daemon started without. Held while asking, so
    /// one search runs at a time.
    harness_asked: Mutex<HashMap<Harness, Instant>>,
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
    /// `claude auth login` runs. Replacing or dropping it stops it.
    Waiting {
        method: SignInMethod,
        sign_in: SignIn,
    },
    /// The last one ended without signing in.
    Failed {
        method: SignInMethod,
        message: String,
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
            Harness::ClaudeCode => return false,
        };
        match located {
            Ok(program) => {
                tracing::info!(
                    program = %program.display(),
                    %harness,
                    "found the harness; the daemon restarts to use it once no Task is busy"
                );
                true
            }
            Err(error) => {
                tracing::debug!(%error, %harness, "still not installed");
                false
            }
        }
    }

    /// Where the sign-in stands, taking in how it ended if it has. Once
    /// Claude Code is `logged_in`, by this sign-in or from a terminal, one
    /// still waiting is stopped, since finishing it later would sign in over
    /// that, and one that failed is forgotten.
    async fn sign_in_progress(&self, logged_in: bool) -> Option<SignInProgress> {
        let mut state = self.sign_in.lock().await;
        *state = match std::mem::take(&mut *state) {
            SignInState::Waiting { method, sign_in } if sign_in.is_finished() => {
                ended(method, sign_in.end().await)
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
            SignInState::Waiting { method, .. } => {
                Some(SignInProgress::Waiting { method: *method })
            }
            SignInState::Failed { method, message } => Some(SignInProgress::Failed {
                method: *method,
                message: message.clone(),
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

    fn look_for_each(self: &Arc<Self>, harnesses: Vec<Harness>) {
        let missing: Vec<Harness> = harnesses
            .into_iter()
            .filter(|harness| *harness != Harness::ClaudeCode && !self.has_harness(*harness))
            .collect();
        if missing.is_empty() {
            return;
        }
        let shared = Arc::clone(self);
        tokio::spawn(async move {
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
    /// Whether the user's `claude` is installed, recent enough and signed
    /// in, and how a sign-in the daemon started goes. It never fails: a
    /// `claude` that won't say is [`ClaudeStatus::Unknown`].
    pub(crate) async fn check_claude(&self) -> ClaudeCheck {
        let setup = &self.shared.claude_setup;
        // Diagnostics and the setup screen check from time to time, so a
        // Codex or Pi installed since the daemon started is found too.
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
        // The probe after the daemon started skips a Claude Code that isn't
        // signed in; the first check that finds it ready runs it (ADR 0056).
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
            restarting,
        }
    }

    /// Starts `claude auth login` for `method`, stopping one already
    /// waiting. [`Registry::check_claude`] says how it goes.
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
        let mut state = self.shared.claude_setup.sign_in.lock().await;
        // The one waiting stops before the next starts: both would want the
        // browser.
        if let SignInState::Waiting { sign_in, .. } = std::mem::take(&mut *state) {
            sign_in.stop().await;
        }
        let sign_in = backend.cli().sign_in(cli_method(method)).map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't start claude auth login: {}", explain(&error)),
            )
        })?;
        tracing::info!(?method, "started claude auth login");
        *state = SignInState::Waiting { method, sign_in };
        Ok(())
    }

    /// Stops the sign-in the daemon started, and forgets how the last one
    /// failed.
    pub(crate) async fn cancel_sign_in(&self) {
        let stopped = std::mem::take(&mut *self.shared.claude_setup.sign_in.lock().await);
        if let SignInState::Waiting { sign_in, .. } = stopped {
            sign_in.stop().await;
            tracing::info!("stopped claude auth login");
        }
    }
}

/// What is left of a sign-in for `method` that ended as `end`.
fn ended(method: SignInMethod, end: SignInEnd) -> SignInState {
    match end {
        SignInEnd::SignedIn => {
            tracing::info!("signed in to Claude Code");
            SignInState::None
        }
        SignInEnd::Failed(message) => {
            tracing::warn!(%message, "signing in to Claude Code failed");
            SignInState::Failed { method, message }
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
        ClaudeSearch::At(program) => tokio::fs::metadata(program)
            .await
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
            .then(|| Cli::at(program)),
    }
}

const fn cli_method(method: SignInMethod) -> CliSignInMethod {
    match method {
        SignInMethod::Subscription => CliSignInMethod::Subscription,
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
