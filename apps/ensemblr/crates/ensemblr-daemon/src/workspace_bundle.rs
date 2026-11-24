//! The Workspace bundle: a Workspace's git state (a WIP commit through a
//! temporary index, the commits origin doesn't have, the checkpoint and
//! archive refs) written to a file and applied on another clone, with the
//! places each Harness keeps a transcript and `.context/`'s ignore file.
//! Phase 19's Move builds and restores a Workspace from it. Every git
//! command goes through `git::cli`, one at a time per Project's clone (its
//! git lock), off the async threads.
//!
//! - `bundle`: the git of a bundle, written and applied; `git` its plumbing.
//! - `files`: the safe file helpers the rest uses: private temporary files,
//!   placing a file inside a root, and refusing links.
//! - `transcripts`: where each Harness keeps a transcript here.
//! - `context`: `.context/` and its ignore file.

mod bundle;
mod context;
mod files;
mod git;
#[cfg(test)]
mod tests;
mod transcripts;

use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use ensemblr_core::bundle::{BundleRecord, GitOid};
use ensemblr_core::session::HarnessId;
use ensemblr_core::{ProjectId, WorkspaceId};

pub(crate) use self::bundle::allowed;
use self::files::Staged;
use self::git::Git;
pub(crate) use self::transcripts::Homes;
use crate::shared::Shared;
use crate::workspaces;

/// What the name of every temporary file a bundle makes starts with.
const PREFIX: &str = ".ensemblr-bundle.";

/// The directory in the data directory where bundles wait while they are
/// written or applied.
const STAGING: &str = "bundle-tmp";

/// Why a bundle couldn't be written or applied.
#[derive(Debug, thiserror::Error)]
pub(crate) enum BundleError {
    /// A commit the bundle needs is missing.
    #[error("commit {0} is missing")]
    BaseMissing(String),
    /// The branch is checked out in another worktree.
    #[error("the branch is checked out at {}", .0.display())]
    BranchCheckedOut(PathBuf),
    /// The bundle doesn't fit.
    #[error("{size} bytes; at most {limit} move")]
    TooLarge {
        /// Its size.
        size: u64,
        /// The most.
        limit: u64,
    },
    /// git, or the disk, failed; the log says why.
    #[error("{0}")]
    Failed(String),
}

/// Runs `work`, which reads or writes files, off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, BundleError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| BundleError::Failed("the daemon is stopping".to_owned()))
}

/// Logs `error` on `path` and answers [`BundleError::Failed`].
fn disk_failed(error: &io::Error, path: &Path) -> BundleError {
    tracing::warn!(%error, path = %path.display(), "a bundle couldn't use a file");
    BundleError::Failed(format!("couldn't use {}", path.display()))
}

/// The staging directory, made private, its stale leftovers swept.
fn staging(shared: &Shared) -> Result<PathBuf, BundleError> {
    let directory = shared.config.places.data_dir.join(STAGING);
    files::private_directory(&directory).map_err(|error| disk_failed(&error, &directory))?;
    let leftovers: Vec<PathBuf> = std::fs::read_dir(&directory)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    files::sweep(&leftovers);
    Ok(directory)
}

/// A Workspace's bundle written for a Move: a whole part 0, so a Move never
/// carries a chain. The file is deleted when this is dropped.
#[derive(Debug)]
pub(crate) struct MoveBundle {
    /// The part, without its chunks.
    pub(crate) record: BundleRecord,
    /// The bundle, in the staging directory.
    pub(crate) file: PathBuf,
    _staged: Staged,
}

/// Writes `workspace`'s bundle: its branch, a WIP commit of the files in its
/// worktree, its checkpoints, and what origin lacks of them.
///
/// # Errors
///
/// [`BundleError::Failed`] when the Workspace isn't live or git or the disk
/// fails.
pub(crate) async fn write_for_move(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<MoveBundle, BundleError> {
    let place = workspaces::git(shared, workspace).map_err(|failure| {
        tracing::warn!(?failure, %workspace, "a Move found no worktree to bundle");
        BundleError::Failed("the Workspace has no worktree".to_owned())
    })?;
    let (project, branch) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or_else(|| BundleError::Failed("the Workspace is gone".to_owned()))?;
        (entry.workspace.project, entry.workspace.branch.clone())
    };
    let staging = staging(shared)?;
    let git = Git {
        config: &shared.config,
        dir: &place.worktree,
    };
    let lock = shared.state.project_lock(project);
    let _one_at_a_time = lock.lock().await;
    let now = bundle::now(git, &place, workspace, &branch, (false, &staging)).await?;
    let mut staged = Staged::default();
    let written = bundle::write(
        git,
        (&place, workspace, &branch),
        &now,
        &[],
        (&staging, &mut staged),
    )
    .await?;
    Ok(MoveBundle {
        record: written.record,
        file: written.file,
        _staged: staged,
    })
}

