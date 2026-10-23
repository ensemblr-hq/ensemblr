//! Where a link to a file the user attaches may lead (ADR 0026): to a file
//! Concierge would show a Task at Home access, or to one outside the places
//! it keeps out of every Task's reach. A link anywhere else may be one a
//! Task planted, to have the daemon copy what the Task can't read into a
//! place it can.

use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::{AccessLevel, TaskId};
use concierge_protocol::{Failure, FailureKind};
use concierge_sandbox::{Config, Reach};

use crate::registry::{Registry, internal, unknown_task};
use crate::task::launch;

/// What Concierge keeps out of every Task's reach.
pub(crate) struct Kept {
    /// What a Task at Home access is shown.
    reach: Reach,
    /// The directories, without links, where what Home access doesn't
    /// show is kept out on purpose: the home directory, the daemon's data
    /// directory and its socket's directory.
    guarded: Vec<PathBuf>,
}

impl Kept {
    /// What `reach` doesn't show in `guarded`. Looks at the file system to
    /// resolve the links in `guarded`; `reach` resolves its own.
    pub(crate) fn new(reach: Reach, guarded: &[PathBuf]) -> Self {
        Self {
            reach,
            guarded: guarded
                .iter()
                .map(|named| fs::canonicalize(named).unwrap_or_else(|_| named.clone()))
                .collect(),
        }
    }

    /// Whether `real`, a path without links, is kept out of every Task's
    /// reach.
    pub(super) fn keeps_out(&self, real: &Path) -> bool {
        self.guarded
            .iter()
            .any(|directory| real.starts_with(directory))
            && !self.reach.shows(real)
    }
}

/// What Concierge keeps out of reach, for a message to `task`. Its own
/// Scratch, Project directory and Folders are shown, as Home access would
/// show them to it.
pub(super) async fn for_task(registry: &Registry, task: TaskId) -> Result<Kept, Failure> {
    let shared = &registry.shared;
    let (task, project) = shared
        .store
        .read(move |reader| {
            let Some(summary) = reader.task(task)? else {
                return Ok(None);
            };
            let project = match summary.task.project() {
                Some(project) => reader.project(project)?,
                None => None,
            };
            Ok(Some((summary.task, project)))
        })
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| unknown_task(task))?;
    let places = launch::reachable_places(shared, &task, project.as_ref())
        .await
        .map_err(|message| Failure::new(FailureKind::InvalidRequest, message))?;
    let config = match &shared.sandboxing.settings {
        Some(path) => Config::load(path, &places.home)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read the sandbox settings; checking attachments with the defaults");
                Config::default()
            }),
        None => Config::default(),
    };
    let guarded = vec![
        places.home.clone(),
        shared.layout.data().to_owned(),
        shared.sandboxing.socket_directory.clone(),
    ];
    tokio::task::spawn_blocking(move || {
        Kept::new(
            Reach::for_listing(AccessLevel::HomeAccess, &places, &config),
            &guarded,
        )
    })
    .await
    .map_err(|error| {
        Failure::new(
            FailureKind::Internal,
            format!("Checking the attachments stopped: {error}"),
        )
    })
}
