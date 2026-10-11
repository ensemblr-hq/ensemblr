//! What the daemon says about itself and this machine when a client asks
//! for [`Diagnostics`]: Settings' Diagnostics section and bug reports
//! (ADR 0040).
//!
//! The probes of `claude` and the walks of the data directory run at the
//! same time, the walks off the async threads. Nothing here reads an
//! environment value except the `PATH` the daemon hands `claude`.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use concierge_claude::CliBackend;
use concierge_protocol::{
    ClaudeInstall, ClaudeStatus, Diagnostics, LogSink, StorageKind, StorageUsage, Support,
};
use tokio::task::spawn_blocking;

use crate::layout::Layout;
use crate::registry::{Registry, Shared};
use crate::storage::measure::{measure, measure_database};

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
    let (status, version, grants, storage) = tokio::join!(
        registry.check_claude(),
        claude_version(shared),
        registry.check_grants(),
        storage(&shared.layout, MEASURE_LIMIT),
    );
    Diagnostics {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        pid: std::process::id(),
        started: shared.process.started,
        socket: shared.process.socket.clone(),
        log: shared.process.log.clone(),
        claude: claude_install(shared.backend.as_ref(), version, status),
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

/// What `claude --version` says, or `None` when there is no `claude` or it
/// said nothing usable.
async fn claude_version(shared: &Shared) -> Option<String> {
    let backend = shared.backend.as_ref()?;
    match backend.cli().version().await {
        Ok(version) => Some(version.to_string()),
        Err(error) => {
            tracing::debug!(%error, "couldn't read the version of claude for the diagnostics");
            None
        }
    }
}

/// The `claude` the daemon runs: the program, its version and `status`.
fn claude_install(
    backend: Option<&CliBackend>,
    version: Option<String>,
    status: ClaudeStatus,
) -> ClaudeInstall {
    ClaudeInstall {
        program: backend.map(|backend| backend.cli().program().to_path_buf()),
        version,
        status,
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