/// What [`apply_for_move`] made in the clone beyond the worktree, so a
/// discard can take it away again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Created {
    /// The refs the bundle created: checkpoints and the archive ref. A ref
    /// that was there already isn't listed.
    pub(crate) refs: Vec<String>,
    /// The branch didn't exist and now does.
    pub(crate) branch_created: bool,
}

/// Takes `record`'s part, at `file`, into `project`'s clone and builds the
/// Workspace's worktree at `worktree` from it: the branch checked out at the
/// part's head, the WIP as unstaged changes, new files untracked. What
/// origin has is fetched first. A failure removes whatever this made.
///
/// The caller holds the Project lock and has checked that the branch isn't checked out elsewhere and
/// doesn't hold commits the bundle lacks: `check_out` moves a branch.
///
/// # Errors
///
/// [`BundleError::BaseMissing`] when origin lacks what the part builds on,
/// [`BundleError::Failed`] when git or the disk fails.
pub(crate) async fn apply_for_move(
    shared: &Shared,
    project: ProjectId,
    workspace: WorkspaceId,
    record: &BundleRecord,
    file: &Path,
    worktree: &Path,
) -> Result<Created, BundleError> {
    let root = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
        .ok_or_else(|| BundleError::Failed("the Project is gone".to_owned()))?;
    let git = Git {
        config: &shared.config,
        dir: &root,
    };
    bundle::fetch_missing(git, REMOTE, record).await?;
    let mut lacking = Vec::new();
    for bundled in &record.refs {
        if git.resolve(&bundled.name).await.is_none() {
            lacking.push(bundled.name.clone());
        }
    }
    let branch_ref = format!("refs/heads/{}", record.branch);
    let created = Created {
        refs: lacking,
        branch_created: git.resolve(&branch_ref).await.is_none(),
    };
    let built = build(git, workspace, record, file, worktree).await;
    if let Err(error) = &built {
        tracing::warn!(%error, %workspace, "a Move couldn't build its worktree; taking away what it made");
        undo(git, &created, &branch_ref, worktree).await;
    }
    built.map(|()| created)
}

/// Fetches from `remote` into the clone at `root` the commits among `needed`
/// it lacks: `branches` first, then each commit still missing by its id.
/// A Move's target runs it before it can take a bundle in.
///
/// # Errors
///
/// [`BundleError::BaseMissing`] naming a commit that is still missing.
pub(crate) async fn fetch_needed(
    shared: &Shared,
    root: &Path,
    (remote, branches): (&str, &[&str]),
    needed: &[GitOid],
) -> Result<(), BundleError> {
    let git = Git {
        config: &shared.config,
        dir: root,
    };
    bundle::fetch_needed(git, remote, branches, needed).await
}

/// The remote a Move's target fetches from: a Project needs an `origin` to
/// move at all.
const REMOTE: &str = "origin";

/// Takes the part in and makes the worktree.
async fn build(
    git: Git<'_>,
    workspace: WorkspaceId,
    record: &BundleRecord,
    file: &Path,
    worktree: &Path,
) -> Result<(), BundleError> {
    bundle::apply(git, workspace, record, file).await?;
    git.run([
        std::ffi::OsStr::new("worktree"),
        std::ffi::OsStr::new("add"),
        std::ffi::OsStr::new("--no-checkout"),
        std::ffi::OsStr::new("--detach"),
        worktree.as_os_str(),
        std::ffi::OsStr::new(record.head.as_str()),
    ])
    .await?;
    let inside = Git {
        config: git.config,
        dir: worktree,
    };
    bundle::check_out(inside, &record.branch, &record.head, &record.wip).await
}

/// Takes away what [`build`] may have made: the worktree, the refs it
/// created and the branch if it was new. Best effort; the log says what
/// stayed.
async fn undo(git: Git<'_>, created: &Created, branch_ref: &str, worktree: &Path) {
    let removed = git
        .run([
            std::ffi::OsStr::new("worktree"),
            std::ffi::OsStr::new("remove"),
            std::ffi::OsStr::new("--force"),
            worktree.as_os_str(),
        ])
        .await;
    if removed.is_err() {
        // `worktree add` may not have got as far as registering it.
        let gone = worktree.to_owned();
        let _ = blocking(move || std::fs::remove_dir_all(gone)).await;
        let _ = git.run(["worktree", "prune"]).await;
    }
    let names = created
        .refs
        .iter()
        .map(String::as_str)
        .chain(created.branch_created.then_some(branch_ref));
    for name in names {
        if let Err(error) = git.run(["update-ref", "-d", name]).await {
            tracing::warn!(%error, name, "a Move left a ref behind");
        }
    }
}

