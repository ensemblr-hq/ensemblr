//! GitLab's linked issue close-out, using the URL's host and project.

use std::sync::Arc;

use ensemblr_core::Tracker;
use ensemblr_core::forge::{Forge, parse_issue_url};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue};
use serde_json::Value;

use super::{Closing, LinkedIssueCloser};
use crate::config::Config;
use crate::shared::Shared;

/// Completes the linked issue through GitLab's REST API.
#[derive(Debug)]
pub(super) struct GitlabIssueCloser;

impl LinkedIssueCloser for GitlabIssueCloser {
    /// Completes `issue` using `shared` and returns its close-out outcome.
    fn complete<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(async move { Ok(close(&shared.config, issue).await) })
    }
}

/// Closes `issue` using `config`; returns failure without writing when a read fails.
async fn close(config: &Config, issue: &LinkedIssue) -> IssueCloseOut {
    let Some(link) = parse_issue_url(&issue.url).filter(|link| link.forge == Forge::Gitlab) else {
        return IssueCloseOut::Failed;
    };
    if !matches!(issue.tracker, Tracker::Gitlab { iid, .. } if iid == link.number) {
        return IssueCloseOut::Failed;
    }
    let project: String = url::form_urlencoded::byte_serialize(link.path.as_bytes()).collect();
    let project = match crate::glab::api(
        config,
        &link.host,
        "GET",
        &format!("projects/{project}"),
        &[],
        None,
    )
    .await
    {
        Ok(answer) if answer.ok() => serde_json::from_slice::<Value>(&answer.body)
            .ok()
            .and_then(|value| value.get("id").and_then(Value::as_u64)),
        _ => None,
    };
    let Some(project) = project else {
        return IssueCloseOut::Failed;
    };
    let path = format!("projects/{project}/issues/{}", link.number);
    let state =
        match crate::glab::api(config, &link.host, "GET", &path, &[], None).await {
            Ok(answer) if answer.ok() => serde_json::from_slice::<Value>(&answer.body)
                .ok()
                .and_then(|value| {
                    value
                        .get("state")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                }),
            _ => None,
        };
    match state.as_deref() {
        Some("closed") => return IssueCloseOut::AlreadyDone,
        Some("opened") => {}
        _ => return IssueCloseOut::Failed,
    }
    match crate::glab::api(
        config,
        &link.host,
        "PUT",
        &path,
        &[("state_event", "close")],
        None,
    )
    .await
    {
        Ok(answer) if answer.ok() => IssueCloseOut::Closed,
        _ => {
            tracing::warn!("couldn't close the linked GitLab issue");
            IssueCloseOut::Failed
        }
    }
}

