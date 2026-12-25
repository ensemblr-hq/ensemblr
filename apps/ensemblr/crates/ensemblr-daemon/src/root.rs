//! The root directory (phase 15 §1.7, Builder A): kept in the local table
//! under `root`, judged by `ensemblr_core::root::verdict` over what is on
//! disk, and changed only after the user confirms. Changing it re-resolves
//! the places, makes the managed folders, points new clones, Workspaces and
//! the watcher there, and rechecks every Workspace for `Missing`; it moves
//! nothing and deletes nothing (ADR 0106; Ensemblr 0.2 ADR 0017).
//!
//! The root in use lives in the config service, so the config's
//! subscribers see it change; [`current`] is where new things go. The
//! records keep their absolute paths, so what is already somewhere stays
//! there.

use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_core::cutover::CutoverRootIdentity;
use ensemblr_core::paths::Isolation;
use ensemblr_core::paths::Places;
use ensemblr_core::product::Channel;
use ensemblr_core::root::{
    ManagedDir, RootInfo, RootListing, RootProblem, RootSource, RootVerdict, verdict,
};
use ensemblr_core::setup::CheckId;
use ensemblr_protocol::settings::{SettingsFailure, SettingsNotice, SettingsResponse};
use ensemblr_protocol::{Failure, Notice, Response, WorkState};

use crate::shared::Shared;
use crate::{store, user_config, workspaces};

/// The local table's key for the root the user chose.
const KEY: &str = "root";

/// Where new clones and Workspaces go now.
pub(crate) fn current(shared: &Shared) -> PathBuf {
    shared.settings.config.root().path
}

/// The daemon's places with [`current`] as the root.
pub(crate) fn places(shared: &Shared) -> Places {
    Places {
        root: current(shared),
        ..shared.config.places.clone()
    }
}

/// Settles the root as the daemon starts: the environment's, else the one
/// the user chose, else the configured default.
pub(crate) fn started(shared: &Arc<Shared>) {
    let configured = shared.config.places.root.clone();
    let root = if environment_sets_root(shared.config.product.channel) {
        RootInfo {
            path: configured,
            source: RootSource::Environment,
        }
    } else {
        stored(shared).map_or(
            RootInfo {
                path: configured,
                source: RootSource::Default,
            },
            |path| RootInfo {
                path,
                source: RootSource::Stored,
            },
        )
    };
    user_config::set_root(shared, root);
}

/// Whether `ENSEMBLR_ROOT` or `ENSEMBLR_DIRS` sets the root, so
/// it can't be changed from the app.
fn environment_sets_root(channel: Channel) -> bool {
    let environment = channel.spec().environment;
    [environment.root, environment.dirs]
        .iter()
        .any(|variable| std::env::var_os(variable).is_some_and(|value| !value.is_empty()))
}

/// The root the user chose, from the local table.
fn stored(shared: &Shared) -> Option<PathBuf> {
    shared
        .state
        .store()
        .read(|connection| store::local_setting(connection, KEY))
        .map_err(|error| tracing::warn!(%error, "couldn't read the stored root"))
        .ok()
        .flatten()
        .map(PathBuf::from)
}

/// Whether `path` can be the root → `RootVerdict`.
///
/// # Errors
///
/// None yet; reading the folder never fails a verdict, it refuses.
#[expect(
    clippy::unnecessary_wraps,
    reason = "settings_ops answers every request with a Result"
)]
pub(crate) fn check(shared: &Arc<Shared>, path: &Path) -> Result<Response, Failure> {
    Ok(Response::Settings(SettingsResponse::RootVerdict {
        verdict: disk_verdict(path, &shared.config.isolation),
    }))
}

/// The identity of the confirmed directory at its original path.
#[derive(Debug)]
pub(crate) struct ConfirmedRoot {
    path: PathBuf,
    identity: CutoverRootIdentity,
}

impl ConfirmedRoot {
    /// Captures the directory at `path`, refusing a missing or symlinked root.
    pub(crate) fn capture(path: &Path) -> Result<Self, Failure> {
        Ok(Self {
            path: path.to_owned(),
            identity: directory_identity(path).ok_or_else(root_changed)?,
        })
    }

