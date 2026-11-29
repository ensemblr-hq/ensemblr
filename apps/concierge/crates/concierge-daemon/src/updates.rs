//! Concierge's machine-local update preference and turn guard.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_protocol::{
    Failure, FailureKind, Response, UpdateRequest, UpdateRestart, UpdateState,
};
use ensemblr_bridge::updates::UpdateIntent;
use ensemblr_update::App;
use ensemblr_update::daemon::{PairGate, Updates};
use tokio::sync::Mutex;

use crate::registry::Registry;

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
        let preference = directory.join("automatic-updates.json");
        let enabled = match std::fs::read(&preference) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                tracing::warn!(%error, "invalid automatic updates preference");
                false
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => true,
            Err(error) => {
                tracing::warn!(%error, "couldn't read the automatic updates preference");
                false
            }
        };
        Self {
            worker: Updates::new(App::Concierge, env!("CARGO_PKG_VERSION"), enabled),
            preference,
            writing: Mutex::new(()),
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
            Response::UpdateSnapshot(local.worker.watch(after.as_deref()).await)
        }
        UpdateRequest::SetAutomatic { enabled } => {
            local.set_enabled(enabled).await?;
            Response::Done
        }
        UpdateRequest::Restart { version, force } => Response::UpdateRestart(
            restart(
                registry,
                UpdateIntent {
                    version,
                    force,
                    defer: false,
                },
            )
            .await,
        ),
        UpdateRequest::Defer { version } => Response::UpdateRestart(
            restart(
                registry,
                UpdateIntent {
                    version,
                    force: false,
                    defer: true,
                },
            )
            .await,
        ),
    })
}

/// Routes the local choice through Ensemblr if paired, or installs locally when standalone.
async fn restart(registry: &Arc<Registry>, intent: UpdateIntent) -> UpdateRestart {
    let snapshot = registry.shared.updates.worker.snapshot();
    if !snapshot.automatic_updates || snapshot.state == UpdateState::Unsupported {
        return UpdateRestart::Unavailable;
    }
    if snapshot.state
        != (UpdateState::Ready {
            version: intent.version.clone(),
        })
    {
        return UpdateRestart::Stale;
    }
    if let Some(result) = crate::ensemblr::updates::request(&registry.shared, intent.clone()).await
    {
        return result;
    }
    install(registry, intent, None).await
}

/// Installs or defers the staged version with new turns excluded during the decision and swap.
pub(crate) async fn install(
    registry: &Arc<Registry>,
    intent: UpdateIntent,
    gate: Option<PairGate>,
) -> UpdateRestart {
    let shared = Arc::clone(&registry.shared);
    let paired = gate.is_some();
    registry
        .shared
        .updates
        .worker
        .install(intent.version, intent.defer, gate, move || {
            let reservation = shared
                .admissions
                .reserve_update(intent.force, || shared.busy_tasks())
                .map_err(|count| UpdateRestart::TurnsRunning { count })?;
            Ok(move |installed| reservation.finish(installed && !paired))
        })
        .await
}
