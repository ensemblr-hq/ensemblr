//! The one entry point: [`gate`] judges one tool call in one [`Moment`].
//!
//! The order inside it (the plan's §2.1), each step answering only if the
//! one before passed:
//!
//! 1. Ensemblr's own control tools pass: the control layer gates them
//!    itself (phase 12, with [`crate::control`]'s lists).
//! 2. While classifying (Plan Mode, or the Workspace Read only): the tool's
//!    kind ([`crate::kind`]), the read-only shell classifier for a shell
//!    command, then the trust list, which only clears a tool neither
//!    knows. `ExitPlanMode` from a planning root is the plan's submission.
//! 3. AFK: a question is refused with what to do instead, the shell's
//!    history deny list, a user MCP tool named for merging.
//! 4. Heavy, only while the queue is served (`Moment::queue` is `Some` and
//!    enabled): a heavy command outside the queue is refused, naming
//!    `run_queued`.
//! 5. Pass.
//!
//! A write under a linked directory is refused in every mode, before step
//! 2 (ADR 0109: read-only without a sandbox).

use std::path::{Path, PathBuf};

use ensemblr_core::HarnessId;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::queue::QueueSettings;
use serde_json::Value;

use crate::reason;

/// Where the caller stands in its delegation tree (ADR 0111), from its
/// lineage's depth. A sub-agent whose lineage can't be proven is a Leaf.
/// Until phase 12 records lineage, every Session is a Root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// Depth 0.
    Root,
    /// Depth 1.
    Manager,
    /// Depth 2, or unproven.
    Leaf,
}

/// How a caller spells Ensemblr's control tools, so a refusal names the
/// tool it holds: `mcp__ensemblr__ensemblr_exit_plan_mode` on Claude Code
/// and Codex, `ensemblr_exit_plan_mode` on Pi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spelling {
    /// `mcp__ensemblr__ensemblr_<name>`.
    Mcp,
    /// `ensemblr_<name>`.
    Bare,
}

impl Spelling {
    /// How `harness` spells them.
    #[must_use]
    pub const fn of(harness: HarnessId) -> Self {
        match harness {
            HarnessId::Pi => Self::Bare,
            HarnessId::ClaudeCode | HarnessId::Codex | HarnessId::Fake => Self::Mcp,
        }
    }

    /// The control tool `name` (`exit_plan_mode`) as the caller holds it.
    #[must_use]
    pub fn tool(self, name: &str) -> String {
        match self {
            Self::Mcp => format!("mcp__ensemblr__ensemblr_{name}"),
            Self::Bare => format!("ensemblr_{name}"),
        }
    }
}

/// Everything about the Session a call comes from that the gate reads,
/// from the daemon's in-memory snapshot: no I/O on the hot path.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    /// Plan Mode is on.
    pub plan: bool,
    /// AFK is on.
    pub afk: bool,
    /// The Workspace's Permission mode.
    pub mode: PermissionMode,
    /// The Session's role.
    pub role: Role,
    /// Its Harness.
    pub harness: HarnessId,
    /// How it spells the control tools.
    pub spelling: Spelling,
    /// The tools the user vouched for as read-only: config.json's
    /// `providers.claudeReadOnlyTools` on Claude Code (only `mcp__` names
    /// count), `providers.piReadOnlyTools` on Pi, none on Codex (Q14).
    pub trusted: &'a [String],
    /// The compute queue's settings, while the control layer serves
    /// `run_queued` (`None` until phase 12, Q17).
    pub queue: Option<&'a QueueSettings>,
    /// The Session's linked directories, as the user picked them.
    pub linked: &'a [PathBuf],
    /// The Workspace's worktree, canonical: the cwd relative paths are in.
    pub worktree: &'a Path,
}

