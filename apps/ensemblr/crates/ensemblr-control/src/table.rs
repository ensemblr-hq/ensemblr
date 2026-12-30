//! The one table (phase 12's §2.2–2.4, ADR 0111): for every op its names,
//! its gate, who it is withheld from and whether it blocks. The MCP tool
//! list, `/invoke` dispatch, the policy and the conformance test all read
//! it; `decide` (Builder B) folds it with the caller and the moment. Data
//! only: the lead's, frozen.

use crate::op::Op;

/// What an op does, against the Permission mode (phase 12's §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Access {
    /// `R`: allowed in every mode, and may span Workspaces.
    Read,
    /// `W`: follows the Workspace's Permission mode and acts only on the
    /// caller's own Workspace.
    Write,
    /// `C`: changes the app's settings, so it always confirms.
    Settings,
    /// `P`: submits a plan; allowed, but confirms under Read only.
    Plan,
    /// `M`: writes the shared memory: it asks nothing, and Read only
    /// refuses it.
    Memory,
}

/// An op's gate: its [`Access`] and the budgets it spends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Gate {
    /// Read, write, settings or plan.
    pub access: Access,
    /// `S`: spends the spawn budget (depth, lifetime, rate).
    pub spawn: bool,
    /// `T`: spends the terminal budget (open, starts a minute).
    pub terminal: bool,
    /// `Q`: spends the compute queue's budget (unfinished, enqueues a
    /// minute).
    pub queue: bool,
}

impl Gate {
    const fn of(access: Access) -> Self {
        Self {
            access,
            spawn: false,
            terminal: false,
            queue: false,
        }
    }

    /// `R`.
    pub const R: Self = Self::of(Access::Read);
    /// `W`.
    pub const W: Self = Self::of(Access::Write);
    /// `W S`.
    pub const WS: Self = Self {
        spawn: true,
        ..Self::W
    };
    /// `W T`.
    pub const WT: Self = Self {
        terminal: true,
        ..Self::W
    };
    /// `W Q`.
    pub const WQ: Self = Self {
        queue: true,
        ..Self::W
    };
    /// `C`.
    pub const C: Self = Self::of(Access::Settings);
    /// `P`.
    pub const P: Self = Self::of(Access::Plan);
    /// `M`.
    pub const M: Self = Self::of(Access::Memory);
}

/// Who an op is withheld from: left out of their tool list and refused at
/// dispatch with `denied-scope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Withheld(u16);

impl Withheld {
    /// Withheld from nobody.
    pub const NONE: Self = Self(0);
    /// `sub`: every descendant, at depth 1 and 2.
    pub const SUB: Self = Self(1);
    /// `leaf`: a descendant at depth 2 (or one whose lineage isn't proven).
    pub const LEAF: Self = Self(1 << 1);
    /// `noTab`: a caller with no chat tab (a Workspace terminal, the
    /// Concierge).
    pub const NO_TAB: Self = Self(1 << 3);
    /// `ws`: every Workspace agent; the op is the Concierge's alone.
    pub const WORKSPACE: Self = Self(1 << 4);
    /// `conc`: the Concierge.
    pub const CONCIERGE: Self = Self(1 << 5);
    /// `nat`: a root that delegates through its Harness's own sub-agents.
    pub const NATIVE: Self = Self(1 << 6);
    /// `noMemory`: a caller with no part in the shared memory.
    pub const NO_MEMORY: Self = Self(1 << 7);
    /// `noSave`: a caller who only recalls what is remembered.
    pub const NO_SAVE: Self = Self(1 << 2);
    /// `bridge`: everyone but the Concierge Bridge's token, which holds
    /// these ops and nothing else (ADR 0124).
    pub const BRIDGE: Self = Self(1 << 8);

    /// Both sets.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether `flag` is in the set.
    #[must_use]
    pub const fn has(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0 && flag.0 != 0
    }
}

