//! GitLab REST objects mapped to forge-neutral review facts.

use ensemblr_core::forge::{Capability, ForgeCapabilities, ForgeRepo};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::merge::{
    GitlabMergePolicy, MergeMethod, ProjectMergeMethod, SquashOption,
};
use ensemblr_core::review::pr::{
    Approvals, Check, CheckState, ForgeComment, ForgeThread, MergeDetail, MergeStateStatus,
    Mergeable, PrRef, PrSnapshot, PrState, ReviewDecision,
};
use ensemblr_core::{BranchName, RepoPath};
use serde_json::Value;

use crate::review::forge::store::Repo;

/// Returns the string at `key` in `value`, or an empty string when absent.
pub(in crate::review) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Converts an RFC3339 JSON timestamp into epoch milliseconds, or zero.
fn millis(value: &Value, key: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(text(value, key)).map_or(0, |time| time.timestamp_millis())
}

/// Reads the project's merge method from `raw`'s `merge_method`; `None` when unknown.
fn project_method(raw: &Value) -> Option<ProjectMergeMethod> {
    match text(raw, "merge_method") {
        "merge" => Some(ProjectMergeMethod::MergeCommit),
        "rebase_merge" => Some(ProjectMergeMethod::SemiLinear),
        "ff" => Some(ProjectMergeMethod::FastForward),
        _ => None,
    }
}

/// Reads the project's squash policy from `raw`'s `squash_option`; `None` when unknown.
fn squash_option(raw: &Value) -> Option<SquashOption> {
    match text(raw, "squash_option") {
        "never" => Some(SquashOption::Never),
        "always" => Some(SquashOption::Always),
        "default_on" => Some(SquashOption::DefaultOn),
        "default_off" => Some(SquashOption::DefaultOff),
        _ => None,
    }
}

/// Lists the merge methods `squash` allows, the preferred one first.
fn methods_for(squash: SquashOption) -> Vec<MergeMethod> {
    match squash {
        SquashOption::Never => vec![MergeMethod::Merge],
        SquashOption::Always => vec![MergeMethod::Squash],
        SquashOption::DefaultOn => vec![MergeMethod::Squash, MergeMethod::Merge],
        SquashOption::DefaultOff => vec![MergeMethod::Merge, MergeMethod::Squash],
    }
}

/// Maps `raw`'s `merge_trains_enabled` flag to a capability, `Unknown` when absent.
fn merge_trains(raw: &Value) -> Capability {
    match raw.get("merge_trains_enabled").and_then(Value::as_bool) {
        Some(true) => Capability::Supported,
        Some(false) => Capability::Unsupported,
        None => Capability::Unknown,
    }
}

/// Reads project `json` on `forge`; rejects missing identity or merge settings.
pub(in crate::review) fn repo(json: &[u8], forge: &ForgeRepo) -> Option<Repo> {
    let raw: Value = serde_json::from_slice(json).ok()?;
    let project_id = raw.get("id")?.as_u64()?;
    let method = project_method(&raw)?;
    let squash = squash_option(&raw)?;
    let path = raw.get("path_with_namespace")?.as_str()?;
    let web_url = raw.get("web_url")?.as_str()?.to_owned();
    Some(Repo {
        forge: ForgeRepo {
            web_url,
            ..ForgeRepo::new(forge.forge, &forge.host, path)
        },
        project_id: Some(project_id),
        methods: methods_for(squash),
        merge_policy: Some(GitlabMergePolicy { method, squash }),
        capabilities: ForgeCapabilities {
            merge_trains: merge_trains(&raw),
            ..ForgeCapabilities::default()
        },
    })
}

/// Maps GitLab's `word` into the coarse state and lossless merge detail.
pub(in crate::review) fn merge_state(word: &str) -> (MergeStateStatus, MergeDetail) {
    use MergeDetail as D;
    use MergeStateStatus as S;
    match word {
        "mergeable" | "can_be_merged" => (S::Clean, D::Mergeable),
        "conflict" | "cannot_be_merged" => (S::Dirty, D::Conflict),
        "need_rebase" => (S::Behind, D::NeedsRebase),
        "draft_status" => (S::Draft, D::Draft),
        "ci_still_running" => (S::Unstable, D::ChecksRunning),
        "ci_must_pass" => (S::Unstable, D::ChecksMustPass),
        "not_approved" => (S::Blocked, D::NotApproved),
        "requested_changes" => (S::Blocked, D::ChangesRequested),
        "discussions_not_resolved" => (S::Blocked, D::DiscussionsUnresolved),
        "external_status_checks"
        | "policies_denied"
        | "security_policy_violations"
        | "status_checks_must_pass"
        | "jira_association_missing"
        | "merge_time"
        | "locked_paths"
        | "locked_lfs_files" => (S::Blocked, D::Policy),
        "checking" | "unchecked" | "preparing" | "approvals_syncing" => (S::Unknown, D::Checking),
        other => (S::Unknown, D::Other(other.to_owned())),
    }
}

