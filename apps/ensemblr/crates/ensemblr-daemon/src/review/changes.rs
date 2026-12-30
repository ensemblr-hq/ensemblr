//! Builder A: change lists for the three sources and the six statuses, one
//! cached diff per blob pair extending phase 4's change stats, texts by
//! content, word diffs near the viewport, the file tree, Viewed marks,
//! discard with its token, conflicts, and the change list and patch text
//! phase 12's `ensemblr_get_workspace_diff` reads. Plan §2.2, §2.3 (but the
//! index and ⌘P search, which phase 8 builds), §2.9.
//!
//! A declares its own submodules here (`changes/*.rs`); `crate::stats` is
//! A's too.
//!
//! Everything that reads git runs on the blocking pool, one job at a time
//! per Workspace, but for a count that keeps nothing ([`uncommitted`]), and
//! four across the daemon. Each job opens its
//! repository on its own thread: gix's `ThreadSafeRepository` is `Send`
//! only with its `parallel` feature, which the workspace leaves off.

mod blobs;
pub(crate) mod child;
mod conflicts;
mod discard;
mod engine;
mod files;
mod lists;
mod lru;
mod requests;
mod sources;

pub(crate) use blobs::{file_path, git_blob};
pub(crate) use child::Child;

use std::collections::HashMap;
use std::os::fd::AsFd;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ensemblr_core::review::hunks::LineMap;
use ensemblr_core::review::patch::FilePatch;
use ensemblr_core::review::{ContentHash, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use ensemblr_protocol::{
    ChangeList, CommitInfo, ConflictList, Failure, FileDiff, GitCommand, Response, ReviewFailure,
    ReviewRequest, ReviewResponse, ReviewUpdate,
};
use gix::{ObjectId, Repository};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;

use self::engine::Caches;
use self::lists::Listing;
pub(crate) use self::requests::confirm_discard;
use self::requests::{count, preview_discard, read_file_diff, read_text, set_viewed};
use self::sources::{
    change_list_of, files_now, known_files, listed, old_base, put, remember, resolve, source_files,
    unreadable,
};
use crate::config::Config;
use crate::git::WorkspaceGit;
use crate::git::read;
use crate::outbox::Subscriber;
use crate::review::feeds::Topic;
use crate::shared::Shared;
use crate::state::lock;
use crate::stats::Stats;
use crate::stats::side::{Reader, Side};
use crate::watch::Batch;
use crate::workspaces;

/// How many review reads run at once across the daemon.
const READS_AT_ONCE: usize = 4;

/// A text the daemon holds, by its content.
#[derive(Debug, Clone)]
pub(crate) struct Text {
    /// Its content.
    pub(crate) hash: ContentHash,
    /// The text, cut at the display limit.
    pub(crate) text: Arc<str>,
}

/// A whole Workspace's patch, cut on whole files to fit its budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatchText {
    /// The patch.
    pub(crate) text: String,
    /// The files left out, each readable alone with [`file_patch`].
    pub(crate) omitted: Vec<RepoPath>,
}

/// Builder A's state: the diff, text and word caches (byte-bounded LRUs),
/// and what each open Workspace's sources hold.
#[derive(Debug)]
pub(crate) struct Changes {
    caches: Arc<Caches>,
    /// One read at a time per Workspace.
    turns: Turns,
    /// One count of the uncommitted files at a time per Workspace, so that the
    /// last one answered is the last one read.
    counts: Turns,
    /// [`READS_AT_ONCE`] reads across the daemon.
    slots: Arc<Semaphore>,
    sources: Mutex<Sources>,
}

/// What the sources hold between batches.
#[derive(Debug, Default)]
struct Sources {
    /// Each watched Workspace's stats, as its worker last worked them out:
    /// the All changes source.
    all: HashMap<WorkspaceId, Arc<Stats>>,
    /// The Uncommitted source's stats, while someone follows it.
    uncommitted: HashMap<WorkspaceId, Stats>,
    /// The last list each followed topic was sent, and its files.
    last: HashMap<(WorkspaceId, DiffSource), (Arc<Listing>, ChangeList)>,
    /// The conflicts against the base, by the `HEAD` and base tip they
    /// were worked out from.
    against: HashMap<WorkspaceId, ((ObjectId, ObjectId), Vec<RepoPath>)>,
}

