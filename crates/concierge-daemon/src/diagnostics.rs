//! What the daemon says about itself and this machine when a client asks
//! for [`Diagnostics`]: Settings' Diagnostics section and bug reports
//! (ADR 0040).
//!
//! The probes of `claude` and the walks of the data directory run at the
//! same time, the walks off the async threads. Nothing here reads an
//! environment value except the `PATH` the daemon hands `claude`.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use concierge_claude::CliBackend;
use concierge_protocol::{
    ClaudeInstall, ClaudeStatus, Diagnostics, LogSink, StorageKind, StorageUsage, Support,
};
use tokio::task::spawn_blocking;

use crate::layout::Layout;
use crate::registry::{Registry, Shared};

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

/// The history database's size with its write-ahead log and shared memory
/// file, whichever are there. `None` when the database itself can't be read.
fn measure_database(database: &Path, deadline: Instant) -> Option<u64> {
    let journal = |suffix: &str| {
        let mut name = database.as_os_str().to_owned();
        name.push(suffix);
        measure(Path::new(&name), deadline).unwrap_or(0)
    };
    Some(measure(database, deadline)? + journal("-wal") + journal("-shm"))
}

/// The bytes of the regular files at or under `root`, not following
/// symlinks. A `root` that isn't there holds nothing: 0. `None` when `root`
/// can't be read, or when the walk isn't done by `deadline`; an entry below
/// it that can't be read is skipped.
fn measure(root: &Path, deadline: Instant) -> Option<u64> {
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Some(0),
        Err(_) => return None,
    };
    if metadata.is_file() {
        return Some(metadata.len());
    }
    if !metadata.is_dir() {
        return Some(0);
    }
    fs::read_dir(root).ok()?;
    let mut total = 0_u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if Instant::now() >= deadline {
                return None;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file()
                && let Ok(metadata) = entry.metadata()
            {
                total = total.saturating_add(metadata.len());
            }
        }
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use std::time::{Duration, Instant};

    use super::{measure, measure_database};

    /// A deadline the tests' small trees never reach.
    fn later() -> Instant {
        Instant::now() + Duration::from_secs(3600)
    }

    #[test]
    fn a_directory_is_the_sum_of_the_files_under_it() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("a/b")).unwrap();
        fs::write(root.path().join("one"), [0_u8; 10]).unwrap();
        fs::write(root.path().join("a/two"), [0_u8; 20]).unwrap();
        fs::write(root.path().join("a/b/three"), [0_u8; 300]).unwrap();

        assert_eq!(measure(root.path(), later()), Some(330));
    }

    #[test]
    fn a_file_is_its_own_size() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("concierge.db");
        fs::write(&file, [0_u8; 42]).unwrap();

        assert_eq!(measure(&file, later()), Some(42));
    }

    #[test]
    fn a_place_that_is_not_there_yet_holds_nothing() {
        let root = tempfile::tempdir().unwrap();

        assert_eq!(measure(&root.path().join("projects"), later()), Some(0));
    }

    #[test]
    fn symlinks_are_not_followed() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("big"), [0_u8; 1000]).unwrap();
        fs::write(root.path().join("small"), [0_u8; 5]).unwrap();
        symlink(outside.path(), root.path().join("directory")).unwrap();
        symlink(outside.path().join("big"), root.path().join("file")).unwrap();

        assert_eq!(measure(root.path(), later()), Some(5));
    }

    #[test]
    fn a_directory_that_cannot_be_read_is_not_measured() {
        let root = tempfile::tempdir().unwrap();
        let locked = root.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("file"), [0_u8; 9]).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        // Root reads everything; the test can only say something as a user.
        let readable = fs::read_dir(&locked).is_ok();

        let measured = measure(&locked, later());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();

        if !readable {
            assert_eq!(measured, None);
        }
    }

    #[test]
    fn an_unreadable_directory_below_the_root_is_skipped() {
        let root = tempfile::tempdir().unwrap();
        let locked = root.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("file"), [0_u8; 9]).unwrap();
        fs::write(root.path().join("seen"), [0_u8; 4]).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read_dir(&locked).is_ok();

        let measured = measure(root.path(), later());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();

        assert_eq!(measured, Some(if readable { 13 } else { 4 }));
    }

    #[test]
    fn a_walk_that_runs_past_its_deadline_stops_and_reports_no_size() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("a")).unwrap();
        fs::write(root.path().join("one"), [0_u8; 10]).unwrap();
        fs::write(root.path().join("a/two"), [0_u8; 20]).unwrap();

        assert_eq!(measure(root.path(), Instant::now()), None);
        assert_eq!(measure(root.path(), later()), Some(30));
    }

    #[test]
    fn the_database_counts_its_write_ahead_log_and_shared_memory() {
        let root = tempfile::tempdir().unwrap();
        let database = root.path().join("concierge.db");
        fs::write(&database, [0_u8; 100]).unwrap();
        assert_eq!(measure_database(&database, later()), Some(100));

        fs::write(root.path().join("concierge.db-wal"), [0_u8; 20]).unwrap();
        fs::write(root.path().join("concierge.db-shm"), [0_u8; 3]).unwrap();
        fs::write(root.path().join("unrelated"), [0_u8; 999]).unwrap();

        assert_eq!(measure_database(&database, later()), Some(123));
    }
}
