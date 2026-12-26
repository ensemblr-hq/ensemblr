//! A Project's GitHub source (plan §1.1): which repository it asks, the
//! unassigned open issues `gh issue list` gives for it, through
//! `review::run::gh_ran` and phase 10's gh semaphore, and what its failures
//! mean. `gh` speaks only English, so its error output is read for the few
//! cases that have a code of their own; nothing it printed reaches a code.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_core::automation::pickup::marks;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
use ensemblr_core::layers::{self, Layers};
use ensemblr_core::settings::RepoSettings;
use ensemblr_protocol::{Failure, GhCommand, SourceProblem};
use serde::{Deserialize, Serialize};

use super::ready::MOST;
use super::{changed, now_ms, single_flight, store};
use crate::projects::remote_github_repository;
use crate::review::run::gh_ran;
use crate::settings;
use crate::shared::Shared;
use crate::state::lock;

/// What `gh issue list` asks for.
const FIELDS: &str = "number,id,title,url,labels,updatedAt,author";

/// What it searches: unassigned, newest updated first, asked of GitHub so
/// the page limit counts only those (G10:54-57).
const SEARCH: &str = "no:assignee sort:updated-desc";

/// How many per repository (plan Q16).
const LIMIT: &str = "100";

/// What `gh` says of a repository whose Issues are turned off: no issues,
/// and no failure. gh's own `the '<owner>/<name>' repository has disabled
/// issues`; the fake `gh` prints the same.
const DISABLED: &str = "has disabled issues";

/// What `gh` says when it isn't signed in.
const NOT_SIGNED_IN: [&str; 4] = [
    "gh auth login",
    "not logged in",
    "bad credentials",
    "authentication required",
];

/// A GitHub issue as `gh issue list --json` gives it, and as it is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GhIssue {
    /// Its number.
    pub(crate) number: u64,
    /// Its forge's own id: GitHub's node id or GitLab's global id.
    #[serde(default)]
    pub(crate) id: Option<String>,
    /// Its title.
    pub(crate) title: String,
    /// Its page.
    pub(crate) url: String,
    /// Its labels' names.
    #[serde(default, deserialize_with = "label_names")]
    pub(crate) labels: Vec<String>,
    /// Who opened it.
    #[serde(default, deserialize_with = "login")]
    pub(crate) author: Option<String>,
    /// RFC 3339.
    pub(crate) updated_at: String,
}

/// `labels: [{name, …}]` as their names.
fn label_names<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    struct Label {
        name: String,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Labels {
        Gh(Vec<Label>),
        Kept(Vec<String>),
    }
    Ok(match Labels::deserialize(from)? {
        Labels::Gh(labels) => labels.into_iter().map(|label| label.name).collect(),
        Labels::Kept(names) => names,
    })
}

/// `author: {login}` as the login.
fn login<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    struct Author {
        login: String,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Who {
        Gh(Author),
        Kept(String),
    }
    Ok(Option::<Who>::deserialize(from)?.map(|who| match who {
        Who::Gh(author) => author.login,
        Who::Kept(login) => login,
    }))
}

/// What one ask of a Project's repository came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Fetched {
    /// It has no repository on GitHub.
    NoSource,
    /// The repository's issues; none when its Issues are off.
    Issues {
        /// `owner/name`.
        repo: String,
        /// The issues.
        issues: Vec<GhIssue>,
    },
    /// `gh` failed.
    Failed {
        /// `owner/name`.
        repo: String,
        /// How.
        problem: SourceProblem,
    },
}

/// Refreshes `project`'s GitHub source, one run at a time (a second joins
/// the one running), and tells the Backlog. Uses `shared`'s state and the checkout
/// at `root`; returns after publishing the refresh result.
pub(super) async fn refresh(shared: Arc<Shared>, project: ProjectId, root: PathBuf) {
    let trackers = &shared.integrations.trackers;
    let flight = trackers.flight(project);
    single_flight(&flight, async {
        lock(&trackers.refreshing).insert(project);
        changed(&shared);
        let fetched = fetch(&shared, project, &root).await;
        let now = now_ms();
        let repo = match fetched {
            Fetched::NoSource => {
                store::forget(&shared, project);
                None
            }
            Fetched::Issues { repo, issues } => {
                store::put_issues(&shared, project, &repo, &issues, now);
                Some(repo)
            }
            Fetched::Failed { repo, problem } => {
                store::put_failure(&shared, project, &problem, now);
                Some(repo)
            }
        };
        lock(&trackers.repos).insert(project, repo);
        lock(&trackers.refreshing).remove(&project);
    })
    .await;
}

/// Asks `gh` through `shared` for `project`'s issues at `root`, returning fetched rows or a failure.
async fn fetch(shared: &Shared, project: ProjectId, root: &Path) -> Fetched {
    let committed = settings::read(root).settings;
    let target = remote_forge(shared, project, root, &committed).await;
    if let Some(target) = &target {
        lock(&shared.integrations.trackers.forges).insert(project, target.forge);
    }
    if let Some(target) = target
        && target.forge == Forge::Gitlab
    {
        let upstream = settings::layer_data(shared, project, committed)
            .is_ok_and(|data| show_upstream(&data.layers()));
        return super::gitlab::fetch(shared, target, upstream).await;
    }
    let Some(repo) = repository(shared, project, root, &committed).await else {
        return Fetched::NoSource;
    };
    list(shared, root, repo).await
}