impl Changes {
    /// Empty caches.
    pub(crate) fn new(_config: &Config) -> Self {
        Self {
            caches: Arc::default(),
            turns: Mutex::default(),
            counts: Mutex::default(),
            slots: Arc::new(Semaphore::new(READS_AT_ONCE)),
            sources: Mutex::default(),
        }
    }

    /// `workspace`'s turn: held by the one read of it that runs.
    fn turn(&self, workspace: WorkspaceId) -> Arc<Semaphore> {
        turn_of(&self.turns, workspace)
    }
}

/// What each Workspace's reads of one kind queue for, one at a time.
type Turns = Mutex<HashMap<WorkspaceId, Arc<Semaphore>>>;

/// `workspace`'s turn in `turns`, made when it has none yet.
fn turn_of(turns: &Turns, workspace: WorkspaceId) -> Arc<Semaphore> {
    Arc::clone(
        lock(turns)
            .entry(workspace)
            .or_insert_with(|| Arc::new(Semaphore::new(1))),
    )
}

/// What a read on the blocking pool can fail with: a git read, which the
/// client gets as `git_failed`, or a refusal with its own code.
#[derive(Debug)]
enum Fault {
    Read(gix::Error),
    Refused(Failure),
}

impl From<gix::Error> for Fault {
    fn from(error: gix::Error) -> Self {
        Self::Read(error)
    }
}

impl From<Failure> for Fault {
    fn from(failure: Failure) -> Self {
        Self::Refused(failure)
    }
}

impl From<ReviewFailure> for Fault {
    fn from(failure: ReviewFailure) -> Self {
        Self::Refused(Failure::Review(failure))
    }
}

/// The failure of a git read.
const fn read_failed() -> Failure {
    Failure::GitFailed {
        command: GitCommand::Read,
        status: None,
    }
}

/// [`blocking`] on `worktree`, a Child worktree of `workspace`, or on the
/// root worktree for `None`.
///
/// # Errors
///
/// [`Failure::WorktreeNotFound`] for a child that isn't live.
async fn blocking_at<T, F>(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    job: F,
) -> Result<T, Failure>
where
    T: Send + 'static,
    F: FnOnce(&Repository, &WorkspaceGit, &Caches) -> Result<T, Fault> + Send + 'static,
{
    let git = match worktree {
        Some(child) => workspaces::children::git(shared, workspace, child)?,
        None => workspaces::git(shared, workspace)?,
    };
    blocking_in(shared, workspace, git, job).await
}

/// Runs `job` on `workspace`'s repository on the blocking pool, in its
/// turn.
async fn blocking<T, F>(shared: &Arc<Shared>, workspace: WorkspaceId, job: F) -> Result<T, Failure>
where
    T: Send + 'static,
    F: FnOnce(&Repository, &WorkspaceGit, &Caches) -> Result<T, Fault> + Send + 'static,
{
    let git = workspaces::git(shared, workspace)?;
    blocking_in(shared, workspace, git, job).await
}

/// [`blocking`] on the repository `git` names, in `workspace`'s turn: a
/// Child worktree's, whose reads share its Workspace's turn and slots.
async fn blocking_in<T, F>(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    git: WorkspaceGit,
    job: F,
) -> Result<T, Failure>
where
    T: Send + 'static,
    F: FnOnce(&Repository, &WorkspaceGit, &Caches) -> Result<T, Fault> + Send + 'static,
{
    let _turn = shared.review.changes.turn(workspace).acquire_owned().await;
    out_of_turn(shared, workspace, git, job).await
}

