//! Deciding about a permission request: it goes ahead, it is refused, or it
//! asks the user and says why. History keeps each prompt once it ends
//! (ADR 0084).

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_core::{ApprovalMode, AskReason, Decision};
use concierge_event::TaskActivity;
use concierge_protocol::{Failure, FailureKind, PermissionPrompt, PromptAgent, Resolution, Update};
use ensemblr_harness::{PermissionDecision, PermissionRequest, PermissionRequestId};
use serde_json::Value;
use tokio::time::Instant;

use super::gate::{Allowance, UNANSWERED};
use super::{Actor, Waiting, describe};
use crate::connectors::{ENSEMBLR_SETTINGS_TOOL, pi::named_server};
use crate::ensemblr::Attached;
use crate::task::approval::{self, Context};
use crate::task::record;

/// What Claude is told when Never ask refuses a call that reaches outside
/// the Task's Access level.
pub(super) const REFUSED_IN_NEVER_ASK: &str = "This call reaches outside the Task's Access \
     level, and the Task is in Never ask, so it was refused without asking the user.";

/// What a Harness is told if Ensemblr could not bind an approved settings
/// change to this Task token and its exact input.
const SETTINGS_NOT_APPROVED: &str =
    "Ensemblr couldn't authorize this settings change, so Concierge refused it.";

/// What approval rules about a tool call.
enum Ruling {
    GoAhead,
    /// Never ask refuses it without asking.
    Refuse,
    Ask(Asked),
}

/// Why a call asks, and what its prompt says.
struct Asked {
    why: AskReason,
    /// The part of the call to quote under the reason.
    trigger: Option<String>,
    /// For a permanent delete, what deletes.
    deleter: Option<String>,
    /// The deleter, when the prompt offers "Allow for the rest of this
    /// Task": only a permanent delete in Auto does.
    allow_for_task: Option<String>,
}

impl Actor {
    /// Decides about `request` as the Task's Approval mode, Access level
    /// and Connectors say: it goes ahead, it is refused, or it asks.
    /// `held_until` is set for the hook's call. A permission request for a
    /// call the hook let go on goes ahead without being judged again.
    ///
    /// A Pi call that reads the resources of a Connector that is Off for the
    /// Task names it in an argument, so `on_permission` can't tell by the
    /// tool's name, and it is refused here (ADR 0056, 0089).
    pub(super) async fn decide_permission(
        &mut self,
        request: PermissionRequest,
        held_until: Option<Instant>,
    ) {
        if let Some(name) = self
            .caller(request.agent_id.as_deref())
            .connectors
            .turned_off_for_resources(&request.tool_name, &request.input)
        {
            let hint = if named_server(&request.input).is_none() {
                " A call that names no server reaches every one: name the server you want."
            } else {
                ""
            };
            let message = format!(
                "The Connector \"{}\" is off for this Task, so its resources can't be used here.{hint}",
                name.title()
            );
            self.refuse_unasked(&request, &message).await;
            return;
        }
        if held_until.is_none() && self.take_allowance(&request) {
            self.allow(&request).await;
            return;
        }
        match self.rule(
            request.agent_id.as_deref(),
            &request.tool_name,
            &request.input,
        ) {
            Ruling::GoAhead => self.go_ahead(request, held_until.is_some()).await,
            Ruling::Refuse => self.refuse_unasked(&request, REFUSED_IN_NEVER_ASK).await,
            Ruling::Ask(asked) => self.ask(request, asked, held_until),
        }
    }

    /// Lets `request` go ahead without asking, and for the hook's call
    /// remembers that it did.
    async fn go_ahead(&mut self, request: PermissionRequest, hook: bool) {
        let attached = self.ensemblr_of(request.agent_id.as_deref());
        if let Err(failure) =
            approve_ensemblr_settings(attached, &request.tool_name, &request.input).await
        {
            tracing::warn!(task = %self.task.id(), %failure, "couldn't authorize Ensemblr's settings change");
            self.refuse_unasked(&request, SETTINGS_NOT_APPROVED).await;
            return;
        }
        if self.allow(&request).await
            && hook
            && let Some(call) = request.tool_use_id
        {
            let allowance = Allowance {
                agent: request.agent_id,
                tool: request.tool_name,
                input: request.input,
                asked: false,
                covered: HashSet::new(),
            };
            self.allowances.insert(call, allowance);
        }
    }

