//! Which control-layer operations Plan Mode and AFK refuse (Ensemblr 0.2
//! ADR 0044 §4, 0060; phase 12's §2.4), as data phase 12's `decide`
//! consumes. Ops are named in camelCase, as the control layer names them.
//!
//! A descendant's denials carry their own reason: the shared escape hatch
//! tells the caller to submit a plan, which a descendant can't.
//! [`classified`] lets phase 12's table test fail until a new op is placed,
//! so a spawn-shaped op can't default to allowed: [`plan_denial`] refuses
//! an op it doesn't know.

use ensemblr_core::permission::RefuseReason;

use crate::gate::{Refusal, Role, Spelling};
use crate::reason;

/// Refused for every planning caller.
pub const PLAN_BLOCKED: &[&str] = &[
    "startTerminal",
    "writeTerminal",
    "resolveDiffComments",
    "runQueued",
    "mergePullRequest",
    "mergeWorktree",
    "discardWorktree",
    "linearCreateIssue",
    "linearUpdateIssue",
    "kaneoCreateIssue",
    "kaneoUpdateIssue",
    "startReview",
    "saveMemory",
    "deleteMemory",
];

/// Refused for a planning descendant (a Manager or a Leaf). A depth-2
/// Leaf is also refused `startConversation` and `sendFollowUp`.
pub const PLAN_DESCENDANT_BLOCKED: &[&str] = &["exitPlanMode", "askUserQuestion"];

/// Allowed for a planning caller only on a condition: `sendFollowUp` when
/// its target is itself planning, and `startConversation` without `peer`,
/// which spawns a planning child.
pub const PLAN_CONDITIONAL: &[&str] = &["sendFollowUp", "startConversation"];

/// Every other op of phase 12's catalogue (§2.2, §2.3) and the Ensemblr
/// Bridge's operations: allowed while planning, by the Permission
/// mode's own rules.
pub const PLAN_ALLOWED: &[&str] = &[
    "spawnChatTab",
    "waitForAgents",
    "notifyOrchestrator",
    "messageConcierge",
    "listModels",
    "closeTab",
    "listRunScripts",
    "stopTerminal",
    "readTerminalOutput",
    "waitForJob",
    "cancelJob",
    "openTab",
    "focusTab",
    "focusDockTab",
    "focusPanel",
    "focusWorkspace",
    "createWorkspace",
    "setWorkspaceStatus",
    "getWorkspaceStatus",
    "listProjects",
    "listWorkspaces",
    "listWorktrees",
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
    "linearListIssues",
    "linearGetIssue",
    "linearGetMetadata",
    "linearCreateComment",
    "kaneoListIssues",
    "kaneoGetIssue",
    "kaneoGetMetadata",
    "kaneoCreateComment",
    "recallMemory",
    "getAppSettings",
    "updateAppSettings",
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
    "listSharedMemories",
];

/// What an op's arguments say, as far as the denials care.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent argument of the op, as phase 12 reads it"
)]
pub struct OpFacts {
    /// `startConversation` with `peer`.
    pub peer: bool,
    /// A spawn that names a frontier model.
    pub frontier_model: bool,
    /// `sendFollowUp`'s target is itself planning.
    pub target_planning: bool,
    /// `wait` asked together with `afkMode`.
    pub afk_wait: bool,
    /// `startConversation` with `worktree: "new"`, which cuts a Child
    /// worktree: a write, where a spawn alone is not (ADR 0206).
    pub new_worktree: bool,
}

/// The op `op` (camelCase) as the tool a caller holds:
/// `sendFollowUp` → `ensemblr_send_follow_up` in `spelling`.
fn tool(op: &str, spelling: Spelling) -> String {
    spelling.tool(&snake(op).collect::<String>())
}

/// `op` (`sendFollowUp`) in snake case (`send_follow_up`), as its tool
/// names it.
fn snake(op: &str) -> impl Iterator<Item = char> + '_ {
    op.chars().flat_map(|letter| {
        let skip = usize::from(!letter.is_ascii_uppercase());
        ['_', letter.to_ascii_lowercase()].into_iter().skip(skip)
    })
}

/// Whether `name` (`send_follow_up`) is the tool of a placed op: what a
/// bare `ensemblr_<name>` must be to count as a control tool.
pub(crate) fn placed_tool(name: &str) -> bool {
    LISTS
        .iter()
        .flat_map(|list| list.iter())
        .any(|op| snake(op).eq(name.chars()))
}