/// Runs `job` as [`blocking_in`] does, with one of the daemon's slots but
/// not in `workspace`'s turn: for a read that keeps nothing in the sources,
/// which the turn puts in order (ADR 0274).
///
/// # Errors
///
/// What `job` refuses with, or the failure of a git read.
async fn out_of_turn<T, F>(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    git: WorkspaceGit,
    job: F,
) -> Result<T, Failure>
where
    T: Send + 'static,
    F: FnOnce(&Repository, &WorkspaceGit, &Caches) -> Result<T, Fault> + Send + 'static,
{
    let changes = &shared.review.changes;
    let _slot = Arc::clone(&changes.slots).acquire_owned().await;
    let caches = Arc::clone(&changes.caches);
    let ran = spawn_blocking(move || {
        let repo = read::open_to_show(&git.worktree)?;
        job(&repo, &git, &caches)
    })
    .await;
    match ran {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(Fault::Refused(failure))) => Err(failure),
        Ok(Err(Fault::Read(error))) => {
            tracing::warn!(%error, %workspace, "a review read failed");
            Err(read_failed())
        }
        Err(error) => {
            tracing::error!(%error, %workspace, "a review read panicked");
            Err(read_failed())
        }
    }
}

/// Answers `ListCommits`, `ReadFileDiff`, `ReadWords`, `ReadText`,
/// `SetViewed`, `PreviewDiscard`, `Discard`, `ListDirectory`,
/// `ListConflicts` and `ReadConflict`; anything else is `Unsupported`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    let answer = match request {
        ReviewRequest::ListCommits {
            workspace,
            limit,
            worktree,
        } => ReviewResponse::Commits {
            commits: commits_in(shared, workspace, worktree, limit).await?,
        },
        ReviewRequest::ReadFileDiff {
            workspace,
            source,
            path,
            have,
            worktree,
        } => ReviewResponse::FileDiff {
            diff: Box::new(file_diff_in(shared, workspace, worktree, source, path, have).await?),
        },
        ReviewRequest::ReadWords {
            workspace,
            key,
            hunks,
        } => ReviewResponse::Words {
            words: blocking(shared, workspace, move |repo, _, caches| {
                engine::words_of(repo, caches, key, hunks)
            })
            .await?,
        },
        ReviewRequest::ReadText {
            workspace,
            text,
            worktree,
        } => ReviewResponse::Text {
            text: Box::new(read_text(shared, workspace, worktree, text).await?),
        },
        ReviewRequest::SetViewed {
            workspace,
            path,
            viewed,
        } => {
            set_viewed(shared, workspace, path, viewed).await?;
            return Ok(Response::Done);
        }
        ReviewRequest::PreviewDiscard { workspace, scope } => ReviewResponse::DiscardPreview {
            preview: preview_discard(shared, workspace, scope).await?,
        },
        ReviewRequest::Discard {
            workspace,
            scope,
            token,
        } => {
            let (tracked, untracked) = confirm_discard(shared, workspace, scope, token).await?;
            ReviewResponse::Discarded { tracked, untracked }
        }
        other => return directories_and_conflicts(shared, other).await,
    };
    Ok(Response::Review(answer))
}

/// The commits of `worktree`, a Child worktree of `workspace`, or of its
/// root worktree for `None`.
async fn commits_in(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    limit: u32,
) -> Result<Vec<CommitInfo>, Failure> {
    match worktree {
        Some(worktree) => {
            child::commits(shared, &Child::open(shared, workspace, worktree)?, limit).await
        }
        None => {
            blocking(shared, workspace, move |repo, git, _| {
                lists::commits(repo, git, limit)
            })
            .await
        }
    }
}

/// One file's diff in `worktree`, a Child worktree of `workspace`, or in its
/// root worktree for `None`.
async fn file_diff_in(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    source: DiffSource,
    path: RepoPath,
    have: Vec<ContentHash>,
) -> Result<FileDiff, Failure> {
    match worktree {
        Some(worktree) => {
            let child = Child::open(shared, workspace, worktree)?;
            child::file_diff(shared, &child, source, path, have).await
        }
        None => read_file_diff(shared, workspace, source, path, have).await,
    }
}

/// The most paths one ignored or existing paths request asks about.
const MOST_PATHS: usize = 500;