/// The forge repository the configured remote of the checkout at `root` is
/// on, `origin` unless a layer names another. It is what `project`'s Backlog
/// reads first: GitLab's issues come from it, and everything else is asked of
/// GitHub. `None` for a remote no forge holds.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `root` - its checkout.
/// * `committed` - the checkout's committed settings, to read the remote and
///   the forge from.
async fn remote_forge(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
) -> Option<ForgeRepo> {
    let data = settings::layer_data(shared, project, committed.clone()).ok();
    let (remote, setting) = data.as_ref().map_or_else(
        || ("origin".to_owned(), ForgeSetting::Auto),
        |data| {
            (
                layers::remote(&data.layers()),
                layers::forge(&data.layers()).0,
            )
        },
    );
    let read = crate::forge::Remote::read(shared, root, &remote, setting).await;
    read.ok()?.forge
}

/// Asks `gh` through `shared`, at `root`, for `repo`'s open, unassigned
/// issues.
async fn list(shared: &Shared, root: &Path, repo: String) -> Fetched {
    let args = [
        "issue", "list", "--repo", &repo, "--state", "open", "--search", SEARCH, "--limit", LIMIT,
        "--json", FIELDS,
    ];
    match issue_list(shared, root, &repo, &args).await {
        Ok(issues) => Fetched::Issues { repo, issues },
        Err(problem) => Fetched::Failed { repo, problem },
    }
}

/// The open issues of `repo` that carry the label `marker`, assigned or not,
/// the oldest update first, of the first [`MOST`] `gh` lists; and whether it
/// listed that many, so there may be more.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `root` - the Project's checkout, where `gh` runs.
/// * `repo` - the repository, as `gh --repo` takes it.
/// * `marker` - the ready marker.
///
/// # Errors
///
/// The [`SourceProblem`] `gh` failed with.
pub(super) async fn ready(
    shared: &Shared,
    root: &Path,
    repo: &str,
    marker: &str,
) -> Result<(Vec<GhIssue>, bool), SourceProblem> {
    let most = MOST.to_string();
    let args = [
        "issue",
        "list",
        "--repo",
        repo,
        "--state",
        "open",
        "--label",
        marker.trim(),
        "--search",
        "sort:updated-asc",
        "--limit",
        &most,
        "--json",
        FIELDS,
    ];
    let mut issues = issue_list(shared, root, repo, &args).await?;
    let cut = issues.len() >= MOST;
    issues.retain(|issue| issue.labels.iter().any(|label| marks(marker, label)));
    Ok((issues, cut))
}

/// Runs the `gh issue list` of `args` for `repo` at `root`, through the gh
/// semaphore. A repository whose Issues are off has none.
///
/// # Errors
///
/// The [`SourceProblem`] `gh` failed with.
async fn issue_list(
    shared: &Shared,
    root: &Path,
    repo: &str,
    args: &[&str],
) -> Result<Vec<GhIssue>, SourceProblem> {
    let permit = shared.review.forge.gh_permit().await;
    let output = gh_ran(&shared.config, Some(root), args.iter().copied()).await;
    drop(permit);
    let output = output.map_err(|error| {
        tracing::warn!(%error, gh = %shared.config.gh.display(), "couldn't start gh");
        SourceProblem::GhMissing
    })?;
    if !output.succeeded() {
        return classify_and_log_failure(repo, output.status, &output.stderr)
            .map_or_else(|| Ok(Vec::new()), Err);
    }
    serde_json::from_slice(&output.stdout).map_err(|error| {
        tracing::warn!(%error, %repo, "gh issue list printed something that isn't a list of issues");
        SourceProblem::GhFailed
    })
}

/// What `gh`'s error output `said` means: `None` for a repository whose
/// Issues are off, which is no failure.
pub(super) fn failure(said: &str) -> Option<SourceProblem> {
    let said = said.to_lowercase();
    if said.contains(DISABLED) {
        return None;
    }
    Some(
        if NOT_SIGNED_IN.iter().any(|phrase| said.contains(phrase)) {
            SourceProblem::GhNotAuthenticated
        } else if said.contains("rate limit") {
            SourceProblem::GhRateLimited
        } else {
            SourceProblem::GhFailed
        },
    )
}

/// Classifies a failed `gh issue list` and records only safe, bounded
/// metadata. `gh`'s raw error may contain credentials or private server
/// text, so it never reaches the daemon log.
fn classify_and_log_failure(repo: &str, status: Option<i32>, said: &str) -> Option<SourceProblem> {
    let problem = failure(said)?;
    tracing::warn!(%repo, ?status, ?problem, "gh issue list failed");
    Some(problem)
}

