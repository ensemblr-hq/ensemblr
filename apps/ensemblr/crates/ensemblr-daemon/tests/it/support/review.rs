//! Phase 10's helpers (Builder B), declared from each review test file:
//! the pull request fake, written as the fake `gh`'s `more` (it lives in
//! `review-gh` beside this file), a repository on GitHub, pull requests on
//! a Workspace's branch, and review requests in one line.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, NewSession, Request, Response, ReviewRequest, ReviewResponse, SourceRequest,
    WorkspaceSummary,
};

use crate::support::{self, Fixture, PATIENCE, git, git_out};

/// The pull request fake.
const REVIEW_GH: &str = include_str!("review-gh");

/// The repository the fake says the Project is.
pub(crate) const REPO: &str = r#"{"nameWithOwner":"octocat/demo","url":"https://github.com/octocat/demo","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#;

/// A passing check.
pub(crate) const PASSING: &str = r#"[{"name":"test","bucket":"pass","state":"SUCCESS","link":"https://ci/test","workflow":"CI"}]"#;

/// One check failing, one pending.
pub(crate) const FAILING: &str = r#"[{"name":"lint","bucket":"fail","state":"FAILURE","link":"https://ci/lint","workflow":"CI"},{"name":"test","bucket":"pending","state":"IN_PROGRESS","link":"https://ci/test","workflow":"CI"}]"#;

/// Puts the pull request fake behind the fake `gh`, and says the Project
/// is on GitHub.
pub(crate) fn install(fixture: &Fixture) {
    let more = fixture.gh.join("more");
    fs::write(&more, REVIEW_GH).unwrap();
    fs::set_permissions(&more, fs::Permissions::from_mode(0o755)).unwrap();
    write(fixture, "repo.json", REPO);
}