/// Reads an MR `json` without checks or approvals; malformed identities fail.
pub(in crate::review) fn pull_request(json: &[u8]) -> Option<PrSnapshot> {
    let raw: Value = serde_json::from_slice(json).ok()?;
    let detailed = raw.get("detailed_merge_status").and_then(Value::as_str);
    let (merge_state, detail) = merge_state(detailed.unwrap_or_else(|| text(&raw, "merge_status")));
    let state = match text(&raw, "state") {
        "merged" => PrState::Merged {
            at: millis(&raw, "merged_at"),
        },
        "closed" => PrState::Closed,
        "opened"
            if raw
                .get("draft")
                .or_else(|| raw.get("work_in_progress"))
                .and_then(Value::as_bool)
                == Some(true) =>
        {
            PrState::Draft
        }
        "opened" => PrState::Open,
        _ => return None,
    };
    Some(PrSnapshot {
        pr: PrRef {
            number: raw.get("iid")?.as_u64()?,
            url: raw.get("web_url")?.as_str()?.to_owned(),
            head: BranchName::new(text(&raw, "source_branch")).ok()?,
            base: BranchName::new(text(&raw, "target_branch")).ok()?,
        },
        state,
        title: text(&raw, "title").to_owned(),
        body: text(&raw, "description").to_owned(),
        head: text(&raw, "sha").parse::<CommitId>().ok()?,
        base_commit: raw
            .get("diff_refs")
            .and_then(|refs| text(refs, "base_sha").parse().ok()),
        mergeable: if merge_state == MergeStateStatus::Unknown {
            Mergeable::Unknown
        } else {
            match raw.get("has_conflicts").and_then(Value::as_bool) {
                Some(true) => Mergeable::Conflicting,
                Some(false) => Mergeable::Mergeable,
                None => Mergeable::Unknown,
            }
        },
        merge_state,
        review_decision: (detail == MergeDetail::ChangesRequested)
            .then_some(ReviewDecision::ChangesRequested),
        checks: Vec::new(),
        comments: raw
            .get("user_notes_count")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or_default(),
        updated_at: millis(&raw, "updated_at"),
        merge_detail: detailed.map(|_| detail),
        approvals: None,
    })
}

/// Reads approval `json`; omitted or malformed approval facts stay unknown.
pub(in crate::review) fn approvals(json: &[u8]) -> Option<Approvals> {
    let raw: Value = serde_json::from_slice(json).ok()?;
    let left = raw
        .get("approvals_left")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok());
    let approved = raw
        .get("approved")
        .and_then(Value::as_bool)
        .or_else(|| left.map(|n| n == 0))?;
    Some(Approvals { approved, left })
}

/// Maps job, bridge or external status `raw` into a check; `required` is caller knowledge.
pub(in crate::review) fn check(raw: &Value, required: Option<bool>) -> Option<Check> {
    let state = match raw.get("status")?.as_str()? {
        "success" => CheckState::Pass,
        "failed" if raw.get("allow_failure").and_then(Value::as_bool) == Some(true) => {
            CheckState::Warning
        }
        "failed" => CheckState::Fail,
        "manual" => CheckState::Manual,
        "canceled" | "canceling" => CheckState::Cancelled,
        "skipped" => CheckState::Skipped,
        _ => CheckState::Pending,
    };
    Some(Check {
        name: raw.get("name")?.as_str()?.to_owned(),
        state,
        required,
        link: raw
            .get("web_url")
            .or_else(|| raw.get("target_url"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        workflow: raw.get("stage").and_then(Value::as_str).map(str::to_owned),
    })
}

/// Reads one discussion `raw` against MR `url` and current diff `head`.
pub(in crate::review) fn thread(raw: &Value, url: &str, head: &str) -> Option<ForgeThread> {
    let notes: Vec<_> = raw
        .get("notes")?
        .as_array()?
        .iter()
        .filter(|note| note.get("system").and_then(Value::as_bool) != Some(true))
        .collect();
    let resolvable: Vec<_> = notes
        .iter()
        .filter(|note| note.get("resolvable").and_then(Value::as_bool) == Some(true))
        .collect();
    let first = resolvable.first()?;
    let position = first.get("position").unwrap_or(&Value::Null);
    let new_line = position.get("new_line").and_then(Value::as_u64);
    let line = new_line
        .or_else(|| position.get("old_line").and_then(Value::as_u64))
        .and_then(|n| u32::try_from(n).ok())
        .and_then(|n| n.checked_sub(1));
    let path = if new_line.is_some() {
        text(position, "new_path")
    } else {
        text(position, "old_path")
    };
    Some(ForgeThread {
        path: RepoPath::parse(path).ok(),
        line,
        original_line: line,
        side: if new_line.is_some() {
            Side::New
        } else {
            Side::Old
        },
        resolved: resolvable
            .iter()
            .all(|note| note.get("resolved").and_then(Value::as_bool) == Some(true)),
        outdated: !head.is_empty()
            && !text(position, "head_sha").is_empty()
            && text(position, "head_sha") != head,
        comments: notes
            .into_iter()
            .map(|note| ForgeComment {
                login: note
                    .pointer("/author/username")
                    .and_then(Value::as_str)
                    .unwrap_or("ghost")
                    .to_owned(),
                body: text(note, "body").to_owned(),
                url: format!(
                    "{url}#note_{}",
                    note.get("id").and_then(Value::as_u64).unwrap_or_default()
                ),
                at: millis(note, "created_at"),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests;
