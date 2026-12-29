//! The repositories of this daemon's Projects whose issues the Issues view
//! reads (ADR 0314): each resolved as Issue pickup resolves it
//! ([`source::reading`]), one per host and path, with every Project that reads
//! it. It is the only authority for a request about an issue: a page that is on
//! none of them is refused.

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo, GITHUB_HOST, parse_issue_url};
use ensemblr_core::integrations::{ContainerId, IssueContainer, IssueSource, TrackerKey};
use ensemblr_protocol::{ForgeRepository, PickupNotice, SourceProblem, TrackerSource};
use tokio::task::JoinSet;

use crate::integrations::trackers::source;
use crate::settings;
use crate::shared::Shared;

/// One repository whose issues are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Repository {
    /// Where its issues are: a fork's upstream stands in when settings say so.
    pub(crate) repo: ForgeRepo,
    /// Every Project that reads it, by id; never empty.
    pub(crate) projects: Vec<ProjectId>,
}

impl Repository {
    /// Its container id: `host/path` in lowercase, one on every Machine.
    pub(crate) fn id(&self) -> ContainerId {
        self.repo.host_path().to_ascii_lowercase()
    }

    /// The container of its rows.
    pub(crate) fn container(&self) -> IssueContainer {
        let path = &self.repo.path;
        IssueContainer {
            id: self.id(),
            key: path.clone(),
            name: path
                .rsplit_once('/')
                .map_or(path.as_str(), |(_, name)| name)
                .to_owned(),
        }
    }

    /// The repository as a list names it.
    pub(crate) fn listed(&self) -> ForgeRepository {
        ForgeRepository {
            forge: self.repo.forge,
            container: self.container(),
        }
    }
}

/// The repositories, and the Projects whose repository couldn't be named.
#[derive(Debug, Default)]
pub(crate) struct Index {
    repositories: Vec<Repository>,
    unread: Vec<(TrackerSource, SourceProblem)>,
}

impl Index {
    /// Groups what each Project reads by host and path, which mind no case.
    ///
    /// # Arguments
    ///
    /// * `found` - each Project with the repository it reads.
    /// * `unread` - the sources of the Projects whose repository couldn't be
    ///   named, and why.
    ///
    /// # Returns
    ///
    /// The index, its repositories by container id.
    pub(crate) fn new(
        found: impl IntoIterator<Item = (ProjectId, ForgeRepo)>,
        unread: Vec<(TrackerSource, SourceProblem)>,
    ) -> Self {
        let mut found: Vec<_> = found.into_iter().collect();
        found.sort_by_key(|(project, _)| *project);
        let mut grouped: BTreeMap<ContainerId, Repository> = BTreeMap::new();
        for (project, repo) in found {
            grouped
                .entry(repo.host_path().to_ascii_lowercase())
                .or_insert_with(|| Repository {
                    repo,
                    projects: Vec::new(),
                })
                .projects
                .push(project);
        }
        Self {
            repositories: grouped.into_values().collect(),
            unread,
        }
    }

    /// Every repository, one each.
    pub(crate) fn repositories(&self) -> &[Repository] {
        &self.repositories
    }

    /// The sources that couldn't be named, for a list's banners.
    pub(crate) fn unread(&self) -> &[(TrackerSource, SourceProblem)] {
        &self.unread
    }

    /// The repository whose container id is `id`, in any case.
    pub(crate) fn repository(&self, id: &str) -> Option<&Repository> {
        self.repositories
            .iter()
            .find(|repository| repository.id().eq_ignore_ascii_case(id))
    }

    /// The Projects that hold the repository of the GitHub or GitLab issue
    /// `key`; none for any other key.
    pub(crate) fn takers(&self, key: &TrackerKey) -> &[ProjectId] {
        let (forge, id) = match key {
            TrackerKey::Github { repo, .. } => (Forge::Github, format!("{GITHUB_HOST}/{repo}")),
            TrackerKey::Gitlab { repo, .. } => (Forge::Gitlab, repo.clone()),
            TrackerKey::Linear { .. } | TrackerKey::Kaneo { .. } => return &[],
        };
        self.repository(&id)
            .filter(|repository| repository.repo.forge == forge)
            .map_or(&[], |repository| &repository.projects)
    }

    /// The repository and number of the issue whose page is `url`, when it is
    /// on one of these repositories.
    ///
    /// # Remarks
    ///
    /// The whole address has to be the page as the repository writes it, so
    /// another scheme or authority, a port, a query, a fragment, an escaped or
    /// extra path segment and a number with a sign or a leading zero are all
    /// refused. Case alone doesn't count. GitLab's `work_items` and older
    /// `issues` forms are its issue's page too.
    pub(crate) fn issue(&self, url: &str) -> Option<(&Repository, u64)> {
        let link = parse_issue_url(url)?;
        let repository = self.repository(&format!("{}/{}", link.host, link.path))?;
        let markers: &[&str] = match repository.repo.forge {
            Forge::Github => &["issues"],
            Forge::Gitlab => &["-/issues", "-/work_items", "issues"],
        };
        let (page, number) = (&repository.repo.web_url, link.number);
        markers
            .iter()
            .any(|marker| url.eq_ignore_ascii_case(&format!("{page}/{marker}/{number}")))
            .then_some((repository, number))
    }
}

/// Reads every Project's remote and settings and returns the [`Index`] of them
/// all.
///
/// # Remarks
///
/// It runs git, `gh` for a remote only `gh` can name, and `glab` for a GitLab
/// Project that shows its upstream's issues, so it is not for a path that must
/// not wait. A Project with no forge is left out in silence.
pub(crate) async fn read(shared: &Arc<Shared>) -> Index {
    let projects: Vec<_> = shared
        .state
        .records()
        .projects
        .iter()
        .map(|(project, entry)| (*project, entry.place.path.clone()))
        .collect();
    let mut reads = JoinSet::new();
    for (project, root) in projects {
        let shared = Arc::clone(shared);
        reads.spawn(async move {
            let committed = settings::read(&root).settings;
            let reading = source::reading(&shared, project, &root, &committed).await;
            (
                project,
                reading.map(|read| read.map(|read| read.repository())),
            )
        });
    }
    let (mut found, mut unread) = (Vec::new(), Vec::new());
    while let Some(read) = reads.join_next().await {
        match read {
            Ok((project, Ok(Some(repo)))) => found.push((project, repo)),
            Ok((project, Err(PickupNotice::Unread { tracker, problem }))) => {
                unread.extend(unnamed(project, tracker).map(|source| (source, problem)));
            }
            Ok((_, Ok(None) | Err(_))) => {}
            Err(error) => tracing::error!(%error, "reading a Project's forge failed"),
        }
    }
    Index::new(found, unread)
}

/// The Backlog's name for `project`'s source on `tracker` before its
/// repository is known; `None` for a tracker that is no forge.
fn unnamed(project: ProjectId, tracker: IssueSource) -> Option<TrackerSource> {
    match tracker {
        IssueSource::Github => Some(TrackerSource::Github {
            project,
            repo: None,
        }),
        IssueSource::Gitlab => Some(TrackerSource::Gitlab {
            project,
            repo: None,
        }),
        IssueSource::Linear | IssueSource::Kaneo => None,
    }
}

#[cfg(test)]
mod tests;