/// Writes `name` in the fake's state.
pub(crate) fn write(fixture: &Fixture, name: &str, text: &str) {
    let path = fixture.gh.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Pull request `number` as `gh pr view` prints it.
fn pr_json(number: u64, branch: &str, head: &str, (state, draft): (&str, bool)) -> String {
    let merged_at = if state == "MERGED" {
        r#""2026-10-21T08:00:00Z""#
    } else {
        "null"
    };
    format!(
        r#"{{"number":{number},"url":"https://github.com/octocat/demo/pull/{number}","state":"{state}","isDraft":{draft},"title":"Pull request {number}","body":"It does things.","headRefName":"{branch}","headRefOid":"{head}","baseRefName":"main","mergeable":"MERGEABLE","mergeStateStatus":"{merge_state}","reviewDecision":"","comments":[],"reviews":[],"updatedAt":"2026-10-20T09:13:01Z","mergedAt":{merged_at}}}"#,
        merge_state = if draft { "DRAFT" } else { "CLEAN" },
    )
}

/// Pull request `number` on `branch`, open (or a draft) at `head`, with
/// the merged and the ready one `pr merge` and `pr ready` put in its
/// place, and `checks`.
pub(crate) fn pull_request(fixture: &Fixture, number: u64, branch: &str, head: &str, draft: bool) {
    write(fixture, &format!("branch-{number}"), branch);
    write(
        fixture,
        &format!("pr-{branch}.json"),
        &pr_json(number, branch, head, ("OPEN", draft)),
    );
    write(
        fixture,
        &format!("pr-{branch}.ready.json"),
        &pr_json(number, branch, head, ("OPEN", false)),
    );
    write(
        fixture,
        &format!("pr-{branch}.merged.json"),
        &pr_json(number, branch, head, ("MERGED", false)),
    );
}

/// `number`'s checks; `pending` exits 8, as `gh pr checks` does.
pub(crate) fn checks(fixture: &Fixture, number: u64, json: &str, pending: bool) {
    write(fixture, &format!("checks-{number}.json"), json);
    let exit = fixture.gh.join(format!("checks-{number}.exit"));
    if pending {
        fs::write(exit, "8").unwrap();
    } else {
        let _gone = fs::remove_file(exit);
    }
}

/// The fake `gh`'s calls, one per line.
pub(crate) fn log(fixture: &Fixture) -> String {
    fs::read_to_string(fixture.gh.join("log")).unwrap_or_default()
}

/// A review request's answer.
pub(crate) async fn ask(daemon: &InProcess, request: ReviewRequest) -> Result<Response, Failure> {
    daemon.request(Request::Review(request)).await
}

/// A review request's review answer.
pub(crate) async fn review(
    daemon: &InProcess,
    request: ReviewRequest,
) -> Result<ReviewResponse, Failure> {
    match ask(daemon, request).await? {
        Response::Review(answer) => Ok(answer),
        other => panic!("a review request answered {other:?}"),
    }
}

/// A Workspace of the fixture's Project, from `source`, and its worktree.
pub(crate) async fn workspace(
    daemon: &InProcess,
    fixture: &Fixture,
    source: SourceRequest,
) -> (WorkspaceSummary, PathBuf) {
    let project = match daemon
        .request(Request::AddProject {
            path: fixture.root.clone(),
        })
        .await
    {
        Ok(Response::Project { project }) => project.id,
        _ => match daemon.request(Request::ListProjects).await {
            Ok(Response::Projects { projects }) => projects[0].id,
            other => panic!("ListProjects answered {other:?}"),
        },
    };
    let (summary, _) = support::create(daemon, support::new_workspace(project, source))
        .await
        .unwrap();
    let worktree = fixture.worktree(&summary);
    (summary, worktree)
}

/// Commits a new file in `worktree`, and its head.
pub(crate) fn commit(worktree: &std::path::Path, name: &str) -> String {
    fs::write(worktree.join(name), format!("{name}\n")).unwrap();
    git(worktree, &["add", "."]);
    git(worktree, &["commit", "--quiet", "--message", name]);
    git_out(worktree, &["rev-parse", "HEAD"])
}

/// The Workspace's summary as the daemon has it now.
pub(crate) async fn summary(daemon: &InProcess, workspace: WorkspaceId) -> WorkspaceSummary {
    support::summary(daemon, workspace).await.unwrap()
}

/// How many events in the log mention `word`.
pub(crate) fn events(fixture: &Fixture, word: &str) -> usize {
    let store = rusqlite::Connection::open(fixture.places.database()).unwrap();
    let count: i64 = store
        .query_row(
            "SELECT count(*) FROM events WHERE payload LIKE ?1",
            [format!("%{word}%")],
            |row| row.get(0),
        )
        .unwrap();
    usize::try_from(count).unwrap()
}

/// Writes `config.json` in the daemon's places.
pub(crate) fn config_json(fixture: &Fixture, text: &str) {
    let path = fixture.places.config_file();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Pushes a commit to origin's `main`, as GitHub's merge would.
pub(crate) fn merge_on_github(fixture: &Fixture) -> String {
    fs::write(fixture.seed.join("README.md"), "demo, merged\n").unwrap();
    fixture.push_main("merged");
    git_out(&fixture.seed, &["rev-parse", "HEAD"])
}

/// A Session of `workspace` on the fake Harness, with no prompt.
pub(crate) async fn session(daemon: &InProcess, workspace: WorkspaceId) -> SessionId {
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    match daemon.request(Request::StartSession(new)).await {
        Ok(Response::SessionStarted { summary }) => summary.id,
        other => panic!("StartSession answered {other:?}"),
    }
}

/// The first prompt `session` was sent, once it is in its timeline.
pub(crate) async fn prompt(daemon: &InProcess, session: SessionId) -> String {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let read = Request::ReadTimeline {
            session,
            before: None,
            after: None,
            limit: 100,
        };
        if let Ok(Response::Timeline { page }) = daemon.request(read).await
            && let Some(text) = page.entries.iter().find_map(|entry| match &entry.kind {
                EntryKind::UserPrompt { text, .. } => Some(text.clone()),
                _ => None,
            })
        {
            return text;
        }
        assert!(Instant::now() < deadline, "no prompt reached the Session");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Cuts a Workspace from `source`, commits `login.rs` in it and pushes it.
/// Returns the Workspace and the commit's id.
pub(crate) async fn pushed(
    fixture: &Fixture,
    daemon: &InProcess,
    source: SourceRequest,
) -> (WorkspaceSummary, String) {
    let (created, worktree) = workspace(daemon, fixture, source).await;
    let head = commit(&worktree, "login.rs");
    review(
        daemon,
        ReviewRequest::Push {
            workspace: created.id,
        },
    )
    .await
    .unwrap();
    (created, head)
}

/// `SetBase` of `workspace` to `base`: the Workspace's Base branch after it,
/// or the daemon's refusal.
pub(crate) async fn set_base(
    daemon: &InProcess,
    workspace: WorkspaceId,
    base: &str,
) -> Result<Option<String>, Failure> {
    let request = Request::SetBase {
        workspace,
        base: base.to_owned(),
    };
    match daemon.request(request).await? {
        Response::Workspace { summary, .. } => {
            Ok(summary.base.map(|base| base.as_str().to_owned()))
        }
        other => panic!("SetBase answered {other:?}"),
    }
}
