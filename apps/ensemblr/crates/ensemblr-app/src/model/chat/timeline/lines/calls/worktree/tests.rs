use crate::strings::control_calls::Op;
use ensemblr_ui::timeline::CallState;
use serde_json::json;

use super::verb;

/// Returns the worktree verb for the operation, input, state and optional result.
fn line(tool: Op, input: &serde_json::Value, state: &CallState, output: Option<&str>) -> String {
    let result = output
        .and_then(super::super::control::payload)
        .unwrap_or_default();
    verb(tool, input, state, &result).expect("worktree sentence")
}

#[test]
fn a_cut_says_the_new_worktree_and_the_branch_it_came_from() {
    let input = json!({"worktreeName": "Auth"});
    let output = json!({"rootBranch": "you/main"}).to_string();
    assert_eq!(
        line(
            Op::StartConversation,
            &input,
            &CallState::Done,
            Some(&output)
        ),
        "Cut worktree Auth from you/main"
    );
}

#[test]
fn a_conversation_without_a_new_worktree_is_left_alone() {
    let same = verb(
        Op::StartConversation,
        &json!({"title": "t"}),
        &CallState::Done,
        &serde_json::Value::Null,
    );
    assert_eq!(same, None);
}

#[test]
fn a_merge_says_where_it_went_and_how_many_files() {
    let output =
        json!({"worktree": "Auth", "rootBranch": "you/main", "filesChanged": 4}).to_string();
    assert_eq!(
        line(
            Op::MergeWorktree,
            &json!({"worktreeId": "w"}),
            &CallState::Done,
            Some(&output)
        ),
        "Merged Auth into you/main: 4 files"
    );
}

#[test]
fn a_refused_merge_names_why_and_its_files() {
    let output =
        json!({"worktree": "Auth", "code": "conflicts", "files": ["a.rs", "b.rs"]}).to_string();
    let state = CallState::Failed { reason: None };
    assert_eq!(
        line(Op::MergeWorktree, &json!({}), &state, Some(&output)),
        "Merge of Auth refused: it conflicts with the root (a.rs, b.rs)"
    );
}

/// The reply is the one `ensemblr-control`'s envelope makes: its own `code`
/// is the agent's, and the refusal's is beside it.
#[test]
fn a_refused_merge_is_worded_from_its_refusal_not_the_agents_error() {
    let state = CallState::Failed {
        reason: Some("Merging would conflict in: a.rs, b.rs. Nothing cha…".into()),
    };
    let said = |refusal: serde_json::Value| {
        let output = json!({
            "ok": false, "code": "conflict", "error": "Ask the child's agent to merge.",
            "refusal": refusal,
        });
        let input = json!({"worktreeId": "Auth"});
        line(Op::MergeWorktree, &input, &state, Some(&output.to_string()))
    };

    assert_eq!(
        said(json!({"code": "conflicts", "files": ["a.rs", "b.rs"]})),
        "Merge of Auth refused: it conflicts with the root (a.rs, b.rs)"
    );
    assert_eq!(
        said(json!({"code": "root_detached"})),
        "Merge of Auth refused: the root isn't on a branch"
    );
}

#[test]
fn a_discard_says_where_its_work_was_kept() {
    let output = json!({"worktree": "Auth", "snapshotRef": "refs/ensemblr/auth"}).to_string();
    assert_eq!(
        line(
            Op::DiscardWorktree,
            &json!({}),
            &CallState::Done,
            Some(&output)
        ),
        "Discarded Auth, kept as refs/ensemblr/auth"
    );
}

#[test]
fn a_card_that_runs_has_no_result_to_name_and_uses_the_input() {
    assert_eq!(
        line(
            Op::MergeWorktree,
            &json!({"worktreeId": "Auth"}),
            &CallState::Running,
            None
        ),
        "Merging Auth"
    );
}
