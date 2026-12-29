//! A Project's GitHub source (plan §1.1): which repository it asks, the
//! unassigned open issues `gh issue list` gives for it, through
//! `review::run::gh_ran` and phase 10's gh semaphore, and what its failures
//! mean. `gh` speaks only English, so its error output is read for the few
//! cases that have a code of their own; nothing it printed reaches a code.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_core::automation::pickup::marks;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting, parse_issue_url};
use ensemblr_core::layers::{self, Layers};
use ensemblr_core::settings::RepoSettings;
use ensemblr_protocol::{Failure, GhCommand, SourceProblem};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::ready::MOST;
use super::{changed, now_ms, run_after, single_flight, store};
use crate::gh::{self, Label};
use crate::projects::remote_github_repository;
use crate::review::run::gh_ran;
use crate::settings;
use crate::shared::Shared;
use crate::state::lock;

/// What `gh issue list` asks for.
const FIELDS: &str = "number,id,title,url,updatedAt";

/// The same for issue pickup, which looks at the labels itself.
const READY_FIELDS: &str = "number,id,title,url,updatedAt,labels";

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
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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
    /// RFC 3339.
    pub(crate) updated_at: String,
}

/// A [`GhIssue`] with its labels, as issue pickup asks for it.
#[derive(Deserialize)]
struct Labelled {
    /// The issue.
    #[serde(flatten)]
    issue: GhIssue,
    /// Its labels.
    labels: Vec<Label>,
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
    let flight = shared.integrations.trackers.flight(project);
    single_flight(&flight, ask(&shared, project, &root)).await;
}

/// Refreshes `project`'s source as [`refresh`] does, but never joins a run
/// already under way: that one may have asked before an edit was saved. An
/// issue numbered `closed` leaves the rows even when the forge's search, which
/// lags, still lists it.
pub(super) async fn refresh_after_edit(
    shared: Arc<Shared>,
    project: ProjectId,
    root: PathBuf,
    closed: Option<u64>,
) {
    let flight = shared.integrations.trackers.flight(project);
    run_after(&flight, async {
        ask(&shared, project, &root).await;
        if let Some(number) = closed {
            store::drop_issue(&shared, project, number);
        }
    })
    .await;
}

/// Asks the forge for `project`'s issues at `root` and keeps what it says.
async fn ask(shared: &Arc<Shared>, project: ProjectId, root: &Path) {
    let trackers = &shared.integrations.trackers;
    lock(&trackers.refreshing).insert(project);
    changed(shared);
    let fetched = fetch(shared, project, root).await;
    let now = now_ms();
    let repo = match fetched {
        Fetched::NoSource => {
            store::forget(shared, project);
            None
        }
        Fetched::Issues { repo, issues } => {
            store::put_issues(shared, project, &repo, &issues, now);
            Some(repo)
        }
        Fetched::Failed { repo, problem } => {
            store::put_failure(shared, project, &problem, now);
            Some(repo)
        }
    };
    lock(&trackers.repos).insert(project, repo);
    lock(&trackers.refreshing).remove(&project);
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

/// Whether the issue whose page is `url` is open with a label `carries` accepts,
/// in the repository of that page; `None` when `gh` can't tell.
pub(super) async fn carries_marker(
    shared: &Shared,
    url: &str,
    carries: impl Fn(&str) -> bool,
) -> Option<bool> {
    let page = parse_issue_url(url)?;
    let anywhere = &shared.config.places.root;
    let repo = format!("{}/{}", page.host, page.path);
    let asked = gh::issue_view(&shared.config, anywhere, &repo, page.number).await;
    let issue = asked.ok()?;
    let open = issue.state? == "OPEN";
    Some(open && issue.labels?.iter().any(|label| carries(&label.name)))
}

/// The open issues of `repo` that carry the label `marker`, assigned or not,
/// the oldest update first, of the first [`MOST`] `gh` lists; and whether it
/// listed that many, so there may be more.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `root` - the Project's checkout, where `gh` runs.
/// * `repo` - the repository as `host/owner/name`, so `GH_HOST` picks no other.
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
        READY_FIELDS,
    ];
    let listed: Vec<Labelled> = issue_list(shared, root, repo, &args).await?;
    let cut = listed.len() >= MOST;
    let issues = listed
        .into_iter()
        .filter(|row| row.labels.iter().any(|label| marks(marker, &label.name)))
        .map(|row| row.issue)
        .collect();
    Ok((issues, cut))
}

/// Whether `repo` has a label `marker` names, asked of `gh` at `root`; `None`
/// when `gh` can't tell, or listed as many as it was asked for and none is it.
pub(super) async fn has_label(
    shared: &Shared,
    root: &Path,
    repo: &str,
    marker: &str,
) -> Option<bool> {
    let permit = shared.review.forge.gh_permit().await;
    let listed = gh::label_list(&shared.config, root, repo, MOST).await;
    drop(permit);
    let names = listed.ok()?;
    if names.iter().any(|name| marks(marker, name)) {
        return Some(true);
    }
    (names.len() < MOST).then_some(false)
}

/// Runs the `gh issue list` of `args` for `repo` at `root`, through the gh
/// semaphore, and reads each row as `Row`. A repository whose Issues are off
/// has none.
///
/// # Errors
///
/// The [`SourceProblem`] `gh` failed with.
async fn issue_list<Row: DeserializeOwned>(
    shared: &Shared,
    root: &Path,
    repo: &str,
    args: &[&str],
) -> Result<Vec<Row>, SourceProblem> {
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
pub(crate) fn failure(said: &str) -> Option<SourceProblem> {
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

/// Returns `show_upstream_issues` through every layer of `layers`: committed,
/// personal, then `config.json`'s rules and defaults; off unless one says.
pub(crate) fn show_upstream(layers: &Layers<'_>) -> bool {
    let user = || {
        layers
            .config
            .rule_value(layers.project_path, |settings| {
                settings.show_upstream_issues
            })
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
    fn gh_s_issue_list_reads() {
        let json = br#"[{"number":42,"id":"I_1","title":"Fix it",
            "url":"https://github.com/o/r/issues/42","updatedAt":"2026-10-20T10:00:00Z"}]"#;

        let issues: Vec<GhIssue> = serde_json::from_slice(json).unwrap();

        assert_eq!(issues[0].number, 42);
        assert_eq!(issues[0].id.as_deref(), Some("I_1"));
        assert_eq!(issues[0].updated_at, "2026-10-20T10:00:00Z");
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