/// Answers the directory, path lookup and conflict queries in `request` via `shared`.
///
/// # Errors
///
/// Refuses unsupported requests, oversized batches and failed repository reads.
async fn directories_and_conflicts(
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    let answer = match request {
        ReviewRequest::ListDirectory {
            workspace,
            dir,
            offset,
            limit,
            worktree,
        } => ReviewResponse::Directory {
            listing: blocking_at(shared, workspace, worktree, move |repo, _, _| {
                files::list(repo, dir.as_ref(), offset, limit)
            })
            .await?,
        },
        ReviewRequest::IgnoredPaths {
            workspace,
            paths,
            worktree,
        } => {
            if paths.len() > MOST_PATHS {
                return Err(Failure::InvalidRequest {
                    field: "paths".to_owned(),
                });
            }
            ReviewResponse::Ignored {
                paths: blocking_at(shared, workspace, worktree, move |repo, _, _| {
                    let mut ignores = read::Ignores::new(repo)?;
                    Ok(paths
                        .into_iter()
                        .filter(|path| ignores.ignores(Path::new(path.as_str()), false))
                        .collect())
                })
                .await?,
            }
        }
        ReviewRequest::ExistingFiles {
            workspace,
            paths,
            worktree,
        } => ReviewResponse::Existing {
            paths: existing_files(shared, workspace, worktree, paths).await?,
        },
        ReviewRequest::ListConflicts { workspace } => ReviewResponse::Conflicts {
            conflicts: conflicts(shared, workspace).await?,
        },
        ReviewRequest::ReadConflict {
            workspace,
            path,
            have,
        } => ReviewResponse::Conflict {
            conflict: Box::new(
                blocking(shared, workspace, move |repo, git, caches| {
                    let heads = conflicts::heads(repo, git)?;
                    conflicts::read(repo, caches, &path, heads, &have)
                })
                .await?,
            ),
        },
        _ => return Err(Failure::Unsupported),
    };
    Ok(Response::Review(answer))
}

/// Returns the regular files among `paths` in `workspace`'s selected `worktree`, using `shared`.
///
/// # Errors
///
/// Refuses an oversized batch or a worktree that can't be opened.
async fn existing_files(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    worktree: Option<WorktreeId>,
    paths: Vec<RepoPath>,
) -> Result<Vec<RepoPath>, Failure> {
    if paths.len() > MOST_PATHS {
        return Err(Failure::InvalidRequest {
            field: "paths".to_owned(),
        });
    }
    blocking_at(shared, workspace, worktree, move |repo, _, _| {
        let Some(root) = repo.workdir().map(ensemblr_core::links::lexical) else {
            return Ok(Vec::new());
        };
        let dir = fs::open(&root, LOOKUP_DIRECTORY_FLAGS, Mode::empty()).map_err(|error| {
            tracing::debug!(%error, %workspace, "a review file lookup could not open the worktree");
            read_failed()
        })?;
        Ok(paths
            .into_iter()
            .filter(|path| {
                let full = ensemblr_core::links::lexical(&root.join(path.as_str()));
                full.strip_prefix(&root)
                    .is_ok_and(|relative| regular_file_at(&dir, relative))
            })
            .collect())
    })
    .await
}

/// Opens a directory for file lookup without following its final component.
const LOOKUP_DIRECTORY_FLAGS: OFlags = OFlags::DIRECTORY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// Reports whether `path` is a regular file below `root`, opening each
/// directory relative to its parent descriptor without following symlinks.
fn regular_file_at(root: &impl AsFd, path: &Path) -> bool {
    let mut parts = path.iter();
    let Some(file) = parts.next_back() else {
        return false;
    };
    let mut dir = None;
    for part in parts {
        let parent = dir.as_ref().map_or_else(|| root.as_fd(), AsFd::as_fd);
        let Ok(next) = fs::openat(parent, part, LOOKUP_DIRECTORY_FLAGS, Mode::empty()) else {
            return false;
        };
        dir = Some(next);
    }
    let parent = dir.as_ref().map_or_else(|| root.as_fd(), AsFd::as_fd);
    fs::statat(parent, file, AtFlags::SYMLINK_NOFOLLOW)
        .is_ok_and(|stat| FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile)
}

