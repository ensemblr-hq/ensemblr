//! Another repository's pull or merge request: whether its code may run here,
//! and how its commits are fetched.

use std::path::Path;
use std::time::Duration;

use ensemblr_core::forge::Forge;
use ensemblr_core::review::CommitId;
use ensemblr_core::{ForkHead, ProjectId};
use ensemblr_protocol::{Failure, GitCommand};

use crate::git::cli;
use crate::shared::Shared;
use crate::workspaces::{base, sources};
use crate::{config::Config, gh};

/// How long the fetch of a request's head may take: its history may be new to
/// this clone.
const HEAD_FETCH_LIMIT: Duration = Duration::from_secs(60);

/// Refuses `pull`, whose head is in `fork`, unless its code may run here: the
/// repository is the signed-in user's own, or the parent of `project` (checked
/// out at `root`), or the user `accepted` exactly the head commit. A parent the
/// forge can't name counts as no parent, and on a host with no forge no
/// repository counts as the user's: there is no login to compare.
///
/// # Errors
///
/// `ForkAsks`.
pub(super) async fn admit(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    pull: &sources::Request,
    fork: &sources::Fork,
    accepted: Option<CommitId>,
) -> Result<ForkHead, Failure> {
    let head = || ForkHead {
        repository: fork.repository.clone(),
        commit: fork.commit,
    };
    if accepted == Some(fork.commit) {
        return Ok(head());
    }
    let namespace = fork
        .repository
        .as_deref()
        .and_then(|path| path.rsplit_once('/'))
        .filter(|(namespace, name)| !namespace.is_empty() && !name.is_empty());
    let repo = if namespace.is_some() {
        match crate::forge::resolve(shared, project) {
            Some(repo) => Some(repo),
            None => sources::own_repository(shared, project)
                .await
                .and_then(|key| {
                    let (host, path) = key.split_once('/')?;
                    Some(ensemblr_core::forge::ForgeRepo::new(
                        Forge::Github,
                        host,
                        path,
                    ))
                }),
        }
    } else {
        None
    };
    let login = match (namespace, repo) {
        (Some(_), Some(repo)) => match repo.forge {
            Forge::Github => gh::fresh_login(&shared.config, &repo.host).await,
            Forge::Gitlab => crate::glab::fresh_login(&shared.config, &repo.host).await,
        },
        _ => None,
    };
    let own = namespace
        .zip(login.as_deref())
        .is_some_and(|((namespace, _), login)| namespace.eq_ignore_ascii_case(login));
    if own || is_parent(shared, (root, project), fork).await {
        return Ok(head());
    }
    Err(Failure::ForkAsks {
        number: pull.number,
        repository: fork.repository.clone(),
        author: pull.author.clone(),
        commit: fork.commit,
    })
}

/// Whether `fork` is the repository `project`, checked out at `root`, was
/// forked from, as the forge says. A parent that can't be read is logged and
/// counts as no.
async fn is_parent(
    shared: &Shared,
    (root, project): (&Path, ProjectId),
    fork: &sources::Fork,
) -> bool {
    let Some(repository) = &fork.repository else {
        return false;
    };
    match parent_of(shared, root, project).await {
        Ok(parent) => parent.is_some_and(|parent| parent.eq_ignore_ascii_case(repository)),
        Err(failure) => {
            tracing::warn!(%failure, "couldn't read the Project's parent repository");
            false
        }
    }
}

/// The repository `project`'s own, checked out at `root`, was forked from, as
/// `owner/name`; `None` when it is no fork or its own isn't known.
///
/// # Errors
///
/// The forge CLI's failure.
async fn parent_of(
    shared: &Shared,
    root: &Path,
    project: ProjectId,
) -> Result<Option<String>, Failure> {
    if let Some(repo) = sources::gitlab_of(shared, project) {
        let found = sources::gitlab_project(shared, &repo, &sources::gitlab_key(&repo)).await?;
        return Ok(found
            .and_then(|found| found.forked_from_project)
            .map(|parent| parent.path_with_namespace));
    }
    match sources::own_repository(shared, project).await {
        Some(own) => gh::repo_parent(&shared.config, root, &own).await,
        None => Ok(None),
    }
}

/// Fetches the commit of `head`, request `number` of `forge`, through the
/// Project's `origin`, writing no ref, and returns it as `git worktree
/// add` takes it. Runs under the Project's git lock.
///
/// # Errors
///
/// `GitFailed` with `Fetch` when the remote can't be reached or no longer has
/// the commit.
pub(super) async fn fetch(
    config: &Config,
    root: &Path,
    (forge, number): (Forge, u64),
    head: &ForkHead,
) -> Result<String, Failure> {
    let reference = match forge {
        Forge::Github => format!("refs/pull/{number}/head"),
        Forge::Gitlab => format!("refs/merge-requests/{number}/head"),
    };
    let failed = Failure::GitFailed {
        command: GitCommand::Fetch,
        status: None,
    };
    if let Err(problem) = cli::fetch_unreferenced(
        config,
        root,
        ensemblr_core::layers::DEFAULT_REMOTE,
        &reference,
        HEAD_FETCH_LIMIT,
    )
    .await
    {
        tracing::warn!(?problem, %reference, "couldn't fetch the request's head");
        return Err(failed);
    }
    let commit = head.commit.to_string();
    if base::exists(root, &commit)? {
        Ok(commit)
    } else {
        Err(failed)
    }
}
