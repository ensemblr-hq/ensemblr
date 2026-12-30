//! The control-op lists are phase 12's §2.4 sets, exactly, and every op of
//! its catalogue (§2.2, §2.3) is placed in one of them.

use ensemblr_core::permission::RefuseReason;
use ensemblr_policy::control::{
    OpFacts, PLAN_ALLOWED, PLAN_BLOCKED, PLAN_CONDITIONAL, PLAN_DESCENDANT_BLOCKED, afk_denial,
    classified, plan_denial, plan_follow_up_denial,
};
use ensemblr_policy::{Role, Spelling};

/// Phase 12's 54 MCP ops less ADR 0141's three, its 5 served only over
/// `/invoke`, the Ensemblr Bridge's 6 (phase 13), phase 21's three Child
/// worktree tools and phase 36's two memory writes.
const CATALOGUE: [&str; 75] = [
    "spawnChatTab",
    "startConversation",
    "sendFollowUp",
    "waitForAgents",
    "notifyOrchestrator",
    "messageConcierge",
    "listModels",
    "closeTab",
    "startTerminal",
    "listRunScripts",
    "listSharedMemories",
    "stopTerminal",
    "writeTerminal",
    "readTerminalOutput",
    "runQueued",
    "waitForJob",
    "cancelJob",
    "openTab",
    "focusTab",
    "focusDockTab",
    "focusPanel",
    "focusWorkspace",
    "createWorkspace",
    "setWorkspaceStatus",
    "mergePullRequest",
    "getWorkspaceStatus",
    "listProjects",
    "listWorkspaces",
    "listWorktrees",
    "mergeWorktree",
    "discardWorktree",
    "listTabs",
    "listTerminals",
    "setName",
    "setBranchName",
    "setSummary",
    "getConversationStatus",
    "getLastMessage",
    "readConversation",
    "getWorkspaceDiff",
    "getDiffComments",
    "addDiffComments",
    "resolveDiffComments",
    "startReview",
    "linearListIssues",
    "kaneoListIssues",
    "linearGetIssue",
    "kaneoGetIssue",
    "linearGetMetadata",
    "kaneoGetMetadata",
    "linearCreateComment",
    "kaneoCreateComment",
    "linearCreateIssue",
    "kaneoCreateIssue",
    "linearUpdateIssue",
    "kaneoUpdateIssue",
    "saveMemory",
    "recallMemory",
    "deleteMemory",
    "getAppSettings",
    "updateAppSettings",
    "askUserQuestion",
    "exitPlanMode",
    "getSessionBrief",
    "checkPlanModeTool",
    "reportToolInventory",
    "redactText",
    "getLinkedIssue",
    "mintConciergeToken",
    "releaseConciergeToken",
    "takeConciergeMessages",
    "approveConciergeSettings",
    "renewConciergeToken",
    "exchangeUpdates",
    "listConciergeProjects",
];

