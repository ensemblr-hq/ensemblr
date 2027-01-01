//! What the daemon says about itself and this machine when a client asks
//! for [`Diagnostics`]: Settings' Diagnostics section and bug reports
//! (ADR 0040).
//!
//! The probes of `claude`, `codex` and `pi` and the walks of the data
//! directory run at the same time, the walks off the async threads.
//! Nothing here reads an environment value except the `PATH` the daemon
//! hands `claude`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use concierge_core::Harness;
use concierge_protocol::{
    ClaudeAccount, ClaudeCheck, Diagnostics, HarnessCheck, HarnessStatus, LogSink, StorageKind,
    StorageUsage, Support,
};
use ensemblr_claude::AuthStatus;
use ensemblr_harness::{CliError, CliVersion, LoginStatus};
use tokio::task::spawn_blocking;

use crate::layout::Layout;
use crate::registry::{Registry, Shared, explain};
use crate::storage::measure::{measure, measure_database};

/// Why Pi doesn't count as signed in yet. Pi has no one sign-in: it counts
/// once a provider other than Anthropic offers it a model (ADR 0089), and
/// the daemon lists Pi's models when it starts, after each sign-in in Pi
/// (ADR 0327) and when a Pi Task runs.
const NO_PI_MODELS: &str = "Pi hasn't listed a model besides Anthropic's. Add a provider in Pi, \
                            for example with /login in pi, and its models show up by themselves";

/// How long the walk of one place may take before that place's size is left
/// out. A Projects directory on a slow or network disk can be very large.
const MEASURE_LIMIT: Duration = Duration::from_secs(10);

/// What the daemon knows about its own process that nothing else holds.
#[derive(Debug, Clone)]
pub(crate) struct Process {
    /// When the daemon started, in milliseconds since the Unix epoch.
    pub(crate) started: u64,
    /// The socket the daemon bound.
    pub(crate) socket: PathBuf,
    /// Where its log goes.
    pub(crate) log: LogSink,
}

impl Process {
    /// A daemon that started now, bound `socket` and logs to `log`.
    pub(crate) fn begun(socket: PathBuf, log: LogSink) -> Self {
        let started = u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0);
        Self {
            started,
            socket,
            log,
        }
    }
}

impl Default for Process {
    /// A daemon nothing says anything about: started at the epoch, with no
    /// socket and logging to standard error. Only tests build one.
    fn default() -> Self {
        Self {
            started: 0,
            socket: PathBuf::new(),
            log: LogSink::Stderr,
        }
    }
}

/// The daemon's answer to [`Request::Diagnostics`](concierge_protocol::Request::Diagnostics).
/// It never fails: what can't be found out is reported as such.
pub(crate) async fn gather(registry: &Registry) -> Diagnostics {
    let shared = &registry.shared;
    let (setup, grants, storage) = tokio::join!(
        registry.check_setup(),
        registry.check_grants(),
        storage(&shared.layout, MEASURE_LIMIT),
    );
    Diagnostics {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        pid: std::process::id(),
        started: shared.process.started,
        socket: shared.process.socket.clone(),
        log: shared.process.log.clone(),
        claude: for_report(setup.claude),
        harnesses: setup.harnesses,
        path: shared
            .backend
            .as_ref()
            .and_then(|backend| backend.cli().path())
            .map(lossy),
        sandbox: sandbox(shared),
        grants,
        storage,
    }
}

fn lossy(text: &OsString) -> String {
    text.to_string_lossy().into_owned()
}

/// `check` without who the account is: its email and organization. A
/// report goes into bug reports; how Claude Code signs in, and its plan,
/// are what a bug needs.
fn for_report(check: ClaudeCheck) -> ClaudeCheck {
    ClaudeCheck {
        account: check.account.map(|account| ClaudeAccount {
            email: None,
            organization: None,
            ..account
        }),
        ..check
    }
}

/// What `look` finds of `harness`, looked at again when a sign-in that was
/// waiting ended meanwhile: it may have done so just after the Harness said that
/// it is signed out.
async fn past_its_sign_in<F: Future<Output = HarnessCheck>>(
    shared: &Shared,
    harness: Harness,
    look: impl Fn() -> F,
) -> HarnessCheck {
    let was_waiting = shared.setup_fixes.is_signing_in(harness).await;
    let check = Box::pin(look()).await;
    if was_waiting && check.sign_in.is_none() && check.status == HarnessStatus::LoggedOut {
        Box::pin(look()).await
    } else {
        check
    }
}