    /// The Ensemblr server of the Harness that `agent` names, as
    /// [`Actor::session_of`] finds it: an agent the Task's agent started has
    /// none.
    fn ensemblr_of(&self, agent: Option<&str>) -> Option<&Attached> {
        self.ensemblr
            .as_deref()
            .filter(|_| !agent.is_some_and(|agent| self.agents.has(agent)))
    }

    /// Refuses `request` without asking anyone, and tells the Harness that
    /// asks `message`. Its call records as refused.
    pub(super) async fn refuse_unasked(&mut self, request: &PermissionRequest, message: &str) {
        let asks = request.agent_id.as_deref();
        self.refuse_call(&request.id, request.tool_use_id.clone(), asks, message)
            .await;
    }

    /// [`Actor::refuse_unasked`] for the request `id` of `agent`, or of
    /// Claude when that is `None`, about the call `call`.
    pub(super) async fn refuse_call(
        &mut self,
        id: &PermissionRequestId,
        call: Option<String>,
        agent: Option<&str>,
        message: &str,
    ) {
        let Some(session) = self.session_of(agent) else {
            return;
        };
        match session
            .answer_permission(id, PermissionDecision::deny(message))
            .await
        {
            Ok(()) => self.refused.extend(call),
            Err(error) => {
                tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't refuse a tool call");
            }
        }
    }

    /// Raises `request` for a client to answer, as `asked` says why.
    /// `held_until` is set for the hook's call.
    fn ask(&mut self, request: PermissionRequest, asked: Asked, held_until: Option<Instant>) {
        let watched = self.has_subscribers();
        let agent = self.prompt_agent(request.agent_id.as_deref(), self.asked_under(&request));
        let prompt = PermissionPrompt {
            request: self.prompt_id(&request.id, request.agent_id.as_deref()),
            agent: agent.clone(),
            ..record::permissions::prompt(
                &request,
                asked.why,
                asked.trigger.as_deref(),
                asked.allow_for_task,
            )
        };
        self.prompts.push(Waiting {
            id: request.id,
            input: request.input,
            prompt: prompt.clone(),
            call: request.tool_use_id,
            agent: request.agent_id,
            subagent: agent.map(|agent| agent.call),
            deleter: asked.deleter,
            held_until,
        });
        self.broadcast(&Update::PermissionRequested {
            prompt: prompt.clone(),
        });
        self.settle_status();
        if !watched {
            self.notify(&prompt);
        }
    }

    /// The call that started the Subagent which asks `request`, as its Harness
    /// says or the history has it, for one without an id.
    fn asked_under<'a>(&'a self, request: &'a PermissionRequest) -> Option<&'a str> {
        let named = request.subagent_call();
        named.or_else(|| self.maker_of(request.tool_use_id.as_deref()))
    }

    /// Whether a Subagent of the Task's own Harness asks `request`.
    pub(super) fn asked_by_subagent(&self, request: &PermissionRequest) -> bool {
        request.agent_id.as_deref().map_or_else(
            || self.asked_under(request).is_some(),
            |agent| !self.agents.has(agent),
        )
    }

    /// Who a prompt or Questions of `agent` say is asking: an agent the
    /// Task's agent started, or a Subagent of the Task's own Harness. One whose
    /// Harness doesn't name it is known by `under`, the call that started it,
    /// also when that call has its result and the Subagent went on.
    /// `None` when Claude asks.
    pub(super) fn prompt_agent(
        &self,
        agent: Option<&str>,
        under: Option<&str>,
    ) -> Option<PromptAgent> {
        let harness = self.task.harness();
        agent
            .and_then(|agent| {
                let started = self.agents.asking(agent);
                started.or_else(|| self.subagents.asking(agent, harness))
            })
            .or_else(|| Some(self.subagents.asking_under(under?, harness)))
    }

