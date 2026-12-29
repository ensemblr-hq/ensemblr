//! The repositories of this daemon's Projects whose issues the Issues view
//! reads (ADR 0314): each resolved as Issue pickup resolves it
//! ([`source::reading`]), one per host and path, with every Project that reads
//! it. It is the only authority for a request about an issue: a page that is on
//! none of them is refused.
//!
//! A renamed repository answers with pages under its new name. Each one a
//! forge gave is kept as an alias of the repository that was asked, until
//! another Project's repository has that name.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting, GITHUB_HOST, parse_issue_url};
use ensemblr_core::integrations::{ContainerId, IssueContainer, IssueSource, TrackerKey};
use ensemblr_core::layers;
use ensemblr_protocol::{ForgeRepository, PickupNotice, SourceProblem, TrackerSource};
use tokio::task::JoinSet;

use crate::integrations::trackers::{now_ms, show_upstream, source};
use crate::settings;
use crate::shared::Shared;
use crate::state::lock;

use super::list::STALE_MS;

/// Pages a forge gave that aren't the repository's own, as lowercase
/// `https://host/path`, each with the container id of the repository asked.
pub(crate) type Aliases = BTreeMap<String, ContainerId>;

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

    /// The repository as a list names it, its rows read as `viewer`.
    pub(crate) fn listed(&self, viewer: Option<String>) -> ForgeRepository {
        ForgeRepository {
            forge: self.repo.forge,
            container: self.container(),
            viewer,
        }
    }
}

/// The repositories, and the Projects whose repository couldn't be named.
#[derive(Debug, Default, Clone)]
pub(crate) struct Index {
    repositories: Vec<Repository>,
    unread: Vec<(TrackerSource, SourceProblem)>,
    aliases: Aliases,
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
        for (project, repo) in found.into_iter().filter(|(_, repo)| safe(repo)) {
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
            aliases: Aliases::new(),
        }
    }

    /// The same, answering to `aliases` too.
    pub(crate) fn with_aliases(mut self, aliases: &Aliases) -> Self {
        self.aliases.clone_from(aliases);
        self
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
            .or_else(|| {
                let page = format!("https://{}", id.to_ascii_lowercase());
                self.repository(self.aliases.get(&page)?)
            })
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
        let number = link.number;
        let id = format!("{}/{}", link.host, link.path);
        if let Some(repository) = self.repository(&id) {
            return is_page(url, repository, &repository.repo.web_url, number)
                .then_some((repository, number));
        }
        self.aliases.iter().find_map(|(page, id)| {
            let repository = self.repository(id)?;
            is_page(url, repository, page, number).then_some((repository, number))
        })
    }
}

/// Whether `url` is, but for case, the page of issue `number` of `repository`
/// under the repository address `page`.
fn is_page(url: &str, repository: &Repository, page: &str, number: u64) -> bool {
    markers(repository.repo.forge)
        .iter()
        .any(|marker| url.eq_ignore_ascii_case(&format!("{page}/{marker}/{number}")))
}

/// What stands between a repository's address and an issue's number.
const fn markers(forge: Forge) -> &'static [&'static str] {
    match forge {
        Forge::Github => &["issues"],
        Forge::Gitlab => &["-/issues", "-/work_items", "issues"],
    }
}

/// The alias `url`, the page a forge gave for issue `number` of `repository`,
/// stands for: its address up to the issue, when that isn't the repository's
/// own.
pub(super) fn alias_of(repository: &Repository, url: &str, number: u64) -> Option<String> {
    let url = url.to_ascii_lowercase();
    let page = markers(repository.repo.forge)
        .iter()
        .find_map(|marker| url.strip_suffix(&format!("/{marker}/{number}")))?;
    let own = page.eq_ignore_ascii_case(&repository.repo.web_url);
    let web = page.starts_with("https://") || page.starts_with("http://");
    (web && !own).then(|| page.to_owned())
}

/// Whether `repo`'s path can go into a request as it is: plain segments, and
/// on GitHub an owner and a name. A GitHub repository off github.com is not
/// read: GitHub Enterprise isn't supported, and its issues must never be
/// looked for on github.com.
fn safe(repo: &ForgeRepo) -> bool {
    let segments: Vec<&str> = repo.path.split('/').collect();
    let plain = segments.iter().all(|segment| {
        !matches!(*segment, "" | "." | "..")
            && segment
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
    });
    let counted = match repo.forge {
        Forge::Github => repo.host == GITHUB_HOST && segments.len() == 2,
        Forge::Gitlab => segments.len() >= 2,
    };
    plain && counted
}

/// `text` as a path segment or a query value.
pub(super) fn encoded(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

/// The checkout the CLI runs in for `repository`: its first Project's.
pub(super) fn checkout(shared: &Shared, repository: &Repository) -> Option<PathBuf> {
    let records = shared.state.records();
    let entry = records.projects.get(repository.projects.first()?)?;
    Some(entry.place.path.clone())
}

/// What decides a Project's repository: when any of it changes, the kept
/// index is read again.
#[derive(Debug, PartialEq)]
struct Mark {
    project: ProjectId,
    root: PathBuf,
    remote: String,
    forge: ForgeSetting,
    upstream: bool,
    /// When git's config, which holds the remotes, was written, and its size.
    git: Option<(SystemTime, u64)>,
}

/// The index as it was last read.
#[derive(Debug)]
pub(super) struct Kept {
    index: Index,
    marks: Vec<Mark>,
    read_at: i64,
}

/// Every Project's [`Mark`], by id.
fn marks(shared: &Shared) -> Vec<Mark> {
    let mut projects: Vec<_> = shared
        .state
        .records()
        .projects
        .iter()
        .map(|(project, entry)| (*project, entry.place.path.clone()))
        .collect();
    projects.sort();
    projects
        .into_iter()
        .filter_map(|(project, root)| {
            let committed = settings::read(&root).settings;
            let data = settings::layer_data(shared, project, committed).ok()?;
            let layers = data.layers();
            let git = std::fs::metadata(root.join(".git/config"))
                .ok()
                .and_then(|file| Some((file.modified().ok()?, file.len())));
            Some(Mark {
                project,
                remote: layers::remote(&layers),
                forge: layers::forge(&layers).0,
                upstream: show_upstream(&layers),
                root,
                git,
            })
        })
        .collect()
}

/// The index, read again when `force` says so, a Project or a setting that
/// names its repository changed, or it is five minutes old.
pub(super) async fn current(shared: &Arc<Shared>, force: bool) -> Index {
    let state = &shared.integrations.forge_issues;
    let mut kept = state.index.lock().await;
    let marks = marks(shared);
    let fresh = kept
        .as_ref()
        .filter(|kept| !force && kept.marks == marks && now_ms() - kept.read_at <= STALE_MS)
        .map(|kept| kept.index.clone());
    let index = if let Some(index) = fresh {
        index
    } else {
        let index = read(shared).await;
        *kept = Some(Kept {
            index: index.clone(),
            marks,
            read_at: now_ms(),
        });
        index
    };
    index.with_aliases(&lock(&state.aliases))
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
    let aliases = lock(&shared.integrations.forge_issues.aliases).clone();
    Index::new(found, unread).with_aliases(&aliases)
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
