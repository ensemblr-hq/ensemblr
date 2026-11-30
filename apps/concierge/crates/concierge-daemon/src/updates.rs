//! Concierge's machine-local update preference and turn guard.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use concierge_protocol::{Failure, FailureKind, Response, UpdateRequest, UpdateRestart};
use ensemblr_update::App;
use ensemblr_update::daemon::Updates;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinHandle;

use crate::registry::Registry;

/// How soon a self-updating daemon notices a preference edited outside Settings.
const PREFERENCE_POLL: Duration = Duration::from_secs(1);

#[cfg(test)]
mod tests {
    use super::LocalUpdates;

    /// Edits made outside Settings are applied by the next preference read.
    #[tokio::test]
    async fn a_live_read_applies_external_preference_edits_and_read_errors() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("automatic-updates.json");
        let updates = LocalUpdates::load(directory.path());
        let enabled = || updates.worker.snapshot().automatic_updates;
        assert!(enabled());

        for (text, expected) in [("false", false), ("true", true), ("broken", false)] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(
                LocalUpdates::load(directory.path())
                    .worker
                    .snapshot()
                    .automatic_updates,
                expected,
                "{text:?}"
            );
            updates.refresh_preference().await;
            assert_eq!(enabled(), expected, "{text:?}");
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        updates.refresh_preference().await;
        assert!(!enabled());

        std::fs::remove_dir(&path).unwrap();
        updates.refresh_preference().await;
        assert!(enabled());
    }
}

/// Concierge's updater and the preference it owns on this Machine.
#[derive(Debug)]
pub(crate) struct LocalUpdates {
    pub(crate) worker: Arc<Updates>,
    preference: PathBuf,
    writing: Mutex<()>,
}

impl LocalUpdates {
    /// Loads the preference from the local settings directory and constructs the worker.
    pub(crate) fn load(directory: &Path) -> Self {
        Self::load_with_socket(directory, None)
    }

    /// Loads the preference and binds handoff supervision to `socket`.
    pub(crate) fn load_for_socket(directory: &Path, data: &Path, socket: &Path) -> Self {
        Self::load_with_socket(directory, Some((data, socket)))
    }

    /// Reads the local preference before creating a worker for the given socket, if any.
    fn load_with_socket(directory: &Path, socket: Option<(&Path, &Path)>) -> Self {
        let preference = directory.join("automatic-updates.json");
        let enabled = read_preference(&preference).unwrap_or_else(|error| {
            tracing::warn!(%error, "couldn't read the automatic updates preference");
            false
        });
        Self {
            worker: match socket {
                Some((data, socket)) => Updates::new_for_instance(
                    App::Concierge,
                    env!("CARGO_PKG_VERSION"),
                    enabled,
                    data,
                    socket,
                    (preference.clone(), |path| {
                        read_preference(path).unwrap_or_else(|error| {
                        tracing::warn!(%error, "couldn't read the automatic updates preference");
                        false
                    })
                    }),
                ),
                None => Updates::new(App::Concierge, env!("CARGO_PKG_VERSION"), enabled),
            },
            preference,
            writing: Mutex::new(()),
        }
    }

    /// Applies the preference currently on disk, serialized with Settings writes.
    async fn refresh_preference(&self) {
        let _writing = self.writing.lock().await;
        let path = self.preference.clone();
        let enabled = match tokio::task::spawn_blocking(move || read_preference(&path)).await {
            Ok(Ok(enabled)) => enabled,
            problem => {
                if self.worker.snapshot().automatic_updates {
                    tracing::warn!(?problem, "couldn't read the automatic updates preference");
                }
                false
            }
        };
        self.worker.set_enabled(enabled);
    }