    /// What clients know the request `id` of `agent` by. Two Harnesses may
    /// pick the same id, and so may two processes of one, so that of an agent
    /// the Task's agent started carries the call it works under.
    pub(super) fn prompt_id(&self, id: &PermissionRequestId, agent: Option<&str>) -> String {
        match agent.and_then(|agent| self.agents.call_of(agent)) {
            Some(call) => format!("{call}/{}", id.as_str()),
            None => id.as_str().to_owned(),
        }
    }

    /// What approval rules about a call of `tool` with `input` that `agent`
    /// makes now, or Claude when that is `None`. A Connector set to Ask first
    /// asks whatever the Approval mode, Never ask included (ADR 0056). The
    /// calls that start and steer agents go ahead: what an agent does is
    /// ruled on call by call (ADR 0326).
    fn rule(&self, agent: Option<&str>, tool: &str, input: &Value) -> Ruling {
        let scratch = self.shared.layout.scratch(self.task.id());
        let home = self.shared.layout.home();
        let caller = self.caller(agent);
        let context = Context {
            scratch: &scratch,
            working_directory: caller.working_directory.map_or(home, PathBuf::as_path),
            home,
            allowed: &self.allowed_for_task,
        };
        let sorted = approval::sort(tool, input, &context);
        if let Some(name) = caller
            .connectors
            .asks_first(tool)
            .or_else(|| caller.connectors.asks_first_for_resources(tool, input))
        {
            return Ruling::Ask(Asked {
                why: AskReason::ConnectorAsksFirst,
                trigger: Some(name.title().to_owned()),
                deleter: sorted.deleter,
                allow_for_task: None,
            });
        }
        if self.steers_agents(agent, tool) {
            return Ruling::GoAhead;
        }
        let mode = self.task.approval_mode();
        let level = self.task.access().level();
        let reach = caller.level.map_or(level, |launched| launched.min(level));
        match mode.decide(approval::action(tool, sorted.kind, reach)) {
            Decision::GoAhead => Ruling::GoAhead,
            Decision::Refuse => Ruling::Refuse,
            Decision::Ask(why) => {
                let offered = why == AskReason::PermanentDelete && mode == ApprovalMode::Auto;
                Ruling::Ask(Asked {
                    why,
                    trigger: sorted.trigger,
                    allow_for_task: sorted
                        .deleter
                        .clone()
                        .filter(|deleter| offered && approval::allows_for_task(deleter)),
                    deleter: sorted.deleter,
                })
            }
        }
    }

    /// Decides again about every request that waits, now that the Approval
    /// mode changed or the user allowed a delete for the rest of the Task:
    /// what goes ahead now is allowed, what Never ask refuses is refused,
    /// and the rest keeps waiting, its card brought up to date.
    pub(super) async fn decide_waiting_again(&mut self) {
        self.refuse_unanswered().await;
        let rulings: Vec<(String, Ruling)> = self
            .prompts
            .iter()
            .map(|waiting| {
                let ruling = self.rule(
                    waiting.agent.as_deref(),
                    &waiting.prompt.tool,
                    &waiting.input,
                );
                (waiting.prompt.request.clone(), ruling)
            })
            .collect();
        for (request, ruling) in rulings {
            let (decision, resolution) = match ruling {
                Ruling::GoAhead => (PermissionDecision::allow(), Resolution::Allowed),
                Ruling::Refuse => (
                    PermissionDecision::deny(REFUSED_IN_NEVER_ASK),
                    Resolution::Denied,
                ),
                Ruling::Ask(asked) => {
                    self.refresh_prompt(&request, asked);
                    continue;
                }
            };
            let concluded = self.conclude(&request, decision, resolution, By::Concierge);
            if let Err(failure) = concluded.await {
                tracing::warn!(task = %self.task.id(), %failure, "couldn't settle a waiting request again");
            }
        }
    }