    /// Returns the captured device and inode for the plan and receipt.
    pub(crate) fn identity(&self) -> CutoverRootIdentity {
        self.identity
    }

    /// Checks that `path` still reaches the captured directory.
    ///
    /// A same-user replacement between this check and the next write is outside cutover's scope.
    pub(crate) fn verify(&self, destination: &Path) -> Result<(), Failure> {
        if directory_identity(&self.path) == Some(self.identity)
            && directory_identity(destination) == Some(self.identity)
        {
            Ok(())
        } else {
            Err(root_changed())
        }
    }
}

/// Reads the device and inode of a directory, refusing a symlink at `path`.
fn directory_identity(path: &Path) -> Option<CutoverRootIdentity> {
    let metadata = fs::symlink_metadata(path).ok()?;
    metadata.is_dir().then(|| CutoverRootIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
    })
}

/// Builds the refusal for a root replaced during apply.
fn root_changed() -> Failure {
    Failure::Cutover(ensemblr_protocol::CutoverFailure::RootChanged)
}

/// Makes `path` the root → `RootChanged`, with a notice for clones under
/// its `repos/` no Project names, and checks it again for Diagnostics.
///
/// # Errors
///
/// `root_refused` with the verdict's problem, `root_from_environment`,
/// `write_failed` when a managed folder can't be made.
pub(crate) async fn set(shared: &Arc<Shared>, path: PathBuf) -> Result<Response, Failure> {
    set_inner(shared, path, None).await
}

/// Saves a root confirmed through cutover after verifying its captured directory identity.
pub(crate) async fn set_confirmed(
    shared: &Arc<Shared>,
    path: PathBuf,
    confirmed: Arc<ConfirmedRoot>,
) -> Result<Response, Failure> {
    set_inner(shared, path, Some(confirmed)).await
}

/// Prepares and stores `path`, allowing extra content only for a confirmed cutover root.
async fn set_inner(
    shared: &Arc<Shared>,
    path: PathBuf,
    confirmed: Option<Arc<ConfirmedRoot>>,
) -> Result<Response, Failure> {
    if environment_sets_root(shared.config.product.channel) {
        return Err(Failure::Settings(SettingsFailure::RootFromEnvironment));
    }
    let known: Vec<PathBuf> = shared
        .state
        .records()
        .projects
        .values()
        .map(|entry| entry.place.path.clone())
        .collect();
    let prepared = path.clone();
    let isolation = shared.config.isolation.clone();
    let checking = confirmed.clone();
    let unregistered = tokio::task::spawn_blocking(move || {
        prepare(&prepared, &known, &isolation, checking.as_deref())
    })
    .await
    .map_err(|_| Failure::Internal)??;
    let text = store::text(&path).map_err(|error| workspaces::internal(&error))?;
    if let Some(confirmed) = confirmed {
        confirmed.verify(&path)?;
    }
    shared
        .state
        .store()
        .local(|sql| store::put_local_setting(sql, KEY, Some(text)))
        .map_err(|error| workspaces::internal(&error))?;
    let root = RootInfo {
        path: path.clone(),
        source: RootSource::Stored,
    };
    user_config::set_root(shared, root.clone());
    recheck_missing(shared);
    if let Err(failure) = crate::setup::recheck(shared, Some(vec![CheckId::Root])) {
        tracing::debug!(%failure, "couldn't check the new root");
    }
    let notices = if unregistered == 0 {
        Vec::new()
    } else {
        vec![Notice::Settings(SettingsNotice::UnregisteredClonesFound {
            count: unregistered,
        })]
    };
    Ok(Response::Settings(SettingsResponse::RootChanged {
        root,
        places: places(shared),
        notices,
    }))
}

