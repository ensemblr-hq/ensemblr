//! GitLab's cheap MR probes, dispatched by the shared probe scheduler.

use std::fmt::Write as _;

use ensemblr_core::WorkspaceId;
use ensemblr_core::forge::ForgeRepo;
use serde::Deserialize;
use serde_json::Value;

use super::{call, github};
use crate::review::forge::lanes::Lane;
use crate::review::forge::monitor::Known;
use crate::shared::Shared;
use crate::state::lock;

/// Returns the cached numeric project id for `forge` in `shared`, without network I/O.
pub(super) fn project_id(shared: &Shared, forge: &ForgeRepo) -> Option<u64> {
    lock(&shared.review.forge.inner.state)
        .repos
        .values()
        .find_map(|known| match known {
            Known::Forge { repo, .. } if repo.forge == *forge => repo.project_id,
            Known::Forge { .. } => None,
        })
}

/// Returns numeric `project`'s MR list endpoint, overlapping `last_successful` by 60 seconds when present.
pub(super) fn pulls_path(project: u64, last_successful: Option<i64>) -> String {
    let mut path = format!(
        "projects/{project}/merge_requests?state=all&order_by=updated_at&sort=desc&per_page=50"
    );
    if let Some(since) = last_successful
        .and_then(|last| chrono::DateTime::from_timestamp(last.saturating_sub(60), 0))
    {
        let encoded: String =
            url::form_urlencoded::byte_serialize(since.to_rfc3339().as_bytes()).collect();
        let _ = write!(path, "&updated_after={encoded}");
    }
    path
}

/// An MR's cheap, repository-scoped identity and revision.
#[derive(Deserialize)]
struct Raw {
    iid: u64,
    source_project_id: u64,
    source_branch: String,
    target_branch: String,
    sha: String,
    state: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    work_in_progress: bool,
    updated_at: String,
}

/// Reads `body` as repository `project`'s MRs, discarding fork MRs; returns no value for malformed JSON.
pub(super) fn pulls(body: &[u8], project: u64) -> Option<Vec<github::Probed>> {
    let rows: Vec<Raw> = serde_json::from_slice(body).ok()?;
    Some(
        rows.into_iter()
            .filter(|row| row.source_project_id == project)
            .filter_map(|row| {
                let standing = match row.state.as_str() {
                    "opened" => github::Standing::Open,
                    "merged" => github::Standing::Merged,
                    "closed" => github::Standing::Closed,
                    _ => return None,
                };
                Some(github::Probed {
                    workspace_head: true,
                    number: row.iid,
                    head_ref: row.source_branch,
                    head_sha: row.sha,
                    base_ref: row.target_branch,
                    standing,
                    draft: row.draft || row.work_in_progress,
                    updated_at: row.updated_at,
                })
            })
            .collect(),
    )
}

/// Returns a stable revision of MR `body` including pipeline and merge status; rejects missing identities.
fn version(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let field = |key: &str| value.get(key).unwrap_or(&Value::Null);
    field("iid").as_u64().filter(|iid| *iid > 0)?;
    field("sha").as_str().filter(|sha| !sha.is_empty())?;
    Some(
        serde_json::json!([
            field("iid"),
            field("sha"),
            field("state"),
            field("draft"),
            field("work_in_progress"),
            field("updated_at"),
            field("head_pipeline"),
            field("detailed_merge_status"),
            field("merge_status"),
            field("target_branch"),
            field("has_conflicts"),
            field("blocking_discussions_resolved")
        ])
        .to_string(),
    )
}

/// Probes `workspace`'s MR `number` on `forge` using `shared`; returns whether to refresh it.
/// `sha` is the awaited head when `awaiting`; `shown` selects an interactive lane.
pub(super) async fn workspace_probe(
    shared: &Shared,
    workspace: WorkspaceId,
    forge: &ForgeRepo,
    number: u64,
    sha: &str,
    awaiting: bool,
    shown: bool,
) -> bool {
    let Some(project) = project_id(shared, forge) else {
        return false;
    };
    let path = format!("projects/{project}/merge_requests/{number}");
    let inner = &shared.review.forge.inner;
    let etag = inner.with(workspace, |watched| watched.probe.etags.get(&path).cloned());
    let lane = if shown {
        Lane::Interactive
    } else {
        Lane::Background
    };
    let Some(answer) = call(shared, forge, lane, &path, etag.as_deref()).await else {
        return false;
    };
    if !answer.ok() {
        return false;
    }
    let Some(version) = version(&answer.body) else {
        return false;
    };
    let current = serde_json::from_slice::<Value>(&answer.body).ok();
    let awaited = !awaiting
        || current
            .as_ref()
            .is_some_and(|mr| mr["sha"].as_str() == Some(sha));
    inner.with(workspace, |watched| {
        if let Some(etag) = answer.etag {
            watched.probe.etags.insert(path, etag);
        }
        let fresh = watched.probe.poked.as_deref() != Some(&version);
        if fresh && awaited {
            watched.probe.poked = Some(version);
        }
        fresh && awaited
    })
}

#[cfg(test)]
mod tests {
    use super::github::Standing;
    use super::{pulls, pulls_path, version};

    /// Checks that the first probe is unbounded and later probes overlap the previous success by 60 seconds.
    #[test]
    fn repository_probes_use_a_successful_reads_overlap_window() {
        assert!(!pulls_path(42, None).contains("updated_after"));
        assert!(
            pulls_path(42, Some(120)).ends_with("updated_after=1970-01-01T00%3A01%3A00%2B00%3A00")
        );
    }

    /// Checks repository MR identity, forks and standings from REST responses.
    #[test]
    fn the_repository_probe_keeps_our_mrs_and_their_standing() {
        let rows = br#"[
          {"iid":1,"source_project_id":42,"source_branch":"work","target_branch":"main","sha":"abc","state":"opened","draft":true,"work_in_progress":true,"updated_at":"2026-12-11T00:00:00Z"},
          {"iid":2,"source_project_id":42,"source_branch":"done","target_branch":"main","sha":"def","state":"merged","updated_at":"2026-12-11T00:00:00Z"},
          {"iid":3,"source_project_id":99,"source_branch":"work","target_branch":"main","sha":"abc","state":"opened","updated_at":"2026-12-11T00:00:00Z"}
        ]"#;
        let found = pulls(rows, 42).unwrap();
        assert_eq!(found.len(), 2);
        assert!(found[0].draft);
        assert_eq!(found[1].standing, Standing::Merged);
        assert!(pulls(b"{}", 42).is_none());
    }

    /// Checks pipeline revision detection without relying on the MR update timestamp.
    #[test]
    fn pipeline_and_merge_state_changes_are_visible_even_without_a_new_updated_at() {
        let running = br#"{"iid":1,"sha":"abc","head_pipeline":{"status":"running"},"detailed_merge_status":"ci_still_running"}"#;
        let finished = br#"{"iid":1,"sha":"abc","head_pipeline":{"status":"success"},"detailed_merge_status":"mergeable"}"#;
        assert_ne!(version(running), version(finished));
        assert!(version(b"{}").is_none());
    }
}