/// The user's `codex`, as it is once a sign-in that ends meanwhile has.
pub(crate) async fn check_codex(shared: &Shared) -> HarnessCheck {
    past_its_sign_in(shared, Harness::Codex, || look_at_codex(shared)).await
}

/// The user's `codex`: its version, and whether `codex login status` says
/// it is signed in. Codex checks its own credentials (ADR 0087).
async fn look_at_codex(shared: &Shared) -> HarnessCheck {
    let oldest = ensemblr_codex::OLDEST_SUPPORTED;
    let Some(backend) = &shared.codex else {
        let check = missing(shared, Harness::Codex, oldest);
        return with_fixes(shared, check).await;
    };
    let codex = backend.codex();
    let (version, login) = tokio::join!(codex.version(), codex.login_status());
    let status = match login {
        Ok(LoginStatus::LoggedIn) => HarnessStatus::Ready,
        Ok(LoginStatus::LoggedOut) => HarnessStatus::LoggedOut,
        Err(error) => HarnessStatus::Unknown {
            message: explain(&error),
        },
    };
    let version = version
        .inspect_err(|error| tracing::debug!(%error, "couldn't read the version of codex"))
        .ok();
    let check = found(Harness::Codex, codex.program(), version, oldest, status);
    with_fixes(shared, check).await
}

/// `check` with what the daemon can install and sign in to for it, and how
/// the ones it started stand (ADR 0199).
async fn with_fixes(shared: &Shared, check: HarnessCheck) -> HarnessCheck {
    let fixes = shared.setup_fixes.fixes(shared, check.harness).await;
    let sign_in = if matches!(check.harness, Harness::Codex | Harness::Muse) {
        shared
            .setup_fixes
            .harness_sign_in_progress(check.harness, check.status == HarnessStatus::Ready)
            .await
    } else {
        None
    };
    HarnessCheck {
        fixes,
        sign_in,
        ..check
    }
}

/// The user's `pi`: its version, and whether it offers a model Concierge
/// can use, which is what signed in means for Pi (ADR 0089).
pub(crate) async fn check_pi(shared: &Shared) -> HarnessCheck {
    let oldest = ensemblr_pi::OLDEST_SUPPORTED;
    let Some(backend) = &shared.pi else {
        return missing(shared, Harness::Pi, oldest);
    };
    let pi = backend.pi();
    let version = pi
        .version()
        .await
        .inspect_err(|error| tracing::debug!(%error, "couldn't read the version of pi"))
        .ok();
    let status = if shared.pi_offered.models().is_empty() {
        HarnessStatus::Unknown {
            message: NO_PI_MODELS.to_owned(),
        }
    } else {
        HarnessStatus::Ready
    };
    found(Harness::Pi, pi.program(), version, oldest, status)
}

/// Whether a program that answered `version` isn't known to be older than
/// `oldest`, the first release its driver starts. One that didn't say counts:
/// the start asks again and says why it failed.
fn runs_from(version: &Result<CliVersion, CliError>, oldest: CliVersion) -> bool {
    !version.as_ref().is_ok_and(|version| *version < oldest)
}

/// The Harnesses that can run a Task now: installed and signed in, and for
/// Codex and Muse Code not older than a Task starts on, in [`Harness::ALL`]
/// order. It asks each program, so a caller that only needs to know where a
/// Task starts calls it just then.
pub(crate) async fn ready_harnesses(shared: &Shared) -> Vec<Harness> {
    let claude = async {
        match &shared.backend {
            Some(backend) => matches!(
                backend.cli().auth_status().await,
                Ok(AuthStatus::LoggedIn(_))
            ),
            None => false,
        }
    };
    let codex = async {
        match &shared.codex {
            Some(backend) => {
                let codex = backend.codex();
                let (version, login) = tokio::join!(codex.version(), codex.login_status());
                runs_from(&version, ensemblr_codex::OLDEST_SUPPORTED)
                    && matches!(login, Ok(LoginStatus::LoggedIn))
            }
            None => false,
        }
    };
    let muse = async {
        match &shared.muse {
            Some(backend) => {
                let muse = backend.muse();
                let (version, signed_in) = tokio::join!(muse.version(), muse.signed_in());
                runs_from(&version, ensemblr_muse::OLDEST_SUPPORTED)
                    && matches!(signed_in, Ok(true))
            }
            None => false,
        }
    };
    let (claude, codex, muse) = tokio::join!(claude, codex, muse);
    let pi = shared.pi.is_some() && !shared.pi_offered.models().is_empty();
    [
        (Harness::ClaudeCode, claude),
        (Harness::Codex, codex),
        (Harness::Pi, pi),
        (Harness::Muse, muse),
    ]
    .into_iter()
    .filter_map(|(harness, ready)| ready.then_some(harness))
    .collect()
}