fn sorted(list: &[&'static str]) -> Vec<&'static str> {
    let mut list = list.to_vec();
    list.sort_unstable();
    list
}

#[test]
fn the_control_lists_are_the_plans() {
    assert_eq!(
        sorted(PLAN_BLOCKED),
        sorted(&[
            "startTerminal",
            "saveMemory",
            "deleteMemory",
            "writeTerminal",
            "resolveDiffComments",
            "runQueued",
            "mergePullRequest",
            "mergeWorktree",
            "discardWorktree",
            "linearCreateIssue",
            "kaneoCreateIssue",
            "linearUpdateIssue",
            "kaneoUpdateIssue",
            "startReview",
        ])
    );
    assert_eq!(
        sorted(PLAN_DESCENDANT_BLOCKED),
        ["askUserQuestion", "exitPlanMode"]
    );
    assert_eq!(
        sorted(PLAN_CONDITIONAL),
        ["sendFollowUp", "startConversation"]
    );

    let mut placed: Vec<&str> = [
        PLAN_BLOCKED,
        PLAN_DESCENDANT_BLOCKED,
        PLAN_CONDITIONAL,
        PLAN_ALLOWED,
    ]
    .concat();
    placed.sort_unstable();
    let before = placed.len();
    placed.dedup();
    assert_eq!(placed.len(), before, "an op is in two lists");
    assert_eq!(placed, sorted(&CATALOGUE));
    assert!(CATALOGUE.iter().all(|op| classified(op)));
    assert!(!classified("spawnSwarm"));
}

#[test]
fn plan_mode_refuses_by_role_and_by_what_the_op_asks() {
    let facts = OpFacts::default();
    let code = |op: &str, role: Role, facts: &OpFacts| {
        plan_denial(op, role, facts, Spelling::Mcp).map(|refusal| refusal.code)
    };

    assert_eq!(
        code("runQueued", Role::Root, &facts),
        Some(RefuseReason::PlanMode)
    );
    assert_eq!(
        code("runQueued", Role::Manager, &facts),
        Some(RefuseReason::Descendant)
    );
    assert_eq!(code("exitPlanMode", Role::Root, &facts), None);
    assert_eq!(
        code("exitPlanMode", Role::Manager, &facts),
        Some(RefuseReason::Descendant)
    );
    assert_eq!(
        code("askUserQuestion", Role::Leaf, &facts),
        Some(RefuseReason::Descendant)
    );
    assert_eq!(code("startConversation", Role::Root, &facts), None);
    assert_eq!(code("startConversation", Role::Manager, &facts), None);
    assert_eq!(
        code("startConversation", Role::Leaf, &facts),
        Some(RefuseReason::Descendant)
    );
    assert_eq!(
        code("sendFollowUp", Role::Leaf, &facts),
        Some(RefuseReason::Descendant)
    );
    let peer = OpFacts {
        peer: true,
        ..facts
    };
    assert_eq!(
        code("startConversation", Role::Root, &peer),
        Some(RefuseReason::PlanMode)
    );
    let cutting = OpFacts {
        new_worktree: true,
        ..facts
    };
    assert_eq!(
        code("startConversation", Role::Root, &cutting),
        Some(RefuseReason::PlanMode)
    );
    assert_eq!(code("startConversation", Role::Root, &facts), None);
    let planning = OpFacts {
        target_planning: true,
        ..facts
    };
    assert_eq!(code("sendFollowUp", Role::Root, &planning), None);
    assert_eq!(
        code("sendFollowUp", Role::Root, &facts),
        Some(RefuseReason::PlanMode)
    );
    assert!(plan_follow_up_denial(true).is_none());
    assert_eq!(code("listTabs", Role::Leaf, &facts), None);
    assert_eq!(
        code("spawnSwarm", Role::Root, &facts),
        Some(RefuseReason::PlanMode)
    );

    let refusal = plan_denial("runQueued", Role::Root, &facts, Spelling::Bare).unwrap();
    assert!(
        refusal.message.contains("`ensemblr_run_queued`"),
        "{}",
        refusal.message
    );
    assert!(
        refusal.message.contains("`ensemblr_exit_plan_mode`"),
        "{}",
        refusal.message
    );
}

#[test]
fn afk_refuses_questions_merges_peers_frontier_models_and_waiting() {
    let facts = OpFacts::default();
    let code = |op: &str, facts: &OpFacts| afk_denial(op, facts).map(|refusal| refusal.code);

    // AFK may cut, merge and discard worktrees (ADR 0205).
    let cutting = OpFacts {
        new_worktree: true,
        ..facts
    };
    for op in ["startConversation", "mergeWorktree", "discardWorktree"] {
        assert_eq!(code(op, &cutting), None, "{op}");
    }

    assert_eq!(code("askUserQuestion", &facts), Some(RefuseReason::Afk));
    assert_eq!(
        code("mergePullRequest", &facts),
        Some(RefuseReason::AfkHistory)
    );
    for facts in [
        OpFacts {
            peer: true,
            ..facts
        },
        OpFacts {
            frontier_model: true,
            ..facts
        },
        OpFacts {
            afk_wait: true,
            ..facts
        },
    ] {
        assert_eq!(
            code("startConversation", &facts),
            Some(RefuseReason::Afk),
            "{facts:?}"
        );
    }
    assert_eq!(code("startConversation", &facts), None);
    assert_eq!(code("runQueued", &facts), None);
}