/// Opens a change list subscription for `subscriber`: follows
/// `Topic::Changes(workspace, source)` and answers `ChangesSubscribed` with
/// the list now. It is read and kept in the Workspace's turn, so a change
/// read meanwhile is sent after it, never replaced by it. A list that can't
/// be read answers the last one, or none, as `Unreadable`.
///
/// # Errors
///
/// What `workspaces::git` refuses, and for a commit what reading it does.
pub(crate) async fn subscribe(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
    subscriber: Subscriber,
) -> Result<ReviewResponse, Failure> {
    let git = workspaces::git(shared, workspace)?;
    if let DiffSource::Commit { commit } = source {
        blocking(shared, workspace, move |repo, _, caches| {
            lists::commit(repo, caches, commit)
        })
        .await?;
    }
    shared
        .review
        .feeds
        .follow(Topic::Changes(workspace, source), subscriber);
    let by = Arc::clone(shared);
    let read = blocking(shared, workspace, move |repo, git, caches| {
        let files = Arc::new(files_now(
            &by,
            (repo, git, caches),
            workspace,
            source,
            None,
        )?);
        let list = change_list_of(&by, workspace, source, &files, git.base.clone());
        remember(&by, workspace, source, files, &list);
        Ok(list)
    })
    .await;
    let list = match read {
        Ok(list) => list,
        Err(failure) => {
            tracing::warn!(?failure, %workspace, "couldn't read a change list");
            unreadable(shared, workspace, source, git.base)
        }
    };
    Ok(ReviewResponse::ChangesSubscribed { list })
}

/// `workspace`'s worker saw `batch` and worked out `stats`: puts the change
/// lists its followed sources have now, keeps the caches warm for what is
/// open.
pub(crate) fn observe(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    stats: Option<&Stats>,
    batch: &Batch,
) {
    {
        let mut sources = lock(&shared.review.changes.sources);
        match stats {
            Some(stats) => sources.all.insert(workspace, Arc::new(stats.clone())),
            None => sources.all.remove(&workspace),
        };
    }
    let followed: Vec<DiffSource> = shared
        .review
        .feeds
        .topics(workspace)
        .into_iter()
        .filter_map(|topic| match topic {
            Topic::Changes(_, source) => Some(source),
            Topic::ChildChanges(..)
            | Topic::ChildFiles(..)
            | Topic::Files(_)
            | Topic::Review(_)
            | Topic::Checks(_) => None,
        })
        .collect();
    {
        let mut sources = lock(&shared.review.changes.sources);
        if !followed.contains(&DiffSource::Uncommitted) {
            sources.uncommitted.remove(&workspace);
        }
        sources
            .last
            .retain(|(of, source), _| *of != workspace || followed.contains(source));
    }
    let moving: Vec<DiffSource> = followed
        .into_iter()
        .filter(|source| !matches!(source, DiffSource::Commit { .. }))
        .collect();
    if moving.is_empty() {
        return;
    }
    let (shared, batch) = (Arc::clone(shared), batch.clone());
    shared.tasks.clone().spawn(async move {
        for source in moving {
            let (put_by, batch) = (Arc::clone(&shared), batch.clone());
            let refreshed = blocking(&shared, workspace, move |repo, git, caches| {
                let files = files_now(
                    &put_by,
                    (repo, git, caches),
                    workspace,
                    source,
                    Some(&batch),
                )?;
                put(&put_by, workspace, source, Arc::new(files));
                Ok(())
            })
            .await;
            if let Err(failure) = refreshed {
                tracing::warn!(?failure, %workspace, "couldn't read a change list");
                let base = workspaces::git(&shared, workspace)
                    .ok()
                    .and_then(|git| git.base);
                let list = unreadable(&shared, workspace, source, base);
                shared.review.feeds.put(
                    Topic::Changes(workspace, source),
                    ReviewUpdate::Changes { list },
                );
            }
        }
    });
}