impl Moment<'_> {
    /// Whether the classifier runs: Plan Mode, or the Workspace Read only
    /// (ADR 0109: Read only runs Plan Mode's classifier on every call).
    #[must_use]
    pub const fn classifying(&self) -> bool {
        self.plan || matches!(self.mode, PermissionMode::ReadOnly)
    }
}

/// One tool call, as a driver reported it.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    /// The tool, in Claude Code's names (every driver reports them, ADR
    /// 0087, 0089): `Bash`, `Write`, `mcp__server__tool`.
    pub tool: &'a str,
    /// Its input.
    pub input: &'a Value,
    /// It comes from one of the Harness's own sub-agents (Claude Code's
    /// `agent_id` is set): a native sub-agent never submits a plan or asks
    /// the user.
    pub sub_agent: bool,
}

/// The gate's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// Let it through: the Permission mode and the Harness's own rules
    /// still apply after.
    Pass,
    /// Refuse it.
    Refuse(Refusal),
    /// A planning root submitted its plan through Claude Code's own
    /// `ExitPlanMode`: the daemon saves it and ends the turn.
    SubmitPlan {
        /// Its title, when the input names one.
        title: Option<String>,
        /// The plan, as Markdown.
        plan: String,
    },
}

/// A refusal: the code the timeline records and the app words (ADR 0115),
/// and the sentence the model reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Why, as a code.
    pub code: RefuseReason,
    /// What the model is told, in English, ending with what to do instead.
    pub message: String,
}

impl Refusal {
    /// The gate couldn't judge the call, so it is blocked: the daemon's
    /// answer when the Session's [`Moment`] can't be read.
    #[must_use]
    pub fn unreachable() -> Self {
        Self {
            code: RefuseReason::Unreachable,
            message: reason::UNREACHABLE.to_owned(),
        }
    }
}

/// Judges `call` in `moment`. Total: what it can't classify while
/// classifying is refused. Under 1 µs typical, and no allocation when it
/// passes.
#[must_use]
pub fn gate(moment: &Moment<'_>, call: &Call<'_>) -> Gate {
    let _ = call;
    // shortcut: step 0 refuses every call while classifying, so the stub
    // fails closed; Builder A writes the order in this module's doc.
    if moment.classifying() {
        Gate::Refuse(Refusal::unreachable())
    } else {
        Gate::Pass
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::HarnessId;
    use ensemblr_core::permission::{PermissionMode, RefuseReason};
    use serde_json::json;

    use super::{Call, Gate, Moment, Role, Spelling, gate};

    fn moment(plan: bool, mode: PermissionMode) -> Moment<'static> {
        Moment {
            plan,
            afk: false,
            mode,
            role: Role::Root,
            harness: HarnessId::ClaudeCode,
            spelling: Spelling::Mcp,
            trusted: &[],
            queue: None,
            linked: &[],
            worktree: Path::new("/work"),
        }
    }

    #[test]
    fn a_call_the_gate_cant_judge_while_classifying_is_refused() {
        let input = json!({"file_path": "a.rs", "content": ""});
        let call = Call {
            tool: "Write",
            input: &input,
            sub_agent: false,
        };

        for classifying in [
            moment(true, PermissionMode::WorkspaceTrusted),
            moment(false, PermissionMode::ReadOnly),
        ] {
            let Gate::Refuse(refusal) = gate(&classifying, &call) else {
                panic!("a write passed while classifying");
            };
            assert!(matches!(
                refusal.code,
                RefuseReason::Unreachable | RefuseReason::PlanMode | RefuseReason::ReadOnly
            ));
        }
    }

    #[test]
    fn control_tools_are_spelled_as_the_caller_holds_them() {
        assert_eq!(
            Spelling::of(HarnessId::Pi).tool("exit_plan_mode"),
            "ensemblr_exit_plan_mode"
        );
        assert_eq!(
            Spelling::of(HarnessId::Codex).tool("run_queued"),
            "mcp__ensemblr__ensemblr_run_queued"
        );
    }
}
