//! Which repository a Project's issue pickup reads, the one Settings lists the
//! ready labels of (ADR 0275): the configured remote's, or the upstream's when
//! the settings say so.

use std::path::Path;

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting, GITHUB_HOST};
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::layers;
use ensemblr_core::settings::RepoSettings;
use ensemblr_protocol::{Failure, PickupNotice, SourceProblem};

use super::github::{set_default, show_upstream};
use super::{gitlab, refusal};
use crate::forge::{Remote, own_repository};
use crate::settings;
use crate::shared::Shared;

/// A Project's repository on its forge, as its issues are read.
pub(crate) struct ForgeSource {
    /// The repository. On GitHub upstream's already stands in for it.
    pub(crate) repo: ForgeRepo,
    /// On GitLab, whether the project it was forked from stands in for it, if
    /// it was; GitLab itself says which that is.
    pub(crate) upstream: bool,
}

/// What a pickup reads of a Project's forge. It is worked out once a run, so
/// that what is compared with the approval is what is searched (ADR 0280).
pub(crate) struct Reading {
    /// The repository. On GitHub upstream's already stands in for it.
    pub(super) repo: ForgeRepo,
    /// On GitLab with upstream on, the project whose issues are read: the one
    /// it was forked from, if it was.
    pub(super) parent: Option<gitlab::Project>,
}

impl Reading {
    /// The repository whose issues are read, a GitLab fork's parent in the
    /// fork's place.
    pub(crate) fn repository(&self) -> ForgeRepo {
        self.parent.as_ref().map_or_else(
            || self.repo.clone(),
            |parent| {
                ForgeRepo::new(
                    self.repo.forge,
                    &self.repo.host,
                    &parent.path_with_namespace,
                )
            },
        )
    }

    /// The repository as the user is shown it and approves it: `host/path`.
    pub(crate) fn name(&self) -> String {
        let parent = self.parent.as_ref();
        let path = parent.map_or(&self.repo.path, |parent| &parent.path_with_namespace);
        format!("{}/{path}", self.repo.host)
    }
}

/// The repository a pickup of `project` reads, by [`source`] with the verified
/// settings `committed`; `None` when it reads none. GitLab is asked for the
/// upstream of a fork, to name it by its path.
///
/// # Errors
///
/// The notice of a run that can't tell which repository it is.
pub(crate) async fn reading(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
) -> Result<Option<Reading>, PickupNotice> {
    let asked = source(shared, project, root, committed)
        .await
        .map_err(|unnamed| unnamed.notice())?;
    let Some(ForgeSource { repo, upstream }) = asked else {
        return Ok(None);
    };
    let parent = if upstream && repo.forge == Forge::Gitlab {
        let read = gitlab::source_project(shared, &repo, true).await;
        let unread = |problem| PickupNotice::Unread {
            tracker: IssueSource::Gitlab,
            problem,
        };
        Some(read.map_err(unread)?)
    } else {
        None
    };
    Ok(Some(Reading { repo, parent }))
}

/// Why no repository could be named for a remote that has a host, which says
/// nothing about whether the Project has one.
pub(crate) struct Unnamed {
    /// The forge the settings or the remote name; `None` when nothing does.
    tracker: Option<IssueSource>,
    /// What failed; `None` when the lookup answered that it knows no forge.
    pub(crate) failure: Option<Failure>,
}

impl Unnamed {
    /// `failure` under the `git.forge` setting `setting`.
    const fn new(setting: ForgeSetting, failure: Option<Failure>) -> Self {
        let tracker = match setting {
            ForgeSetting::Github => Some(IssueSource::Github),
            ForgeSetting::Gitlab => Some(IssueSource::Gitlab),
            ForgeSetting::Auto | ForgeSetting::None => None,
        };
        Self { tracker, failure }
    }

