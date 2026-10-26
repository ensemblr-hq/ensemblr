//! Which control-layer operations Plan Mode and AFK refuse (Ensemblr 0.2
//! ADR 0044 §4, 0060; phase 12's §2.4), as data phase 12's `decide`
//! consumes. Ops are named in camelCase, as the control layer names them.
//!
//! A descendant's denials carry their own reason: the shared escape hatch
//! tells the caller to submit a plan, which a descendant can't.
//! [`classified`] lets phase 12's table test fail until a new op is placed,
//! so a spawn-shaped op can't default to allowed.

use crate::gate::{Refusal, Role, Spelling};

/// Refused for every planning caller.
pub const PLAN_BLOCKED: &[&str] = &[
    "launchHarness",
    "startTerminal",
    "writeTerminal",
    "resolveDiffComments",
    "runQueued",
    "mergePullRequest",
    "updateArchitectureDiagram",
    "linearCreateIssue",
    "linearUpdateIssue",
    "startReview",
];

/// Refused for a planning descendant (a Manager or a Leaf). A depth-2
/// Leaf is also refused `startConversation` and `sendFollowUp`.
pub const PLAN_DESCENDANT_BLOCKED: &[&str] = &["exitPlanMode", "askUserQuestion"];

/// Allowed for a planning caller only on a condition: `sendFollowUp` when
/// its target is itself planning, and `startConversation` without `peer`,
/// which spawns a planning child.
pub const PLAN_CONDITIONAL: &[&str] = &["sendFollowUp", "startConversation"];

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
}

/// The refusal of `op` for a planning caller of `role`, if Plan Mode
/// refuses it.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn plan_denial(op: &str, role: Role, facts: &OpFacts, spelling: Spelling) -> Option<Refusal> {
    let _ = (op, role, facts, spelling);
    unimplemented!("phase 11, Builder A")
}

/// The refusal of `sendFollowUp` from a planning caller: none when its
/// target is planning too.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn plan_follow_up_denial(target_planning: bool) -> Option<Refusal> {
    let _ = target_planning;
    unimplemented!("phase 11, Builder A")
}

/// The refusal of `op` while AFK is on: a peer spawn, a named
/// frontier-model spawn, `mergePullRequest`, `askUserQuestion`, and `wait`
/// with `afkMode`.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn afk_denial(op: &str, facts: &OpFacts) -> Option<Refusal> {
    let _ = (op, facts);
    unimplemented!("phase 11, Builder A")
}

/// Whether `op` is placed: in one of the lists above, or in the list of
/// ops Plan Mode allows.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn classified(op: &str) -> bool {
    let _ = op;
    unimplemented!("phase 11, Builder A")
}