/// The user's `muse`, as it is once a sign-in that ends meanwhile has.
pub(crate) async fn check_muse(shared: &Shared) -> HarnessCheck {
    past_its_sign_in(shared, Harness::Muse, || look_at_muse(shared)).await
}

/// The user's `muse`: its version, and whether its own `account/read` says it
/// is signed in, which spends no prompt. We never read its login.
async fn look_at_muse(shared: &Shared) -> HarnessCheck {
    let oldest = ensemblr_muse::OLDEST_SUPPORTED;
    let Some(backend) = &shared.muse else {
        let check = missing(shared, Harness::Muse, oldest);
        return with_fixes(shared, check).await;
    };
    let muse = backend.muse();
    let (version, signed_in) = tokio::join!(muse.version(), muse.signed_in());
    let status = match signed_in {
        Ok(true) => HarnessStatus::Ready,
        Ok(false) => HarnessStatus::LoggedOut,
        Err(error) => HarnessStatus::Unknown {
            message: explain(&error),
        },
    };
    let version = version
        .inspect_err(|error| tracing::debug!(%error, "couldn't read the version of muse"))
        .ok();
    let check = found(Harness::Muse, muse.program(), version, oldest, status);
    with_fixes(shared, check).await
}

/// `harness`, which this Machine doesn't have, or which the daemon found
/// after it started and restarts to use.
fn missing(shared: &Shared, harness: Harness, oldest: CliVersion) -> HarnessCheck {
    HarnessCheck {
        harness,
        status: HarnessStatus::Missing,
        program: None,
        version: None,
        oldest_supported: oldest.to_string(),
        outdated: false,
        sign_in: None,
        fixes: concierge_protocol::Fixes::default(),
        restarting: shared.claude_setup.found_harness(harness),
    }
}

/// `harness` at `program`, which said `version` and `status`.
fn found(
    harness: Harness,
    program: &Path,
    version: Option<CliVersion>,
    oldest: CliVersion,
    status: HarnessStatus,
) -> HarnessCheck {
    HarnessCheck {
        harness,
        status,
        program: Some(program.to_path_buf()),
        version: version.map(|version| version.to_string()),
        oldest_supported: oldest.to_string(),
        outdated: version.is_some_and(|version| version < oldest),
        sign_in: None,
        fixes: concierge_protocol::Fixes::default(),
        restarting: false,
    }
}

/// Whether Tasks below Full access can run here, and with what.
fn sandbox(shared: &Shared) -> Support {
    match &shared.sandboxing.sandbox {
        Ok(sandbox) => Support::Available {
            detail: Some(sandbox.program().display().to_string()),
        },
        Err(unavailable) => Support::Unavailable {
            reason: unavailable.to_string(),
        },
    }
}

/// Where the history, the Projects and the Scratch are, and the space each
/// takes. The walks run side by side, each given `limit` to finish: a place
/// that takes longer reports no size, and its walk stops.
async fn storage(layout: &Layout, limit: Duration) -> Vec<StorageUsage> {
    let places = [
        (StorageKind::Database, layout.database(), true),
        (StorageKind::Projects, layout.projects(), false),
        (StorageKind::Scratch, layout.scratches(), false),
    ];
    let measured = places.map(|(kind, path, journals)| async move {
        let walked = path.clone();
        let bytes = spawn_blocking(move || {
            let deadline = Instant::now() + limit;
            if journals {
                measure_database(&walked, deadline)
            } else {
                measure(&walked, deadline)
            }
        })
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "measuring a place for the diagnostics failed");
            None
        });
        StorageUsage { kind, path, bytes }
    });
    let [database, projects, scratch] = measured;
    let (database, projects, scratch) = tokio::join!(database, projects, scratch);
    vec![database, projects, scratch]
}
