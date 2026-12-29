//! The repositories of this daemon's Projects whose issues the Issues view
//! reads (ADR 0314): each named as Issue pickup names it, one per host and
//! path, with every Project that reads it. It is the only authority for a
//! request about an issue: a page that is on none of them is refused.
//!
//! A renamed repository answers with pages under its new name. Each one a
//! forge gave is kept as an alias of the repository that was asked, until
//! another Project's repository has that name.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

use ensemblr_core::ProjectId;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting, GITHUB_HOST, parse_issue_url};
use ensemblr_core::integrations::{ContainerId, IssueContainer, TrackerKey};
use ensemblr_core::layers;
use ensemblr_protocol::ForgeRepository;

use crate::integrations::trackers::show_upstream;
use crate::settings;
use crate::shared::Shared;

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

/// The repositories.
#[derive(Debug, Default, Clone)]
pub(crate) struct Index {
    repositories: Vec<Repository>,
    aliases: Aliases,
}

impl Index {
    /// Groups what each Project reads by host and path, which mind no case.
    ///
    /// # Arguments
    ///
    /// * `found` - each Project with the repository it reads.
    ///
    /// # Returns
    ///
    /// The index, its repositories by container id.
    pub(crate) fn new(found: impl IntoIterator<Item = (ProjectId, ForgeRepo)>) -> Self {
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

/// The address up to the issue of `url`, the page a forge gave for issue
/// `number` of `repository`, in lowercase; `None` when `url` is no such page.
/// It is the repository's own address unless the repository goes by another
/// name.
pub(super) fn repository_page(repository: &Repository, url: &str, number: u64) -> Option<String> {
    let url = url.to_ascii_lowercase();
    let page = markers(repository.repo.forge)
        .iter()
        .find_map(|marker| url.strip_suffix(&format!("/{marker}/{number}")))?;
    let web = page.starts_with("https://") || page.starts_with("http://");
    web.then(|| page.to_owned())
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

/// What decides a Project's repository: when any of it changes, the repository
/// is named again.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Mark {
    pub(super) project: ProjectId,
    pub(super) root: PathBuf,
    remote: String,
    pub(super) forge: ForgeSetting,
    upstream: bool,
    /// When git's config, which holds the remotes, was written, and its size.
    git: Option<(SystemTime, u64)>,
}

#[cfg(test)]
impl Mark {
    /// A mark of `project` under the remote named `remote`.
    pub(super) fn of(project: ProjectId, remote: &str) -> Self {
        Self {
            project,
            root: PathBuf::new(),
            remote: remote.to_owned(),
            forge: ForgeSetting::Auto,
            upstream: false,
            git: None,
        }
    }
}

/// Every Project's [`Mark`], by id.
pub(super) fn marks(shared: &Shared) -> Vec<Mark> {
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

#[cfg(test)]
mod tests;