/// Judges `path`, makes its managed folders, and counts the clones in its
/// `repos/` that aren't one of `known`.
fn prepare(
    path: &Path,
    known: &[PathBuf],
    isolation: &Isolation,
    confirmed: Option<&ConfirmedRoot>,
) -> Result<u32, Failure> {
    validate(path, isolation, confirmed.is_some())?;
    if let Some(confirmed) = confirmed {
        confirmed.verify(path)?;
        crate::cutover::validate_managed(path)?;
    }
    for dir in ManagedDir::ALL {
        let folder = path.join(dir.name());
        fs::create_dir_all(&folder).map_err(|error| {
            user_config::write::write_failed(&folder, &error, "make the root's folder")
        })?;
    }
    let known: Vec<PathBuf> = known
        .iter()
        .filter_map(|path| path.canonicalize().ok())
        .collect();
    let clones = fs::read_dir(path.join(ManagedDir::Repos.name()))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|clone| clone.join(".git").exists())
        .filter(|clone| {
            clone
                .canonicalize()
                .is_ok_and(|real| !known.contains(&real))
        })
        .count();
    Ok(u32::try_from(clones).unwrap_or(u32::MAX))
}

/// Refuses a root that fails the disk checks, allowing extra content when confirmed for cutover.
pub(crate) fn validate(
    path: &Path,
    isolation: &Isolation,
    allow_unmanaged: bool,
) -> Result<(), Failure> {
    if let RootVerdict::Refused { problem } = disk_verdict(path, isolation)
        && !(allow_unmanaged && matches!(problem, RootProblem::UnmanagedContent { .. }))
    {
        return Err(Failure::Settings(SettingsFailure::RootRefused { problem }));
    }
    Ok(())
}

/// Judges a proposed absolute root against `isolation` before reading it,
/// including the location reached through symlinked ancestors.
pub(crate) fn disk_verdict(path: &Path, isolation: &Isolation) -> RootVerdict {
    if !path.is_absolute() {
        return RootVerdict::Refused {
            problem: RootProblem::Relative,
        };
    }
    let home = home();
    let only = Places {
        root: path.to_owned(),
        config_dir: path.to_owned(),
        data_dir: path.to_owned(),
        socket: path.to_owned(),
    };
    if crate::daemon::forbidden_places(&only, &home, isolation).is_some() {
        return RootVerdict::Refused {
            problem: RootProblem::Forbidden,
        };
    }
    verdict(&listing(path), &home, isolation)
}

/// What is at `path`, for its verdict.
fn listing(path: &Path) -> RootListing {
    let metadata = fs::metadata(path).ok();
    let is_dir = metadata.as_ref().is_some_and(fs::Metadata::is_dir);
    let entries: Vec<String> = if is_dir {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    } else {
        Vec::new()
    };
    let nonempty = ManagedDir::ALL
        .into_iter()
        .filter(|dir| {
            fs::read_dir(path.join(dir.name())).is_ok_and(|mut entries| entries.next().is_some())
        })
        .collect();
    RootListing {
        path: path.to_owned(),
        exists: metadata.is_some(),
        is_dir,
        writable: writable(path),
        entries,
        nonempty,
    }
}

/// Whether the daemon can write at `path`, or make it: the nearest folder
/// that exists, `path` or one above it, takes new entries.
fn writable(path: &Path) -> bool {
    path.ancestors()
        .find(|place| place.exists())
        .is_some_and(|place| {
            place.is_dir() && rustix::fs::access(place, rustix::fs::Access::WRITE_OK).is_ok()
        })
}

/// The user's home, which the forbidden places are under.
fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// Every live Workspace whose worktree isn't there any more is `Missing`.
fn recheck_missing(shared: &Shared) {
    let ready: Vec<(WorkspaceId, PathBuf)> = shared
        .state
        .records()
        .workspaces
        .iter()
        .filter(|(_, entry)| {
            entry.workspace.lifecycle == Lifecycle::Live && entry.work == WorkState::Ready
        })
        .map(|(id, entry)| (*id, entry.place.path.clone()))
        .collect();
    for (workspace, path) in ready {
        if !workspaces::is_worktree(&path) {
            workspaces::change(shared, workspace, |entry| {
                if entry.work == WorkState::Ready {
                    entry.work = WorkState::Missing;
                }
            });
        }
    }
}
