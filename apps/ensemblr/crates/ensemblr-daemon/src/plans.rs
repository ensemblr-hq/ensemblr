//! A planning Session's plan (phase 11, Builder B; Ensemblr 0.2 ADR 0044
//! §6–7): submission, the file, and the user's review.
//!
//! - [`submit`]: refused for a descendant or a Session that isn't planning;
//!   lengths checked (`ensemblr_core::plan::{TITLE_MAX, PLAN_MAX}`); the
//!   file written under `.context/plans/` on the first submission and
//!   rewritten atomically on each revision, so a failed write keeps the
//!   last; then `ModeEvent::PlanSubmitted`, a timeline `Plan` entry built
//!   from the argument, and the Session `AwaitingPlanReview`. Once per
//!   tool call. Claude Code's `ExitPlanMode` reaches it through the gate,
//!   phase 12's `exit_plan_mode` directly.
//! - [`answer`]: Approve (Plan Mode off, then a turn whose preamble names
//!   the plan, with the user's draft as its text), Refine (the composer
//!   unlocks), Hand off (a new Session in the Workspace with the plan
//!   attached, the review held until it opens).
//! - [`read`]: the plan and its Markdown.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::plan::PlanRecord;
use ensemblr_protocol::{Failure, PlanAnswer, Response};

use crate::shared::Shared;

/// The submissions under way, by tool call, so a repeated call saves once.
#[derive(Debug, Default)]
pub(crate) struct Plans {}

/// `AnswerPlan` → `Agent(PlanAnswered)`.
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder B implements")]
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    session: SessionId,
    answer: PlanAnswer,
) -> Result<Response, Failure> {
    let _ = (shared, session, answer);
    Err(Failure::Unsupported)
}

/// `ReadPlan` → `Agent(Plan)`.
pub(crate) fn read(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let _ = (shared, session);
    Err(Failure::Unsupported)
}

/// Saves `plan`, submitted by `session`'s tool call `call`, and puts it in
/// front of the user. The plan as recorded.
///
/// # Errors
///
/// `agent` `not_planning`, `plan_too_long`, `plan_write_failed`.
#[expect(dead_code, reason = "phase 11 step 0: Builder B's gate calls it")]
#[expect(clippy::unused_async, reason = "phase 11 step 0: Builder B implements")]
pub(crate) async fn submit(
    shared: &Arc<Shared>,
    session: SessionId,
    call: &str,
    title: Option<&str>,
    plan: &str,
) -> Result<PlanRecord, Failure> {
    let _ = (shared, session, call, title, plan);
    Err(Failure::Unsupported)
}
