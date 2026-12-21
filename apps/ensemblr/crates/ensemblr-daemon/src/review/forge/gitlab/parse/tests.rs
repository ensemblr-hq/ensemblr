//! REST mapping regressions for GitLab and older self-managed hosts.

use ensemblr_core::forge::{Capability, Forge, ForgeRepo};
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::merge::{MergeMethod, ProjectMergeMethod, SquashOption};
use ensemblr_core::review::pr::{CheckState, MergeDetail, MergeStateStatus, Mergeable, PrState};
use serde_json::{Value, json};

use super::{approvals, check, merge_state, pull_request, repo, thread};

/// Returns a complete minimal MR response with the supplied merge `status`.
fn mr(status: &str) -> Value {
    json!({"iid":7,"web_url":"https://git.example.test/a/b/c/-/merge_requests/7",
        "source_branch":"feature","target_branch":"main","state":"opened","draft":false,
        "sha":"1111111111111111111111111111111111111111","title":"Change","description":null,
        "has_conflicts":false,"user_notes_count":3,"detailed_merge_status":status,
        "updated_at":"2026-01-01T00:00:00Z"})
}

/// Parses the supplied REST `value`, requiring a valid MR snapshot.
fn snapshot(value: &Value) -> ensemblr_core::review::pr::PrSnapshot {
    pull_request(&serde_json::to_vec(value).unwrap()).unwrap()
}

#[test]
fn settled_statuses_preserve_reasons_and_unsettled_conflicts_are_unknown() {
    for (word, state, detail) in [
        ("mergeable", MergeStateStatus::Clean, MergeDetail::Mergeable),
        (
            "need_rebase",
            MergeStateStatus::Behind,
            MergeDetail::NeedsRebase,
        ),
        (
            "ci_still_running",
            MergeStateStatus::Unstable,
            MergeDetail::ChecksRunning,
        ),
        (
            "not_approved",
            MergeStateStatus::Blocked,
            MergeDetail::NotApproved,
        ),
        (
            "requested_changes",
            MergeStateStatus::Blocked,
            MergeDetail::ChangesRequested,
        ),
        (
            "external_status_checks",
            MergeStateStatus::Blocked,
            MergeDetail::Policy,
        ),
    ] {
        let parsed = snapshot(&mr(word));
        assert_eq!(parsed.merge_state, state);
        assert_eq!(parsed.merge_detail, Some(detail));
    }
    for word in [
        "checking",
        "unchecked",
        "preparing",
        "approvals_syncing",
        "future_status",
    ] {
        assert_eq!(snapshot(&mr(word)).mergeable, Mergeable::Unknown);
    }
    assert_eq!(
        merge_state("future_status").1,
        MergeDetail::Other("future_status".into())
    );
}

