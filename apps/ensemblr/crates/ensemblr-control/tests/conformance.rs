//! The contract with Ensemblr 0.2 (ADR 0107, 0111): every tool's name, and
//! every argument's name and whether it is required, as the reference in
//! 0.2's `agent-control.md` lists them, transcribed by hand into
//! `fixtures/tools-0.2.json`. Any difference fails, either way round, but
//! for the Ensemblr Bridge's operations, which are phase 13's (ADRs 0124 and 0126),
//! and the `workspaceId` phase 13's linked Projects added to the six tools
//! they opened to the Concierge, which has no Workspace of its own
//! (`ADDED`).
//! Phase 21's three Child worktree tools are Ensemblr's own (ADR 0206), as are
//! the arguments it added to two of 0.2's (`ADDED`).
//! ADR 0141 removed three of 0.2's tools, `launch_harness` and the
//! architecture diagram's two, and their rows went from the fixture with them.

use std::collections::BTreeMap;

use ensemblr_control::Op;
use ensemblr_control::args::schema;
use ensemblr_control::table::Withheld;
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
struct Fixture {
    tools: Vec<Row>,
    invoke: Vec<Row>,
}

#[derive(Debug, Deserialize)]
struct Row {
    #[serde(alias = "op")]
    name: String,
    args: Vec<Arg>,
}

#[derive(Debug, Deserialize)]
struct Arg {
    name: String,
    required: bool,
}

fn fixture() -> Fixture {
    let text = include_str!("fixtures/tools-0.2.json");
    serde_json::from_str(text).unwrap_or_else(|error| panic!("the fixture reads: {error}"))
}

/// `op`'s arguments as its schema has them: name → required.
fn arguments(op: Op) -> BTreeMap<String, bool> {
    let schema = schema(op);
    let required: Vec<&str> = schema["required"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    schema["properties"]
        .as_object()
        .map(|properties| {
            properties
                .keys()
                .map(|name| (name.clone(), required.contains(&name.as_str())))
                .collect()
        })
        .unwrap_or_default()
}

/// The arguments Ensemblr added to 0.2's tools: each optional, so 0.2's
/// calls still parse.
const ADDED: [(&str, &str); 13] = [
    ("ensemblr_linear_update_issue", "parentId"),
    ("ensemblr_linear_update_issue", "duplicateOf"),
    ("ensemblr_create_workspace", "source"),
    ("ensemblr_start_conversation", "worktree"),
    ("ensemblr_start_conversation", "worktreeName"),
    ("ensemblr_get_workspace_diff", "worktreeId"),
    ("ensemblr_start_terminal", "workspaceId"),
    ("ensemblr_list_run_scripts", "workspaceId"),
    ("ensemblr_stop_terminal", "workspaceId"),
    ("ensemblr_merge_pull_request", "workspaceId"),
    ("ensemblr_set_branch_name", "workspaceId"),
    ("ensemblr_start_review", "workspaceId"),
    ("ensemblr_recall_memory", "names"),
];

/// The arguments 0.2 requires that Ensemblr now takes left out: an
/// automation run's `createWorkspace` has no `projectId` to name (ADR 0251).
const RELAXED: [(&str, &str); 2] = [
    ("ensemblr_create_workspace", "projectId"),
    ("ensemblr_recall_memory", "query"),
];

/// The tools phase 21 added (ADR 0206): not in Ensemblr 0.2's reference.
const PHASE_21: [Op; 3] = [Op::ListWorktrees, Op::MergeWorktree, Op::DiscardWorktree];

/// The shared memory's tools, added in phase 36 beside 0.2's `recallMemory`
/// (ADR 0318).
const PHASE_36: [Op; 2] = [Op::SaveMemory, Op::DeleteMemory];

/// Kaneo tools added in phase 30, outside the frozen 0.2 contract.
const PHASE_30: [Op; 6] = [
    Op::KaneoListIssues,
    Op::KaneoGetIssue,
    Op::KaneoGetMetadata,
    Op::KaneoCreateComment,
    Op::KaneoCreateIssue,
    Op::KaneoUpdateIssue,
];

/// 0.2's `/invoke` ops that became tools.
const PROMOTED: [Op; 1] = [Op::GetLinkedIssue];

/// The arguments Ensemblr 0.2's reference gives `row`'s tool, with whether
/// each is required, adjusted for the additions and relaxations since.
fn expected(row: &Row) -> BTreeMap<String, bool> {
    let added = ADDED
        .iter()
        .filter(|(tool, _)| *tool == row.name)
        .map(|(_, arg)| ((*arg).to_owned(), false));
    row.args
        .iter()
        .map(|arg| {
            let relaxed = RELAXED
                .iter()
                .any(|(tool, name)| *tool == row.name && *name == arg.name);
            (arg.name.clone(), arg.required && !relaxed)
        })
        .chain(added)
        .collect()
}

#[test]
fn every_tool_and_argument_matches_ensemblr_0_2() {
    let fixture = fixture();
    let mut seen = Vec::new();
    for row in &fixture.tools {
        let op =
            Op::from_tool(&row.name).unwrap_or_else(|| panic!("{} isn't in the table", row.name));
        assert_eq!(arguments(op), expected(row), "{}", row.name);
        seen.push(op);
    }
    for row in &fixture.invoke {
        let op =
            Op::from_name(&row.name).unwrap_or_else(|| panic!("{} isn't in the table", row.name));
        assert_eq!(
            op.tool().is_some(),
            PROMOTED.contains(&op),
            "{} is served only over /invoke",
            row.name
        );
        assert_eq!(arguments(op), expected(row), "{}", row.name);
        seen.push(op);
    }
    seen.sort();
    seen.dedup();
    // The Ensemblr Bridge operations were added after 0.2.
    let ours: Vec<Op> = Op::ALL
        .into_iter()
        .filter(|op| {
            !op.def().withheld.has(Withheld::BRIDGE)
                && !PHASE_21.contains(op)
                && !PHASE_30.contains(op)
                && !PHASE_36.contains(op)
        })
        .collect();
    assert_eq!(seen, ours, "the table has ops the fixture lacks");
    assert_eq!(
        Op::ALL.len() - ours.len(),
        7 + PHASE_21.len() + PHASE_30.len() + PHASE_36.len()
    );
    assert_eq!(fixture.tools.len(), 51);
    assert_eq!(fixture.invoke.len(), 5);
}
