//! Which repository a Project's issue pickup reads, the one Settings lists the
//! ready labels of (ADR 0275): the configured remote's, or the upstream's when
//! the settings say so.

use std::path::Path;

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting, GITHUB_HOST};
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::layers;
use ensemblr_core::settings::RepoSettings;
use ensemblr_protocol::{Failure, SourceProblem};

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

/// Why no repository could be named, which says nothing about whether the
/// Project has one.
pub(crate) struct Unnamed {
    /// The forge the settings name, else GitHub, whose CLI is asked.
    pub(super) tracker: IssueSource,
    /// What failed.
    pub(crate) failure: Failure,
}

impl Unnamed {
    /// `failure` under the `git.forge` setting `setting`.
    fn new(setting: ForgeSetting, failure: Failure) -> Self {
        let tracker = if setting == ForgeSetting::Gitlab {
            IssueSource::Gitlab
        } else {
            IssueSource::Github
        };
        Self { tracker, failure }
    }

    /// The failure as a run's notice says it.
    pub(super) const fn problem(&self) -> SourceProblem {
        match (&self.failure, self.tracker) {
            (Failure::GhUnavailable, _) => SourceProblem::GhMissing,
            (_, IssueSource::Gitlab) => SourceProblem::GlabFailed,
            _ => SourceProblem::GhFailed,
        }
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
/// `None` when the forge is turned off or the Project is on none.
///
/// # Errors
///
/// [`Unnamed`] when the remotes or `gh` couldn't be read.
pub(crate) async fn source(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
) -> Result<Option<ForgeSource>, Unnamed> {
    let data = settings::layer_data(shared, project, committed.clone())
        .map_err(|failure| Unnamed::new(ForgeSetting::Auto, failure))?;
    let layers = data.layers();
    let setting = layers::forge(&layers).0;
    if setting == ForgeSetting::None {
        return Ok(None);
    }
    let upstream = show_upstream(&layers);
    let own = named(shared, root, &layers::remote(&layers), setting).await?;
    let on_gitlab = own.as_ref().is_some_and(|repo| repo.forge == Forge::Gitlab);
    let replaced = if upstream && !on_gitlab {
        upstream_on_github(shared, root, setting, own.is_some()).await?
    } else {
        None
    };
    Ok(replaced
        .or(own)
        .map(|repo| ForgeSource { repo, upstream }))
}

/// The repository the remote `name` of the checkout at `root` is on.
///
/// # Errors
///
/// [`Unnamed`] when the remote or `gh` couldn't be read.
async fn named(
    shared: &Shared,
    root: &Path,
    name: &str,
    setting: ForgeSetting,
) -> Result<Option<ForgeRepo>, Unnamed> {
    let read = async {
        let remote = Remote::read(shared, root, name, setting).await?;
        own_repository(shared, root, &remote).await
    };
    read.await
        .map_err(|failure| Unnamed::new(setting, failure))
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
    let upstream = named(shared, root, "upstream", setting).await?;
    if let Some(repo) = upstream.filter(|repo| repo.forge == Forge::Github) {
        return Ok(Some(repo));
    }
    match set_default(shared, root).await {
        Ok(chosen) => {
            Ok(chosen.map(|path| ForgeRepo::new(Forge::Github, GITHUB_HOST, &path)))
        }
        Err(failure) if on_github => Err(Unnamed::new(setting, failure)),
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
