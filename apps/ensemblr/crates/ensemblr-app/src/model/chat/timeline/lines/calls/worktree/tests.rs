use ensemblr_ui::timeline::{CallState, ToolCall, ToolKind};
use serde_json::json;

use super::refine;

fn line(tool: &str, input: &serde_json::Value, state: &CallState, output: Option<&str>) -> String {
    let call = ToolCall::new(ToolKind::Other, "x");
    refine(call, tool, input, state, output).verb.to_string()
}

#[test]
fn a_cut_says_the_new_worktree_and_the_branch_it_came_from() {
    let input = json!({"worktreeName": "Auth"});
    let output = json!({"rootBranch": "you/main"}).to_string();
    assert_eq!(
        line(
            "mcp__ensemblr__ensemblr_start_conversation",
            &input,
            &CallState::Done,
            Some(&output)
        ),
        "Cut worktree Auth from you/main"
    );
}

#[test]
fn a_conversation_without_a_new_worktree_is_left_alone() {
    let call = ToolCall::new(ToolKind::Other, "x");
    let same = refine(
        call.clone(),
        "mcp__ensemblr__ensemblr_start_conversation",
        &json!({"title": "t"}),
        &CallState::Done,
        None,
    );
    assert_eq!(same, call);
}

#[test]
fn a_merge_says_where_it_went_and_how_many_files() {
    let output =
        json!({"worktree": "Auth", "rootBranch": "you/main", "filesChanged": 4}).to_string();
    assert_eq!(
        line(
            "mcp__ensemblr__ensemblr_merge_worktree",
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
        line(
            "mcp__ensemblr__ensemblr_merge_worktree",
            &json!({}),
            &state,
            Some(&output)
        ),
        "Merge of Auth refused: it conflicts with the root (a.rs, b.rs)"
    );
}

#[test]
fn a_discard_says_where_its_work_was_kept() {
    let output = json!({"worktree": "Auth", "snapshotRef": "refs/ensemblr/auth"}).to_string();
    assert_eq!(
        line(
            "mcp__ensemblr__ensemblr_discard_worktree",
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
            "mcp__ensemblr__ensemblr_merge_worktree",
            &json!({"worktreeId": "Auth"}),
            &CallState::Running,
            None
        ),
        "Merging Auth"
    );
}