/// `path` in the worktree as it is now, converted as git would; `None`
/// when it isn't there or isn't text. Kept in the text cache.
pub(crate) async fn worktree_text(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    path: &RepoPath,
) -> Result<Option<Text>, Failure> {
    let path = path.clone();
    blocking(shared, workspace, move |repo, _, caches| {
        Ok(Reader::new(repo)?
            .worktree(path.as_str())?
            .and_then(|side| held(caches, &side)))
    })
    .await
}

/// `path` in the All changes source's base (the old side a comment on a
/// removed line anchors to); `None` when the base hasn't it.
pub(crate) async fn base_text(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    path: &RepoPath,
) -> Result<Option<Text>, Failure> {
    let path = path.clone();
    blocking(shared, workspace, move |repo, git, caches| {
        let base = old_base(repo, git, DiffSource::AllChanges)?.ok_or_else(read_failed)?;
        let Some((id, at)) = lists::blob_at(repo, base, path.as_str())? else {
            return Ok(None);
        };
        Ok(held(caches, &Reader::new(repo)?.blob(id, &at)?))
    })
    .await
}

/// `side` kept in the text cache, as a [`Text`] unless it is binary.
fn held(caches: &Caches, side: &Side) -> Option<Text> {
    let known = caches.put_text(side);
    Some(Text {
        hash: side.hash,
        text: known.text.clone()?,
    })
}

/// The map from the text `old` to the text `new`, if both are known: what
/// relocates a comment across an edit.
pub(crate) async fn line_map(
    shared: &Arc<Shared>,
    old: ContentHash,
    new: ContentHash,
) -> Option<LineMap> {
    let changes = &shared.review.changes;
    let _slot = Arc::clone(&changes.slots).acquire_owned().await;
    let caches = Arc::clone(&changes.caches);
    spawn_blocking(move || engine::line_map(&caches, old, new))
        .await
        .ok()
        .flatten()
}

/// `source`'s change list as it is now: phase 12's `stat: true` read.
pub(crate) async fn change_list(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
) -> Result<ChangeList, Failure> {
    Ok(listed(shared, workspace, source).await?.1)
}

/// One file's patch text, cut at a hunk boundary to fit `budget`
/// characters: phase 12's `filePath` read, and "Attach diff to chat".
pub(crate) async fn file_patch(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
    path: &RepoPath,
    budget: usize,
) -> Result<FilePatch, Failure> {
    let known = known_files(shared, workspace, source);
    let path = path.clone();
    blocking(shared, workspace, move |repo, git, caches| {
        let listed = known
            .as_ref()
            .and_then(|files| files.find(&path))
            .map(|(file, _)| file);
        let base = old_base(repo, git, source)?;
        let resolved = resolve(repo, caches, (source, base), &path, listed)?;
        engine::file_patch(repo, &resolved, budget)
    })
    .await
}

/// Every changed file's patch text, cut on whole files to fit `budget`
/// characters: phase 12's full read. The first file that doesn't fit, and
/// every one after it, is left out.
pub(crate) async fn patch(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: DiffSource,
    budget: usize,
) -> Result<PatchText, Failure> {
    let files = source_files(shared, workspace, source).await?;
    blocking(shared, workspace, move |repo, git, caches| {
        let base = old_base(repo, git, source)?;
        let mut whole = WholeFiles::new(budget);
        for (file, _) in &files.files {
            whole.offer(&file.path, || {
                let resolved = resolve(repo, caches, (source, base), &file.path, Some(file))?;
                Ok(engine::file_patch(repo, &resolved, usize::MAX)?.text)
            })?;
        }
        Ok(whole.patch)
    })
    .await
}

/// A patch cut on whole files: each file's text is added while it fits,
/// and the first that doesn't, with every one after it, is left out.
#[derive(Debug)]
struct WholeFiles {
    budget: usize,
    used: usize,
    patch: PatchText,
}

impl WholeFiles {
    const fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            patch: PatchText {
                text: String::new(),
                omitted: Vec::new(),
            },
        }
    }

    /// Adds `path`'s patch, which `text` writes, if it still fits.
    fn offer(
        &mut self,
        path: &RepoPath,
        text: impl FnOnce() -> Result<String, Fault>,
    ) -> Result<(), Fault> {
        if self.patch.omitted.is_empty() {
            let text = text()?;
            let chars = text.chars().count();
            if self.used + chars <= self.budget {
                self.used += chars;
                self.patch.text.push_str(&text);
                return Ok(());
            }
        }
        self.patch.omitted.push(path.clone());
        Ok(())
    }
}