/// The refusal of `op` for a planning caller of `role`, if Plan Mode
/// refuses it; an op none of the lists places is refused too.
#[must_use]
pub fn plan_denial(op: &str, role: Role, facts: &OpFacts, spelling: Spelling) -> Option<Refusal> {
    let named = tool(op, spelling);
    let descendant = |cause: String| Refusal {
        code: RefuseReason::Descendant,
        message: format!("{cause} {}", reason::DESCENDANT),
    };
    let planning = |cause: String| {
        if role == Role::Root {
            Refusal {
                code: RefuseReason::PlanMode,
                message: format!("{cause} {}", crate::gate::escape_hatch(spelling)),
            }
        } else {
            descendant(cause)
        }
    };
    if role != Role::Root && PLAN_DESCENDANT_BLOCKED.contains(&op) {
        return Some(descendant(format!("`{named}` is the planning root's.")));
    }
    if role == Role::Leaf && matches!(op, "startConversation" | "sendFollowUp") {
        return Some(descendant(format!(
            "`{named}` isn't open to an investigator at the bottom of the tree."
        )));
    }
    if PLAN_BLOCKED.contains(&op) {
        return Some(planning(format!(
            "`{named}` changes the workspace or starts work outside the plan."
        )));
    }
    match op {
        "startConversation" if facts.peer => Some(planning(format!(
            "`{named}` with `peer` starts a conversation that isn't planning."
        ))),
        "startConversation" if facts.new_worktree => Some(planning(format!(
            "`{named}` with `worktree: \"new\"` cuts a worktree, which changes the workspace."
        ))),
        "sendFollowUp" => plan_follow_up_denial(facts.target_planning),
        _ if !classified(op) => Some(planning(format!(
            "Ensemblr doesn't know `{named}`, so it can't vouch for it while planning."
        ))),
        _ => None,
    }
}

/// The refusal of `sendFollowUp` from a planning caller: none when its
/// target is planning too.
#[must_use]
pub fn plan_follow_up_denial(target_planning: bool) -> Option<Refusal> {
    (!target_planning).then(|| Refusal {
        code: RefuseReason::PlanMode,
        message: "Plan Mode is on, and a follow-up may go only to a conversation that is \
                  planning too, so that nothing changes before the user approves a plan. Send \
                  it to a planning conversation, or keep planning."
            .to_owned(),
    })
}

/// The refusal of `op` while AFK is on: a peer spawn, a named
/// frontier-model spawn, `mergePullRequest`, `askUserQuestion`, and `wait`
/// with `afkMode`. The commands `runQueued` and `writeTerminal` carry are the
/// handlers' to judge, with [`Refusal::afk_history`], since a typed line may
/// arrive in pieces.
#[must_use]
pub fn afk_denial(op: &str, facts: &OpFacts) -> Option<Refusal> {
    let afk = |message: &str| {
        Some(Refusal {
            code: RefuseReason::Afk,
            message: message.to_owned(),
        })
    };
    match op {
        "askUserQuestion" => afk(reason::AFK_QUESTION),
        "mergePullRequest" => Some(Refusal {
            code: RefuseReason::AfkHistory,
            message: format!("Merging is the user's. {}", reason::AFK_HISTORY),
        }),
        _ if facts.peer => afk(
            "The user is away (AFK is on), and a peer conversation needs their confirmation. \
             Start a sub-agent instead, or leave it for the user and say so in your report.",
        ),
        _ if facts.frontier_model => afk(
            "The user is away (AFK is on), and a frontier model needs their confirmation. Pick \
             another model, or leave the model unnamed.",
        ),
        _ if facts.afk_wait => afk(
            "A conversation started with `afkMode` runs on its own, so it can't be waited on: \
             start it without `wait` and check on it later.",
        ),
        _ => None,
    }
}

/// Whether `op` is placed: in one of the lists above, or in the list of
/// ops Plan Mode allows.
#[must_use]
pub fn classified(op: &str) -> bool {
    LISTS.iter().any(|list| list.contains(&op))
}

/// Every list an op can be placed in.
const LISTS: [&[&str]; 4] = [
    PLAN_BLOCKED,
    PLAN_DESCENDANT_BLOCKED,
    PLAN_CONDITIONAL,
    PLAN_ALLOWED,
];