    /// Brings the card of the waiting `request` up to date with what `asked`
    /// says about it now, such as whether it offers to allow a delete for the
    /// rest of the Task, and tells clients when that changes it.
    fn refresh_prompt(&mut self, request: &str, asked: Asked) {
        let Some(waiting) = self
            .prompts
            .iter_mut()
            .find(|waiting| waiting.prompt.request == request)
        else {
            return;
        };
        let prompt = record::permissions::ruled(
            waiting.prompt.clone(),
            asked.why,
            asked.trigger.as_deref(),
            asked.allow_for_task,
        );
        if prompt == waiting.prompt {
            return;
        }
        waiting.deleter = asked.deleter;
        waiting.prompt = prompt.clone();
        self.broadcast(&Update::PermissionRequested { prompt });
    }

    /// Passes `decision` on `request` to Claude, and ends its prompt as
    /// `resolution`: clients hear it, and history keeps it. An allow for a
    /// call whose hold is over is a refusal instead.
    ///
    /// `by` says who decided. Only an allow of the user's own is one they
    /// were asked about, so only that covers the patch a command runs as.
    pub(super) async fn conclude(
        &mut self,
        request: &str,
        decision: PermissionDecision,
        resolution: Resolution,
        by: By,
    ) -> Result<(), Failure> {
        let unknown = || {
            Failure::new(
                FailureKind::UnknownPermissionRequest,
                format!(
                    "No permission request {request} is waiting; it was answered or withdrawn."
                ),
            )
        };
        let index = self
            .prompts
            .iter()
            .position(|waiting| waiting.prompt.request == request)
            .ok_or_else(unknown)?;
        let waiting = self.prompts.get(index).ok_or_else(unknown)?;
        let agent = waiting.agent.clone();
        if matches!(&decision, PermissionDecision::Allow { .. }) {
            let tool = waiting.prompt.tool.clone();
            let input = waiting.input.clone();
            let attached = self.ensemblr_of(agent.as_deref());
            approve_ensemblr_settings(attached, &tool, &input).await?;
        }
        let held_until = self
            .prompts
            .get(index)
            .and_then(|waiting| waiting.held_until);
        let (decision, resolution) = within_hold(held_until, Instant::now(), decision, resolution);
        let id = waiting.id.clone();
        let allows = matches!(&decision, PermissionDecision::Allow { .. });
        let asks = self.caller(agent.as_deref()).harness.agent();
        let Some(session) = self.session_of(agent.as_deref()) else {
            return Err(unknown());
        };
        let answered = session.answer_permission(&id, decision).await;
        let waiting = self.prompts.remove(index);
        if let Err(error) = answered {
            self.prompt_ended(waiting, Resolution::Withdrawn).await;
            return Err(match error {
                ensemblr_harness::SessionError::UnknownPermissionRequest(_) => unknown(),
                other => Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't pass the answer to {asks}. ({})", describe(&other)),
                ),
            });
        }
        if resolution == Resolution::Denied {
            self.refused.extend(waiting.call.clone());
        }
        if allows
            && waiting.held_until.is_some()
            && let Some(call) = waiting.call.clone()
        {
            let allowance = Allowance {
                agent: waiting.agent.clone(),
                tool: waiting.prompt.tool.clone(),
                input: waiting.input.clone(),
                asked: by == By::User,
                covered: HashSet::new(),
            };
            self.allowances.insert(call, allowance);
        }
        if resolution == Resolution::AllowedForTask
            && let Some(deleter) = waiting.prompt.allow_for_task.clone()
        {
            self.allowed_for_task.insert(deleter);
        }
        self.prompt_ended(waiting, resolution).await;
        Ok(())
    }

    /// `waiting` ended as `resolution`: clients hear it, and history keeps
    /// it.
    pub(super) async fn prompt_ended(&mut self, waiting: Waiting, resolution: Resolution) {
        let activity = self.permission_asked(&waiting, resolution);
        self.resolved(waiting.prompt.request, resolution);
        self.record_activities(vec![activity]).await;
    }

    /// What history keeps of `waiting`, which ended as `resolution`.
    pub(super) fn permission_asked(
        &self,
        waiting: &Waiting,
        resolution: Resolution,
    ) -> TaskActivity {
        TaskActivity::PermissionAsked {
            task: self.task.id(),
            call: waiting.call.clone(),
            tool: waiting.prompt.tool.clone(),
            reason: waiting.prompt.why,
            trigger: waiting.prompt.trigger.clone(),
            deleter: waiting.deleter.clone(),
            outcome: record::permissions::outcome(resolution),
            subagent: waiting.subagent.clone(),
        }
    }
}