    /// Rereads the preference until `stopping` changes, including during downloads.
    async fn follow_preference(&self, mut stopping: watch::Receiver<bool>) {
        let mut timer = tokio::time::interval(PREFERENCE_POLL);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                biased;
                _ = stopping.changed() => return,
                () = async {
                    timer.tick().await;
                    self.refresh_preference().await;
                } => {}
            }
        }
    }

    /// Saves `enabled` atomically and publishes it before answering the client.
    async fn set_enabled(&self, enabled: bool) -> Result<(), Failure> {
        let _write = self.writing.lock().await;
        let path = self.preference.clone();
        let result = tokio::task::spawn_blocking(move || write_preference(&path, enabled)).await;
        match result {
            Ok(Ok(())) => {
                self.worker.set_enabled(enabled);
                Ok(())
            }
            problem => {
                tracing::warn!(?problem, "couldn't save the automatic updates preference");
                Err(Failure::new(
                    FailureKind::Internal,
                    "Couldn't save the automatic updates preference.",
                ))
            }
        }
    }
}

/// Starts the updater and preference follower for `registry` until `stopping`
/// changes. Returns their joint handle if this installation updates itself.
pub(crate) fn spawn(
    registry: Arc<Registry>,
    stopping: watch::Receiver<bool>,
) -> Option<JoinHandle<()>> {
    let worker = registry.shared.updates.worker.spawn(stopping.clone())?;
    Some(tokio::spawn(async move {
        let ((), result) =
            tokio::join!(registry.shared.updates.follow_preference(stopping), worker);
        if let Err(error) = result {
            tracing::warn!(%error, "the update worker failed");
        }
    }))
}

/// Reads the boolean preference at `path`, defaulting on only if it is absent.
///
/// # Errors
///
/// Returns an I/O or invalid data error when the preference cannot be read.
fn read_preference(path: &Path) -> io::Result<bool> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match std::fs::symlink_metadata(path) {
                Err(missing) if missing.kind() == io::ErrorKind::NotFound => Ok(true),
                _ => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

/// Writes the local boolean using an atomic rename in the same directory.
fn write_preference(path: &Path, enabled: bool) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("missing preference directory"))?;
    std::fs::create_dir_all(directory)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(if enabled { b"true\n" } else { b"false\n" })?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}

/// Answers a local client request about update state or installation.
pub(crate) async fn answer(
    registry: &Arc<Registry>,
    request: UpdateRequest,
) -> Result<Response, Failure> {
    let local = &registry.shared.updates;
    Ok(match request {
        UpdateRequest::Watch { after } => {
            local.refresh_preference().await;
            Response::UpdateSnapshot(local.worker.watch(after.as_deref()).await)
        }
        UpdateRequest::SetAutomatic { enabled } => {
            local.set_enabled(enabled).await?;
            Response::Done
        }
        UpdateRequest::Restart { version, force } => {
            Response::UpdateRestart(install(registry, version, force, false, true).await)
        }
        UpdateRequest::Defer { version } => {
            Response::UpdateRestart(install(registry, version, false, true, false).await)
        }
    })
}

/// Installs or defers the verified local update, optionally sharing the user's choice.
pub(crate) async fn install(
    registry: &Arc<Registry>,
    version: String,
    force: bool,
    defer: bool,
    tell_peer: bool,
) -> UpdateRestart {
    registry.shared.updates.refresh_preference().await;
    let shared = Arc::clone(&registry.shared);
    let hints = Arc::clone(&registry.shared);
    let hint_version = version.clone();
    registry
        .shared
        .updates
        .worker
        .install(
            version,
            defer,
            tell_peer,
            move || {
                let reservation = shared
                    .admissions
                    .reserve_update(
                        force,
                        || shared.busy_tasks(),
                        || shared.updates.worker.cancelled_admission(),
                    )
                    .map_err(|count| {
                        if count == 0 {
                            UpdateRestart::Unavailable
                        } else if force {
                            UpdateRestart::Failed {
                                reason:
                                    "A prompt did not finish recording before the update deadline."
                                        .into(),
                            }
                        } else {
                            UpdateRestart::TurnsRunning { count }
                        }
                    })?;
                Ok(move |installed| reservation.finish(installed))
            },
            async move {
                if tell_peer {
                    crate::ensemblr::updates::publish(&hints, hint_version).await;
                }
            },
        )
        .await
}