/// One op's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolDef {
    /// The op.
    pub op: Op,
    /// Its name as `/invoke` takes it, camelCase.
    pub name: &'static str,
    /// Its MCP tool; `None` for an op served only over `/invoke`.
    pub tool: Option<&'static str>,
    /// Its gate.
    pub gate: Gate,
    /// Who it is withheld from.
    pub withheld: Withheld,
    /// One of the six blocking ops: no dispatch deadline, and SSE
    /// heartbeats on `/mcp`.
    pub blocking: bool,
}

const fn row(
    op: Op,
    name: &'static str,
    tool: &'static str,
    gate: Gate,
    withheld: Withheld,
) -> ToolDef {
    ToolDef {
        op,
        name,
        tool: Some(tool),
        gate,
        withheld,
        blocking: false,
    }
}

const fn blocking(def: ToolDef) -> ToolDef {
    ToolDef {
        blocking: true,
        ..def
    }
}

const fn invoke(op: Op, name: &'static str) -> ToolDef {
    ToolDef {
        op,
        name,
        tool: None,
        gate: Gate::R,
        withheld: Withheld::NONE,
        blocking: false,
    }
}

/// One of the Ensemblr Bridge's operations (ADR 0124 and ADR 0126): `/invoke` only, a
/// read whose wait stays under the deadline, the Bridge token's alone.
const fn bridge(op: Op, name: &'static str) -> ToolDef {
    ToolDef {
        withheld: Withheld::BRIDGE,
        ..invoke(op, name)
    }
}

const SUB: Withheld = Withheld::SUB;
const LEAF: Withheld = Withheld::LEAF;
const NO_TAB: Withheld = Withheld::NO_TAB;
const WS: Withheld = Withheld::WORKSPACE;
const CONC: Withheld = Withheld::CONCIERGE;
const NAT: Withheld = Withheld::NATIVE;
const NO_MEMORY: Withheld = Withheld::NO_MEMORY;
const NO_SAVE: Withheld = Withheld::NO_SAVE;
const NONE: Withheld = Withheld::NONE;