/// For Ensemblr's settings tool alone, creates the one-use permit for the
/// exact original input. It runs immediately before the Harness is told
/// Allow; `updated_input` is deliberately irrelevant because Codex and Pi
/// do not honor it for MCP calls. It borrows only the attachment across the
/// call, so the Task actor itself need not be `Sync`.
async fn approve_ensemblr_settings(
    attached: Option<&Attached>,
    tool: &str,
    input: &Value,
) -> Result<(), Failure> {
    if tool != ENSEMBLR_SETTINGS_TOOL {
        return Ok(());
    }
    let attached = attached.ok_or_else(|| {
        Failure::new(
            FailureKind::Internal,
            "Ensemblr's Task token is no longer attached, so the settings change wasn't allowed.",
        )
    })?;
    match attached.approve_settings(input).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(Failure::new(
            FailureKind::Internal,
            "Ensemblr did not create a permit for the settings change, so it wasn't allowed.",
        )),
        Err(error) => Err(Failure::new(
            FailureKind::Internal,
            format!(
                "Ensemblr couldn't create a permit for the settings change, so it wasn't allowed: {error}."
            ),
        )),
    }
}

/// Who decided about a request that waited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    /// The user, by answering its card.
    User,
    /// Concierge, as a rule changed or the wait ran out.
    Concierge,
}

/// Whether switching from `current` to `mode` asks less than before.
pub(super) fn asks_less(mode: ApprovalMode, current: ApprovalMode) -> bool {
    let rank = |mode| ApprovalMode::ALL.iter().position(|each| *each == mode);
    rank(mode) > rank(current)
}

/// What becomes of `decision`, ending as `resolution`, on a call whose hook
/// is held until `held_until`, at `now`: an allow that comes past it is
/// refused, as the timer refuses the call, since the Harness may have given
/// up on the hook.
fn within_hold(
    held_until: Option<Instant>,
    now: Instant,
    decision: PermissionDecision,
    resolution: Resolution,
) -> (PermissionDecision, Resolution) {
    let overdue = held_until.is_some_and(|until| until <= now);
    if overdue && matches!(decision, PermissionDecision::Allow { .. }) {
        (PermissionDecision::deny(UNANSWERED), Resolution::Denied)
    } else {
        (decision, resolution)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use concierge_core::ApprovalMode;
    use concierge_protocol::Resolution;
    use ensemblr_harness::PermissionDecision;
    use tokio::time::Instant;

    use super::{asks_less, within_hold};

    #[test]
    fn an_allow_past_the_hold_of_its_call_is_a_refusal() {
        let now = Instant::now();
        let minute = Duration::from_secs(60);
        let allow = || (PermissionDecision::allow(), Resolution::Allowed);

        for (held_until, ends_as) in [
            (None, Resolution::Allowed),
            (Some(now + minute), Resolution::Allowed),
            (Some(now), Resolution::Denied),
        ] {
            let (decision, resolution) = allow();
            let (decision, resolution) = within_hold(held_until, now, decision, resolution);

            assert_eq!(resolution, ends_as, "{held_until:?}");
            let allowed = matches!(decision, PermissionDecision::Allow { .. });
            assert_eq!(allowed, ends_as == Resolution::Allowed, "{held_until:?}");
        }
    }

    #[test]
    fn only_a_mode_further_along_asks_less() {
        assert!(asks_less(ApprovalMode::Auto, ApprovalMode::Ask));
        assert!(asks_less(ApprovalMode::NeverAsk, ApprovalMode::Auto));
        assert!(asks_less(ApprovalMode::NeverAsk, ApprovalMode::Ask));
        assert!(!asks_less(ApprovalMode::Auto, ApprovalMode::NeverAsk));
        assert!(!asks_less(ApprovalMode::Ask, ApprovalMode::Auto));
        assert!(!asks_less(ApprovalMode::Auto, ApprovalMode::Auto));
    }
}