/// The repository `project`'s Backlog asks: the remote's (`origin` unless
/// a layer names another), even for a fork; with `show_upstream_issues`,
/// `upstream`'s, else the one `gh repo set-default --view` names, else the
/// remote's. `None` when none of them is on GitHub. `committed` is as for
/// [`remote_forge`].
async fn repository(
    shared: &Shared,
    project: ProjectId,
    root: &Path,
    committed: &RepoSettings,
) -> Option<String> {
    let data = settings::layer_data(shared, project, committed.clone()).ok()?;
    let layers = data.layers();
    if show_upstream(&layers) {
        if let Some(repo) = remote_github_repository(shared, root, "upstream").await {
            return Some(repo);
        }
        if let Ok(Some(repo)) = set_default(shared, root).await {
            return Some(repo);
        }
    }
    remote_github_repository(shared, root, &layers::remote(&layers)).await
}

/// `show_upstream_issues` through every layer: committed, personal, then
/// `config.json`'s rules and defaults; off unless one says.
pub(super) fn show_upstream(layers: &Layers<'_>) -> bool {
    let user = || {
        layers
            .config
            .repository_rules
            .iter()
            .rev()
            .filter(|rule| rule.applies_to(layers.project_path))
            .find_map(|rule| rule.settings.show_upstream_issues)
            .or(layers.config.repository_defaults.show_upstream_issues)
    };
    layers
        .committed
        .git
        .show_upstream_issues
        .or(layers.personal.show_upstream_issues)
        .or_else(user)
        .unwrap_or(false)
}

/// The repository `gh repo set-default --view` names in `root`, if any.
///
/// # Errors
///
/// `GhUnavailable` when `gh` can't be started, `GhFailed` when it fails.
pub(super) async fn set_default(shared: &Shared, root: &Path) -> Result<Option<String>, Failure> {
    let output = gh_ran(
        &shared.config,
        Some(root),
        ["repo", "set-default", "--view"],
    )
    .await
    .map_err(|_| Failure::GhUnavailable)?;
    if !output.succeeded() {
        return Err(Failure::GhFailed {
            command: GhCommand::RepoView,
            status: output.status,
        });
    }
    let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let mut parts = said.split('/');
    let named = matches!((parts.next(), parts.next(), parts.next()),
        (Some(owner), Some(name), None) if !owner.is_empty() && !name.is_empty() && !said.contains(char::is_whitespace));
    Ok(named.then_some(said))
}

/// The repository `project`'s GitHub source asked last, else the one it
/// was cloned from or its `origin` points at.
pub(super) fn known_repo(shared: &Shared, project: ProjectId) -> Option<String> {
    if let Some(known) = lock(&shared.integrations.trackers.repos).get(&project) {
        return known.clone();
    }
    shared
        .state
        .records()
        .projects
        .get(&project)
        .and_then(|entry| entry.project.remote.clone())
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    use ensemblr_protocol::SourceProblem;

    use super::{GhIssue, classify_and_log_failure, failure};

    /// What was logged while a subscriber writes to it.
    #[derive(Clone)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl Write for Log {
        /// Keeps `bytes`, and says that all of them were written.
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        /// Does nothing, since nothing is buffered.
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn gh_s_issue_list_reads_with_its_labels_and_author() {
        let json = br#"[{"number":42,"title":"Fix it","url":"https://github.com/o/r/issues/42",
            "labels":[{"id":"x","name":"bug","color":"f00"}],"updatedAt":"2026-10-20T10:00:00Z",
            "author":{"login":"octocat","name":"Octo"}}]"#;

        let issues: Vec<GhIssue> = serde_json::from_slice(json).unwrap();

        assert_eq!(issues[0].labels, ["bug"]);
        assert_eq!(issues[0].author.as_deref(), Some("octocat"));
        let kept = serde_json::to_string(&issues[0]).unwrap();
        assert_eq!(serde_json::from_str::<GhIssue>(&kept).unwrap(), issues[0]);
    }

    #[test]
    fn issues_turned_off_are_no_failure_and_the_rest_have_a_code() {
        let disabled = "the 'octocat/demo' repository has disabled issues\n";
        assert_eq!(failure(disabled), None);
        assert_eq!(
            failure("To get started with GitHub CLI, please run:  gh auth login"),
            Some(SourceProblem::GhNotAuthenticated)
        );
        assert_eq!(
            failure("GraphQL: API rate limit exceeded for user ID 1."),
            Some(SourceProblem::GhRateLimited)
        );
        assert_eq!(failure("something else"), Some(SourceProblem::GhFailed));
    }

    #[test]
    fn gh_failures_log_only_their_classification() {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let writer = Log(bytes.clone());
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_target(false)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let stderr = "request failed: https://secret-token@github.example/api\n";

        let problem = tracing::subscriber::with_default(subscriber, || {
            classify_and_log_failure("octocat/demo", Some(1), stderr)
        });

        assert_eq!(problem, Some(SourceProblem::GhFailed));
        let logged = String::from_utf8(bytes.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("problem=GhFailed"), "{logged}");
        assert!(logged.contains("repo=octocat/demo"), "{logged}");
        assert!(!logged.contains("secret-token"), "{logged}");
        assert!(!logged.contains("github.example"), "{logged}");
    }
}