/// Every op's row, indexed by `Op as usize`.
pub static TOOLS: [ToolDef; 75] = [
    row(
        Op::SpawnChatTab,
        "spawnChatTab",
        "ensemblr_spawn_chat_tab",
        Gate::WS,
        SUB.and(CONC).and(NAT),
    ),
    blocking(row(
        Op::StartConversation,
        "startConversation",
        "ensemblr_start_conversation",
        Gate::WS,
        LEAF.and(NAT),
    )),
    blocking(row(
        Op::SendFollowUp,
        "sendFollowUp",
        "ensemblr_send_follow_up",
        Gate::W,
        LEAF.and(NAT),
    )),
    blocking(row(
        Op::WaitForAgents,
        "waitForAgents",
        "ensemblr_wait_for_agents",
        Gate::R,
        LEAF.and(NAT),
    )),
    row(
        Op::NotifyOrchestrator,
        "notifyOrchestrator",
        "ensemblr_notify_orchestrator",
        Gate::R,
        CONC,
    ),
    row(
        Op::MessageConcierge,
        "messageConcierge",
        "ensemblr_message_concierge",
        Gate::W,
        SUB.and(CONC),
    ),
    row(
        Op::ListModels,
        "listModels",
        "ensemblr_list_models",
        Gate::R,
        LEAF,
    ),
    row(
        Op::CloseTab,
        "closeTab",
        "ensemblr_close_tab",
        Gate::W,
        LEAF,
    ),
    row(
        Op::StartTerminal,
        "startTerminal",
        "ensemblr_start_terminal",
        Gate::WT,
        NONE,
    ),
    row(
        Op::ListRunScripts,
        "listRunScripts",
        "ensemblr_list_run_scripts",
        Gate::R,
        NONE,
    ),
    row(
        Op::StopTerminal,
        "stopTerminal",
        "ensemblr_stop_terminal",
        Gate::W,
        NONE,
    ),
    row(
        Op::WriteTerminal,
        "writeTerminal",
        "ensemblr_write_terminal",
        Gate::W,
        CONC,
    ),
    row(
        Op::ReadTerminalOutput,
        "readTerminalOutput",
        "ensemblr_read_terminal_output",
        Gate::R,
        NONE,
    ),
    blocking(row(
        Op::RunQueued,
        "runQueued",
        "ensemblr_run_queued",
        Gate::WQ,
        CONC,
    )),
    blocking(row(
        Op::WaitForJob,
        "waitForJob",
        "ensemblr_wait_for_job",
        Gate::R,
        CONC,
    )),
    row(
        Op::CancelJob,
        "cancelJob",
        "ensemblr_cancel_job",
        Gate::W,
        CONC,
    ),
    row(
        Op::OpenTab,
        "openTab",
        "ensemblr_open_tab",
        Gate::WS,
        CONC.and(SUB),
    ),
    row(
        Op::FocusTab,
        "focusTab",
        "ensemblr_focus_tab",
        Gate::W,
        NONE,
    ),
    row(
        Op::FocusDockTab,
        "focusDockTab",
        "ensemblr_focus_dock_tab",
        Gate::W,
        NONE,
    ),
    row(
        Op::FocusPanel,
        "focusPanel",
        "ensemblr_focus_panel",
        Gate::W,
        NONE,
    ),
    row(
        Op::FocusWorkspace,
        "focusWorkspace",
        "ensemblr_focus_workspace",
        Gate::W,
        WS,
    ),
    row(
        Op::CreateWorkspace,
        "createWorkspace",
        "ensemblr_create_workspace",
        Gate::WS,
        WS,
    ),
    row(
        Op::SetWorkspaceStatus,
        "setWorkspaceStatus",
        "ensemblr_set_workspace_status",
        Gate::W,
        SUB,
    ),
    row(
        Op::MergePullRequest,
        "mergePullRequest",
        "ensemblr_merge_pull_request",
        Gate::W,
        SUB,
    ),
    row(
        Op::GetWorkspaceStatus,
        "getWorkspaceStatus",
        "ensemblr_get_workspace_status",
        Gate::R,
        NONE,
    ),
    row(
        Op::ListProjects,
        "listProjects",
        "ensemblr_list_projects",
        Gate::R,
        WS,
    ),
    row(
        Op::ListWorkspaces,
        "listWorkspaces",
        "ensemblr_list_workspaces",
        Gate::R,
        NONE,
    ),
    row(
        Op::ListWorktrees,
        "listWorktrees",
        "ensemblr_list_worktrees",
        Gate::R,
        CONC,
    ),
    row(
        Op::MergeWorktree,
        "mergeWorktree",
        "ensemblr_merge_worktree",
        Gate::W,
        SUB.and(CONC),
    ),
    row(
        Op::DiscardWorktree,
        "discardWorktree",
        "ensemblr_discard_worktree",
        Gate::W,
        SUB.and(CONC),
    ),
    row(
        Op::ListTabs,
        "listTabs",
        "ensemblr_list_tabs",
        Gate::R,
        NONE,
    ),
    row(
        Op::ListTerminals,
        "listTerminals",
        "ensemblr_list_terminals",
        Gate::R,
        NONE,
    ),
    row(
        Op::SetName,
        "setName",
        "ensemblr_set_name",
        Gate::W,
        NO_TAB.and(CONC),
    ),
    row(
        Op::SetBranchName,
        "setBranchName",
        "ensemblr_set_branch_name",
        Gate::W,
        SUB,
    ),
    row(
        Op::SetSummary,
        "setSummary",
        "ensemblr_set_summary",
        Gate::W,
        NO_TAB.and(CONC),
    ),
    row(
        Op::GetConversationStatus,
        "getConversationStatus",
        "ensemblr_get_conversation_status",
        Gate::R,
        NONE,
    ),
    row(
        Op::GetLastMessage,
        "getLastMessage",
        "ensemblr_get_last_message",
        Gate::R,
        NONE,
    ),
    row(
        Op::ReadConversation,
        "readConversation",
        "ensemblr_read_conversation",
        Gate::R,
        NONE,
    ),
    row(
        Op::GetWorkspaceDiff,
        "getWorkspaceDiff",
        "ensemblr_get_workspace_diff",
        Gate::R,
        NONE,
    ),
    row(
        Op::GetDiffComments,
        "getDiffComments",
        "ensemblr_get_diff_comments",
        Gate::R,
        NONE,
    ),
    row(
        Op::AddDiffComments,
        "addDiffComments",
        "ensemblr_add_diff_comments",
        Gate::W,
        NONE,
    ),
    row(
        Op::ResolveDiffComments,
        "resolveDiffComments",
        "ensemblr_resolve_diff_comments",
        Gate::W,
        NONE,
    ),
    row(
        Op::StartReview,
        "startReview",
        "ensemblr_start_review",
        Gate::WS,
        SUB.and(NAT),
    ),
    row(
        Op::LinearListIssues,
        "linearListIssues",
        "ensemblr_linear_list_issues",
        Gate::R,
        NONE,
    ),
    row(
        Op::LinearGetIssue,
        "linearGetIssue",
        "ensemblr_linear_get_issue",
        Gate::R,
        NONE,
    ),
    row(
        Op::LinearGetMetadata,
        "linearGetMetadata",
        "ensemblr_linear_get_metadata",
        Gate::R,
        NONE,
    ),
    row(
        Op::LinearCreateComment,
        "linearCreateComment",
        "ensemblr_linear_create_comment",
        Gate::W,
        SUB,
    ),
    row(
        Op::LinearCreateIssue,
        "linearCreateIssue",
        "ensemblr_linear_create_issue",
        Gate::W,
        SUB,
    ),
    row(
        Op::LinearUpdateIssue,
        "linearUpdateIssue",
        "ensemblr_linear_update_issue",
        Gate::W,
        SUB,
    ),
    row(
        Op::KaneoListIssues,
        "kaneoListIssues",
        "ensemblr_kaneo_list_issues",
        Gate::R,
        NONE,
    ),
    row(
        Op::KaneoGetIssue,
        "kaneoGetIssue",
        "ensemblr_kaneo_get_issue",
        Gate::R,
        NONE,
    ),
    row(
        Op::KaneoGetMetadata,
        "kaneoGetMetadata",
        "ensemblr_kaneo_get_metadata",
        Gate::R,
        NONE,
    ),
    row(
        Op::KaneoCreateComment,
        "kaneoCreateComment",
        "ensemblr_kaneo_create_comment",
        Gate::W,
        NONE,
    ),
    row(
        Op::KaneoCreateIssue,
        "kaneoCreateIssue",
        "ensemblr_kaneo_create_issue",
        Gate::W,
        SUB,
    ),
    row(
        Op::KaneoUpdateIssue,
        "kaneoUpdateIssue",
        "ensemblr_kaneo_update_issue",
        Gate::W,
        SUB,
    ),
    row(
        Op::SaveMemory,
        "saveMemory",
        "ensemblr_save_memory",
        Gate::M,
        NO_MEMORY.and(NO_SAVE),
    ),
    row(
        Op::RecallMemory,
        "recallMemory",
        "ensemblr_recall_memory",
        Gate::R,
        NO_MEMORY,
    ),
    row(
        Op::DeleteMemory,
        "deleteMemory",
        "ensemblr_delete_memory",
        Gate::M,
        NO_MEMORY.and(NO_SAVE),
    ),
    row(
        Op::GetAppSettings,
        "getAppSettings",
        "ensemblr_get_app_settings",
        Gate::R,
        WS,
    ),
    row(
        Op::UpdateAppSettings,
        "updateAppSettings",
        "ensemblr_update_app_settings",
        Gate::C,
        WS,
    ),
    blocking(row(
        Op::AskUserQuestion,
        "askUserQuestion",
        "ensemblr_ask_user_question",
        Gate::R,
        NO_TAB.and(SUB),
    )),
    row(
        Op::ExitPlanMode,
        "exitPlanMode",
        "ensemblr_exit_plan_mode",
        Gate::P,
        NO_TAB.and(SUB).and(CONC),
    ),
    invoke(Op::GetSessionBrief, "getSessionBrief"),
    invoke(Op::CheckPlanModeTool, "checkPlanModeTool"),
    invoke(Op::ReportToolInventory, "reportToolInventory"),
    invoke(Op::RedactText, "redactText"),
    row(
        Op::GetLinkedIssue,
        "getLinkedIssue",
        "ensemblr_get_linked_issue",
        Gate::R,
        CONC,
    ),
    bridge(Op::MintConciergeToken, ensemblr_bridge::ops::MINT),
    bridge(Op::ReleaseConciergeToken, ensemblr_bridge::ops::RELEASE),
    bridge(Op::TakeConciergeMessages, ensemblr_bridge::ops::TAKE),
    bridge(
        Op::ApproveConciergeSettings,
        ensemblr_bridge::ops::APPROVE_SETTINGS,
    ),
    bridge(Op::RenewConciergeToken, ensemblr_bridge::ops::RENEW),
    bridge(Op::ExchangeUpdates, ensemblr_bridge::ops::EXCHANGE_UPDATES),
    bridge(
        Op::ListConciergeProjects,
        ensemblr_bridge::ops::LIST_PROJECTS,
    ),
    bridge(Op::ListSharedMemories, ensemblr_bridge::ops::LIST_MEMORIES),
];