    /// The notice a run records for it.
    pub(super) const fn notice(&self) -> PickupNotice {
        let Some(tracker) = self.tracker else {
            return PickupNotice::ForgeUnknown;
        };
        let problem = match (&self.failure, tracker) {
            (Some(Failure::GhUnavailable), _) => SourceProblem::GhMissing,
            (_, IssueSource::Gitlab) => SourceProblem::GlabFailed,
            _ => SourceProblem::GhFailed,
        };
        PickupNotice::Unread { tracker, problem }
    }
}

/// The repository `project`'s issues are read from. A remote is identified as
/// for any forge call (ADR 0272), an SSH alias included.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `root` - its checkout.
/// * `committed` - the committed settings that name the forge, the remote and
///   whether upstream's issues count: the verified ones for pickup.
///
/// # Returns
///
/// `None` when the forge is turned off or the remote has no host.
///
/// # Errors
///
/// [`Unnamed`] when the remotes or `gh` couldn't be read, or neither names the
/// forge the remote's host is.
pub(crate) async fn source(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
) -> Result<Option<ForgeSource>, Unnamed> {
    let data = settings::layer_data(shared, project, committed.clone())
        .map_err(|failure| Unnamed::new(ForgeSetting::Auto, Some(failure)))?;
    let layers = data.layers();
    let setting = layers::forge(&layers).0;
    if setting == ForgeSetting::None {
        return Ok(None);
    }
    let upstream = show_upstream(&layers);
    let (remote, own) = named(shared, root, &layers::remote(&layers), setting)
        .await
        .map_err(|failure| Unnamed::new(setting, Some(failure)))?;
    let on_gitlab = own.as_ref().is_some_and(|repo| repo.forge == Forge::Gitlab);
    let replaced = if upstream && !on_gitlab {
        upstream_on_github(shared, root, setting, own.is_some()).await?
    } else {
        None
    };
    match replaced.or(own) {
        Some(repo) => Ok(Some(ForgeSource { repo, upstream })),
        None if remote.is_nowhere() => Ok(None),
        None => Err(Unnamed::new(setting, None)),
    }
}

/// The remote `name` of the checkout at `root`, and the repository it is on.
///
/// # Errors
///
/// What reading the remote or asking `gh` failed with.
async fn named(
    shared: &Shared,
    root: &Path,
    name: &str,
    setting: ForgeSetting,
) -> Result<(Remote, Option<ForgeRepo>), Failure> {
    let remote = Remote::read(shared, root, name, setting).await?;
    let repo = own_repository(shared, root, &remote).await?;
    Ok((remote, repo))
}

/// The GitHub repository the remote `upstream` is on, else the one
/// `gh repo set-default` was told. `gh` fails in a checkout with no remote on
/// GitHub, so its failure counts only for one that is `on_github`.
///
/// # Errors
///
/// [`Unnamed`] when the remote or `gh` couldn't be read.
async fn upstream_on_github(
    shared: &Shared,
    root: &Path,
    setting: ForgeSetting,
    on_github: bool,
) -> Result<Option<ForgeRepo>, Unnamed> {
    let known = if on_github {
        ForgeSetting::Github
    } else {
        setting
    };
    let unread = |failure| Unnamed::new(known, Some(failure));
    let (_, upstream) = named(shared, root, "upstream", setting)
        .await
        .map_err(unread)?;
    if let Some(repo) = upstream.filter(|repo| repo.forge == Forge::Github) {
        return Ok(Some(repo));
    }
    match set_default(shared, root).await {
        Ok(chosen) => Ok(chosen.map(|path| ForgeRepo::new(Forge::Github, GITHUB_HOST, &path))),
        Err(failure) if on_github => Err(unread(failure)),
        Err(_) => Ok(None),
    }
}

impl ForgeSource {
    /// The id GitLab's API takes for the project the issues and labels are
    /// read from: the one it was forked from, with [`ForgeSource::upstream`].
    ///
    /// # Errors
    ///
    /// The [`Failure`] of the request that failed.
    pub(crate) async fn gitlab_id(&self, shared: &Shared) -> Result<String, Failure> {
        gitlab::source_id(shared, &self.repo, self.upstream)
            .await
            .map(|id| id.to_string())
            .map_err(refusal)
    }
}