/// The Workspace's conflicts, in progress and against the base.
pub(crate) async fn conflicts(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<ConflictList, Failure> {
    let (operation, in_progress, heads) = blocking(shared, workspace, |repo, git, _| {
        Ok((
            lists::operation(repo),
            lists::conflicted(repo)?.into_iter().collect(),
            conflicts::heads(repo, git)?,
        ))
    })
    .await?;
    let git = workspaces::git(shared, workspace)?;
    let against_base = match heads {
        None => Vec::new(),
        Some(heads) => {
            let cached = lock(&shared.review.changes.sources)
                .against
                .get(&workspace)
                .filter(|(key, _)| *key == heads)
                .map(|(_, paths)| paths.clone());
            if let Some(paths) = cached {
                paths
            } else {
                let paths = conflicts::against_base(&shared.config, &git, heads).await?;
                lock(&shared.review.changes.sources)
                    .against
                    .insert(workspace, (heads, paths.clone()));
                paths
            }
        }
    };
    Ok(ConflictList {
        operation,
        in_progress,
        against_base,
        base: git.base,
    })
}

/// How many files of `workspace` have uncommitted changes, read through
/// `shared`: the Checks tab's git status.
///
/// It diffs every one of them, on each change of the worktree, and keeps
/// nothing. In the Workspace's turn, a file's diff opened meanwhile would
/// wait for all of them, so counts take turns among themselves alone.
///
/// # Errors
///
/// An unknown Workspace, or a worktree git can't read.
pub(crate) async fn uncommitted(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<u32, Failure> {
    let git = workspaces::git(shared, workspace)?;
    let _turn = turn_of(&shared.review.changes.counts, workspace)
        .acquire_owned()
        .await;
    out_of_turn(shared, workspace, git, |_, git, _| {
        Ok(count(&Stats::uncommitted(git)?.changed()))
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::pin::pin;

    use ensemblr_core::RepoPath;
    use tokio::time::timeout;

    use super::{WholeFiles, turn_of};
    use crate::PATIENCE;
    use crate::review::forge::fixture::World;

    #[tokio::test]
    async fn counting_uncommitted_files_holds_up_no_other_read_of_the_workspace() {
        let world = World::new().await;
        std::fs::write(world.worktree.join("new.txt"), "new\n").unwrap();
        let turn = world.shared.review.changes.turn(world.workspace);
        let _held = turn.acquire().await.unwrap();

        let counted = timeout(PATIENCE, super::uncommitted(&world.shared, world.workspace)).await;

        assert_eq!(counted.expect("it waited for the turn").unwrap(), 1);
    }

    #[tokio::test]
    async fn a_count_of_uncommitted_files_waits_for_the_one_under_way() {
        let world = World::new().await;
        let turn = turn_of(&world.shared.review.changes.counts, world.workspace);
        let under_way = turn.acquire().await.unwrap();
        let mut next = pin!(super::uncommitted(&world.shared, world.workspace));

        assert!(futures_util::poll!(next.as_mut()).is_pending());
        std::fs::write(world.worktree.join("new.txt"), "new\n").unwrap();
        drop(under_way);

        let counted = timeout(PATIENCE, next).await;
        assert_eq!(counted.expect("its turn never came").unwrap(), 1);
    }

    #[test]
    fn a_patch_is_cut_on_whole_files_and_names_the_ones_left_out() {
        let path = |text: &str| RepoPath::parse(text).unwrap();
        let mut whole = WholeFiles::new(10);

        for (name, text) in [("a", "abc"), ("b", "defghijk"), ("c", "x")] {
            whole.offer(&path(name), || Ok(text.to_owned())).unwrap();
        }

        assert_eq!(whole.patch.text, "abc");
        assert_eq!(whole.patch.omitted, [path("b"), path("c")]);
    }
}