#[test]
fn old_server_fallback_and_invalid_identity_do_not_invent_facts() {
    let mut raw = mr("checking");
    raw.as_object_mut().unwrap().remove("detailed_merge_status");
    raw["merge_status"] = json!("can_be_merged");
    let parsed = snapshot(&raw);
    assert_eq!(parsed.merge_detail, None);
    assert_eq!(parsed.approvals, None);
    assert_eq!(parsed.merge_state, MergeStateStatus::Clean);
    assert_eq!(parsed.body, "");
    raw["sha"] = json!("invalid");
    assert!(pull_request(&serde_json::to_vec(&raw).unwrap()).is_none());
    assert!(pull_request(b"{}").is_none());
    assert_eq!(approvals(br#"{"approvals_left":2}"#).unwrap().left, Some(2));
    assert!(!approvals(br#"{"approvals_left":2}"#).unwrap().approved);
    assert!(approvals(br#"{"approved":true}"#).unwrap().approved);
    assert!(approvals(b"{}").is_none());
}

#[test]
fn draft_and_merged_state_override_mergeability_status() {
    let mut raw = mr("draft_status");
    raw["draft"] = json!(true);
    assert_eq!(snapshot(&raw).state, PrState::Draft);
    raw["state"] = json!("merged");
    raw["merged_at"] = json!("2026-01-01T00:00:00Z");
    assert_eq!(
        snapshot(&raw).state,
        PrState::Merged {
            at: 1_767_225_600_000
        }
    );
}

#[test]
fn the_diff_refs_say_where_the_branch_forked() {
    let mut raw = mr("mergeable");
    assert_eq!(snapshot(&raw).base_commit, None);
    raw["diff_refs"] = json!(null);
    assert_eq!(snapshot(&raw).base_commit, None);
    let base = "2222222222222222222222222222222222222222";
    raw["diff_refs"] = json!({"base_sha": base, "head_sha": raw["sha"], "start_sha": base});
    assert_eq!(snapshot(&raw).base_commit, Some(base.parse().unwrap()));
}

#[test]
fn project_method_and_squash_policy_work_for_nested_groups() {
    let forge = ForgeRepo::new(Forge::Gitlab, "git.example.test", "a/b/c");
    for (word, squash, methods) in [
        ("never", SquashOption::Never, vec![MergeMethod::Merge]),
        ("always", SquashOption::Always, vec![MergeMethod::Squash]),
        (
            "default_on",
            SquashOption::DefaultOn,
            vec![MergeMethod::Squash, MergeMethod::Merge],
        ),
        (
            "default_off",
            SquashOption::DefaultOff,
            vec![MergeMethod::Merge, MergeMethod::Squash],
        ),
    ] {
        let raw = json!({"id":42,"path_with_namespace":"a/b/c","web_url":forge.web_url,
            "merge_method":"ff","squash_option":word,"merge_trains_enabled":true});
        let parsed = repo(&serde_json::to_vec(&raw).unwrap(), &forge).unwrap();
        assert_eq!(parsed.project_id, Some(42));
        assert_eq!(parsed.methods, methods);
        assert_eq!(
            parsed.merge_policy.unwrap().method,
            ProjectMergeMethod::FastForward
        );
        assert_eq!(parsed.merge_policy.unwrap().squash, squash);
        assert_eq!(parsed.capabilities.merge_trains, Capability::Supported);
        assert_eq!(parsed.capabilities.approvals, Capability::Unknown);
    }
    assert!(repo(b"{}", &forge).is_none());
}

#[test]
fn ci_keeps_allowed_failures_manual_and_future_statuses_distinct() {
    for (status, allowed, expected) in [
        ("success", false, CheckState::Pass),
        ("failed", false, CheckState::Fail),
        ("failed", true, CheckState::Warning),
        ("manual", true, CheckState::Manual),
        ("canceling", false, CheckState::Cancelled),
        ("canceled", false, CheckState::Cancelled),
        ("skipped", false, CheckState::Skipped),
        ("scheduled", false, CheckState::Pending),
        ("future_status", false, CheckState::Pending),
    ] {
        let raw = json!({"name":"test","status":status,"allow_failure":allowed,"stage":"verify","target_url":"https://ci.example.test/job"});
        let parsed = check(&raw, None).unwrap();
        assert_eq!(parsed.state, expected);
        assert_eq!(parsed.workflow.as_deref(), Some("verify"));
        assert_eq!(parsed.link.as_deref(), Some("https://ci.example.test/job"));
    }
    assert!(check(&json!({"name":"test"}), None).is_none());
}

#[test]
fn discussions_drop_system_notes_use_old_positions_and_detect_outdated_heads() {
    let raw = json!({"notes":[
        {"id":1,"system":true,"body":"system"},
        {"id":2,"resolvable":true,"resolved":true,"body":"first","author":{"username":"ann"},
            "position":{"old_path":"src/old.rs","new_path":"src/new.rs","old_line":5,"new_line":null,"head_sha":"old"}},
        {"id":3,"resolvable":true,"resolved":false,"body":"reply","author":null}
    ]});
    let parsed = thread(
        &raw,
        "https://git.example.test/a/b/c/-/merge_requests/7",
        "new",
    )
    .unwrap();
    assert_eq!(parsed.path.unwrap().to_string(), "src/old.rs");
    assert_eq!(parsed.side, Side::Old);
    assert_eq!(parsed.line, Some(4));
    assert!(parsed.outdated);
    assert!(!parsed.resolved);
    assert_eq!(parsed.comments.len(), 2);
    assert_eq!(parsed.comments[0].login, "ann");
    assert!(parsed.comments[0].url.ends_with("#note_2"));
    assert_eq!(parsed.comments[1].login, "ghost");
    assert!(thread(&json!({"notes":[{"resolvable":false}]}), "url", "head").is_none());
}