/// Maps GitLab merge HTTP `status` for `snapshot` in `workspace` through `shared`.
/// Returns a typed refusal, refreshing the actual head for a 409 response.
pub(super) async fn refusal(
    shared: &Arc<Shared>,
    workspace: ensemblr_core::WorkspaceId,
    snapshot: &ensemblr_core::review::pr::PrSnapshot,
    status: Option<i32>,
) -> ensemblr_protocol::Failure {
    use ensemblr_protocol::{Failure, MergeRefusal, ReviewFailure};

    let failure = match status {
        Some(409) => {
            let actual = crate::review::forge::refresh(shared, workspace, false)
                .await
                .ok()
                .flatten()
                .map_or(snapshot.head, |now| now.head);
            ReviewFailure::HeadMoved {
                expected: snapshot.head,
                actual,
            }
        }
        Some(422) => ReviewFailure::MergeConflicts,
        Some(401 | 403) => ReviewFailure::MergeRefused {
            reason: MergeRefusal::Permissions,
        },
        Some(405) => ReviewFailure::MergeRefused {
            reason: MergeRefusal::Policy,
        },
        _ => ReviewFailure::MergeRefused {
            reason: MergeRefusal::Other,
        },
    };
    Failure::Review(failure)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use super::*;
    use ensemblr_core::paths::Places;

    /// Installs a fake GitLab CLI under `root` and returns its daemon configuration.
    fn config(root: &Path) -> Config {
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        for method in ["GET", "PUT"] {
            fs::create_dir_all(root.join("glab/api").join(method)).unwrap();
        }
        let glab = bin.join("glab");
        fs::write(&glab, include_str!("../../../tests/it/support/fake-glab")).unwrap();
        fs::set_permissions(&glab, fs::Permissions::from_mode(0o755)).unwrap();
        Config {
            glab,
            ..Config::new(Places::under(&root.join("places"))).without_file_watching()
        }
    }

    /// Writes fake endpoint `path` for `method` under `root` with `body` as its response.
    fn answer(root: &Path, method: &str, path: &str, body: &str) {
        fs::write(
            root.join("glab/api")
                .join(method)
                .join(format!("{path}.json")),
            body,
        )
        .unwrap();
    }

    /// Returns a linked issue on a self-managed host with nested groups.
    fn issue() -> LinkedIssue {
        LinkedIssue {
            url: "https://git.example.test/a/b/c/-/issues/7".into(),
            tracker: Tracker::Gitlab { iid: 7, id: None },
        }
    }

    /// Checks that closing a nested-group issue addresses its own host and numeric project.
    #[tokio::test]
    async fn a_linked_gitlab_issue_closes_on_its_own_host_and_numeric_project() {
        let temp = tempfile::tempdir().unwrap();
        let config = config(temp.path());
        answer(temp.path(), "GET", "projects_a%2Fb%2Fc", r#"{"id":42}"#);
        answer(
            temp.path(),
            "GET",
            "projects_42_issues_7",
            r#"{"state":"opened"}"#,
        );
        answer(
            temp.path(),
            "PUT",
            "projects_42_issues_7",
            r#"{"state":"closed"}"#,
        );
        assert_eq!(close(&config, &issue()).await, IssueCloseOut::Closed);
        let log = fs::read_to_string(temp.path().join("glab/log")).unwrap();
        assert!(log.contains(
            "--hostname git.example.test --method PUT -f state_event=close projects/42/issues/7"
        ));
    }

    /// Checks that completed issues and failed reads never trigger a write.
    #[tokio::test]
    async fn an_already_closed_issue_and_a_failed_read_never_write() {
        let temp = tempfile::tempdir().unwrap();
        let config = config(temp.path());
        answer(temp.path(), "GET", "projects_a%2Fb%2Fc", r#"{"id":42}"#);
        answer(
            temp.path(),
            "GET",
            "projects_42_issues_7",
            r#"{"state":"closed"}"#,
        );
        assert_eq!(close(&config, &issue()).await, IssueCloseOut::AlreadyDone);
        answer(
            temp.path(),
            "GET",
            "projects_42_issues_7",
            r#"{"message":"Forbidden"}"#,
        );
        fs::write(
            temp.path().join("glab/api/GET/projects_42_issues_7.status"),
            "403",
        )
        .unwrap();
        assert_eq!(close(&config, &issue()).await, IssueCloseOut::Failed);
        assert!(
            !fs::read_to_string(temp.path().join("glab/log"))
                .unwrap()
                .contains("--method PUT")
        );
    }
    /// Checks numeric GitLab merge refusals without relying on translated CLI text.
    #[tokio::test]
    async fn merge_http_statuses_have_typed_refusals() {
        use ensemblr_protocol::{Failure, MergeRefusal, ReviewFailure};
        let world = crate::review::forge::fixture::World::new().await;
        let snapshot = crate::review::forge::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap()
            .unwrap();
        for (status, expected) in [
            (
                401,
                ReviewFailure::MergeRefused {
                    reason: MergeRefusal::Permissions,
                },
            ),
            (
                403,
                ReviewFailure::MergeRefused {
                    reason: MergeRefusal::Permissions,
                },
            ),
            (
                405,
                ReviewFailure::MergeRefused {
                    reason: MergeRefusal::Policy,
                },
            ),
            (422, ReviewFailure::MergeConflicts),
            (
                500,
                ReviewFailure::MergeRefused {
                    reason: MergeRefusal::Other,
                },
            ),
        ] {
            assert_eq!(
                refusal(&world.shared, world.workspace, &snapshot, Some(status)).await,
                Failure::Review(expected)
            );
        }
        assert!(
            matches!(refusal(&world.shared, world.workspace, &snapshot, Some(409)).await,
            Failure::Review(ReviewFailure::HeadMoved { expected, .. }) if expected == snapshot.head)
        );
    }
}
