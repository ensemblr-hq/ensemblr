//! The gate on every tool call (phase 11, Builder B; ADR 0121): the
//! actor's answer to `Event::ToolGate` (Claude Code's `PreToolUse` hook)
//! and, through `approvals`, to every permission request of every Harness.
//!
//! Each answer is synchronous, with no `.await` between receipt and the
//! answer but the answer itself: load the Session's `Moment` from the
//! daemon's memory (a missing record or a poisoned lock is
//! `Refuse(Unreachable)`), ask `ensemblr_policy::gate`, then:
//!
//! - `Refuse`: answer deny with its message, record `ToolRefused` with its
//!   code, and on a Harness whose refusal doesn't reach the model
//!   (`HarnessSession::refusal_reaches_model`, Codex) steer the message in
//!   after;
//! - `SubmitPlan`: `crate::plans::submit` (once per tool call), then deny
//!   with `ensemblr_policy::reason::PLAN_SUBMITTED` and `interrupt`, the
//!   turn ending as `Notice::PlanSubmitted`;
//! - `Pass` on the hook: allow, so Claude Code's own permission flow runs;
//!   on a permission request, phase 6's `decide`, AFK approving an
//!   `Ask(ApprovalRequired)` and refusing an `Ask(OutsideWorkspace)`.

use ensemblr_harness::{PermissionDecision, PermissionRequest, Session as _};
use ensemblr_policy::Refusal;

use super::actor::Actor;

impl Actor {
    /// A tool call about to run, from Claude Code's `PreToolUse` hook.
    pub(super) async fn tool_gate(&mut self, request: PermissionRequest) {
        // shortcut: step 0 refuses every gated call, so it fails closed;
        // no driver sends one until Builder B's.
        let refused = PermissionDecision::deny(Refusal::unreachable().message);
        if let Err(error) = self.session.answer_permission(&request.id, refused).await {
            tracing::warn!(session = %self.out.id, %error, "couldn't answer a tool call's gate");
        }
    }
}