/// About how many bytes the commits `workspace`'s branch has and the
/// clone's remotes lack take: the part of a bundle that grows with the
/// work, for a Check that writes nothing. `0` when git can't say.
pub(crate) async fn estimate_bundle(shared: &Shared, workspace: WorkspaceId) -> u64 {
    let Ok(place) = workspaces::git(shared, workspace) else {
        return 0;
    };
    let git = Git {
        config: &shared.config,
        dir: &place.worktree,
    };
    git.run([
        "rev-list",
        "--objects",
        "--disk-usage",
        "HEAD",
        "--not",
        "--remotes",
    ])
    .await
    .ok()
    .and_then(|out| String::from_utf8(out).ok())
    .and_then(|text| text.trim().parse().ok())
    .unwrap_or(0)
}

/// The Harness conversations of a Workspace whose files a Move carries.
pub(crate) type Conversations = Vec<(HarnessId, ensemblr_base::SessionId)>;

/// The transcript files of `conversations` for turns in `worktree`, each
/// named `<conversation id>/<name under the Harness's place>`. Blocks.
///
/// # Errors
///
/// What reading a directory failed with.
pub(crate) fn transcripts_of(
    homes: &Homes,
    conversations: &Conversations,
    worktree: &Path,
) -> io::Result<Vec<Found>> {
    let mut all = Vec::new();
    for (harness, id) in conversations {
        for found in transcripts::files_of(homes, *harness, *id, worktree)? {
            all.push(Found {
                name: format!("{id}/{}", found.name),
                ..found
            });
        }
    }
    Ok(all)
}

/// A file a Move packs: its name in the package, where it is and its size
/// and mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    /// The name, relative and `/`-separated.
    pub(crate) name: String,
    /// Where it is.
    pub(crate) path: PathBuf,
    /// Its size.
    pub(crate) len: u64,
    /// Its Unix mode, the permission bits.
    pub(crate) mode: u32,
}

/// What [`walk`] found.
#[derive(Debug, Default)]
pub(crate) struct Walked {
    /// The regular files.
    pub(crate) files: Vec<Found>,
    /// What isn't one and was left out: links, sockets and pipes, by name.
    pub(crate) skipped: Vec<String>,
}

/// `path` as a [`Found`] named `name`: `None` when it isn't there or isn't
/// a regular file (a link isn't followed).
///
/// # Errors
///
/// What looking at it failed with, other than it not being there.
pub(crate) fn file_of(path: &Path, name: &str) -> io::Result<Option<Found>> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(Some(Found {
            name: name.to_owned(),
            path: path.to_owned(),
            len: metadata.len(),
            mode: metadata.mode() & 0o777,
        })),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Every regular file under `root`, named `<prefix>/<relative>` (or the
/// relative name when `prefix` is empty). Links, sockets and pipes aren't
/// followed and are listed as skipped; a name that isn't UTF-8 too. A
/// `root` that isn't there has none, and one that is itself a link (a
/// branch can commit `.context` as one) is skipped whole, never entered.
///
/// # Errors
///
/// What reading a directory failed with.
pub(crate) fn walk(root: &Path, prefix: &str) -> io::Result<Walked> {
    let mut walked = Walked::default();
    match std::fs::symlink_metadata(root) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => {
            walked.skipped.push(if prefix.is_empty() {
                root.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                prefix.to_owned()
            });
            return Ok(walked);
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(walked),
        Err(error) => return Err(error),
    }
    let mut pending = vec![(root.to_owned(), prefix.to_owned())];
    while let Some((directory, name)) = pending.pop() {
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let Some(part) = entry.file_name().to_str().map(str::to_owned) else {
                walked
                    .skipped
                    .push(entry.file_name().to_string_lossy().into_owned());
                continue;
            };
            let named = if name.is_empty() {
                part
            } else {
                format!("{name}/{part}")
            };
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push((entry.path(), named));
            } else if kind.is_file() {
                let metadata = entry.metadata()?;
                walked.files.push(Found {
                    name: named,
                    path: entry.path(),
                    len: metadata.len(),
                    mode: metadata.mode() & 0o777,
                });
            } else {
                // A link, a socket or a pipe.
                walked.skipped.push(named);
            }
        }
    }
    walked.files.sort_by(|one, two| one.name.cmp(&two.name));
    walked.skipped.sort();
    Ok(walked)
}

/// A new file at `path` only the user may read; it must not exist.
///
/// # Errors
///
/// What making it failed with.
pub(crate) fn create_private(path: &Path) -> io::Result<File> {
    files::create_private(path)
}

/// Makes `directory` and any parent it lacks, readable by the user alone.
///
/// # Errors
///
/// What making them failed with.
pub(crate) fn private_directory(directory: &Path) -> io::Result<()> {
    files::private_directory(directory)
}