/// The ops a set's flag marks, in table order.
pub fn withheld_by(flag: Withheld) -> impl Iterator<Item = Op> {
    TOOLS
        .iter()
        .filter(move |def| def.withheld.has(flag))
        .map(|def| def.op)
}

#[cfg(test)]
mod tests {
    use ensemblr_policy::control::classified;

    use super::{Gate, TOOLS, Withheld, withheld_by};
    use crate::op::Op;

    fn names(flag: Withheld) -> Vec<&'static str> {
        withheld_by(flag).map(Op::name).collect()
    }

    #[test]
    fn each_row_sits_at_its_ops_index_and_spells_its_tool() {
        for (index, def) in TOOLS.iter().enumerate() {
            assert_eq!(def.op as usize, index, "{}", def.name);
            assert_eq!(Op::ALL[index], def.op);
            let Some(tool) = def.tool else { continue };
            let mut snake = String::from("ensemblr_");
            for letter in def.name.chars() {
                if letter.is_ascii_uppercase() {
                    snake.push('_');
                }
                snake.push(letter.to_ascii_lowercase());
            }
            assert_eq!(tool, snake);
            assert_eq!(Op::from_tool(tool), Some(def.op));
            assert_eq!(Op::from_name(def.name), Some(def.op));
            assert_eq!(
                serde_json::to_value(def.op).ok(),
                Some(serde_json::Value::from(def.name))
            );
        }
        assert_eq!(TOOLS.iter().filter(|def| def.tool.is_some()).count(), 63);
    }

    #[test]
    fn every_op_is_placed_for_plan_mode() {
        for def in &TOOLS {
            assert!(classified(def.name), "{} isn't classified", def.name);
        }
    }

    #[test]
    fn the_sets_are_the_plans() {
        let leaf: Vec<_> = withheld_by(Withheld::SUB)
            .chain(withheld_by(Withheld::LEAF))
            .collect();
        // Sub-agents hold the terminal ops (ADR 0177).
        assert_eq!(leaf.len(), 21);
        assert_eq!(names(Withheld::SUB).len(), 16);
        assert_eq!(
            names(Withheld::LEAF),
            [
                "startConversation",
                "sendFollowUp",
                "waitForAgents",
                "listModels",
                "closeTab"
            ]
        );
        assert_eq!(
            names(Withheld::NO_TAB),
            ["setName", "setSummary", "askUserQuestion", "exitPlanMode"]
        );
        assert_eq!(
            names(Withheld::NATIVE),
            [
                "spawnChatTab",
                "startConversation",
                "sendFollowUp",
                "waitForAgents",
                "startReview"
            ]
        );
        assert_eq!(
            names(Withheld::WORKSPACE),
            [
                "focusWorkspace",
                "createWorkspace",
                "listProjects",
                "getAppSettings",
                "updateAppSettings"
            ]
        );
        assert_eq!(
            names(Withheld::NO_MEMORY),
            ["saveMemory", "recallMemory", "deleteMemory"]
        );
        assert_eq!(names(Withheld::NO_SAVE), ["saveMemory", "deleteMemory"]);
        assert_eq!(
            names(Withheld::BRIDGE),
            [
                "mintConciergeToken",
                "releaseConciergeToken",
                "takeConciergeMessages",
                "approveConciergeSettings",
                "renewConciergeToken",
                "exchangeUpdates",
                "listConciergeProjects",
                "listSharedMemories"
            ]
        );
        let spawns: Vec<_> = TOOLS
            .iter()
            .filter(|def| def.gate.spawn)
            .map(|def| def.name)
            .collect();
        assert_eq!(
            spawns,
            [
                "spawnChatTab",
                "startConversation",
                "openTab",
                "createWorkspace",
                "startReview"
            ]
        );
        let blocking: Vec<_> = TOOLS
            .iter()
            .filter(|def| def.blocking)
            .map(|def| def.name)
            .collect();
        assert_eq!(
            blocking,
            [
                "startConversation",
                "sendFollowUp",
                "waitForAgents",
                "runQueued",
                "waitForJob",
                "askUserQuestion"
            ]
        );
        assert_eq!(Op::StartTerminal.def().gate, Gate::WT);
        assert_eq!(Op::RunQueued.def().gate, Gate::WQ);
    }

    #[test]
    fn the_concierge_holds_back_fifteen() {
        // Phase 13's linked Projects open the run and setup scripts, stopping
        // a terminal, naming a branch, a review and a merge to the Concierge.
        assert_eq!(
            names(Withheld::CONCIERGE),
            [
                "spawnChatTab",
                "notifyOrchestrator",
                "messageConcierge",
                "writeTerminal",
                "runQueued",
                "waitForJob",
                "cancelJob",
                "openTab",
                "listWorktrees",
                "mergeWorktree",
                "discardWorktree",
                "setName",
                "setSummary",
                "exitPlanMode",
                "getLinkedIssue"
            ]
        );
    }

    #[test]
    fn the_bridge_ops_are_named_as_the_wire_names_them() {
        let wire = [
            (Op::MintConciergeToken, ensemblr_bridge::ops::MINT),
            (Op::ReleaseConciergeToken, ensemblr_bridge::ops::RELEASE),
            (Op::TakeConciergeMessages, ensemblr_bridge::ops::TAKE),
            (
                Op::ApproveConciergeSettings,
                ensemblr_bridge::ops::APPROVE_SETTINGS,
            ),
            (Op::RenewConciergeToken, ensemblr_bridge::ops::RENEW),
            (Op::ExchangeUpdates, ensemblr_bridge::ops::EXCHANGE_UPDATES),
            (
                Op::ListConciergeProjects,
                ensemblr_bridge::ops::LIST_PROJECTS,
            ),
            (Op::ListSharedMemories, ensemblr_bridge::ops::LIST_MEMORIES),
        ];
        for (op, name) in wire {
            let def = op.def();
            assert_eq!(def.name, name);
            assert_eq!(Op::from_name(name), Some(op));
            assert_eq!(def.tool, None, "{name} is served only over /invoke");
            assert_eq!(def.gate, Gate::R);
            assert!(!def.blocking, "{name}'s wait stays under the deadline");
            assert_eq!(def.withheld, Withheld::BRIDGE);
        }
    }
}
