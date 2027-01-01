//! Command-hook permission requests and the final wire-hook verdict.

mod last_word;
pub(crate) mod project_hooks;
mod shell_env;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use ensemblr_base::SessionId;
use ensemblr_harness::{
    Event, HookCall, HookRelay, PermissionDecision, PermissionRequest, PermissionRequestId,
    SpawnSettings, TOOL_GATE_HOLD, WAITED_SECS,
};
use serde_json::{Map, Value};
use tokio::time::{self, Instant};

use last_word::{Call, UNCHECKED, text};

/// Maximum unused approvals retained when a command hook is killed before its wire call.
const MAX_ALLOWANCES: usize = 32;

/// The measured parent session and turn identity of a relay call.
#[derive(Debug, Clone)]
struct Scope {
    session: String,
    turn: String,
    agent_id: Option<String>,
}

/// One once-only allowance under its original relay identity.
#[derive(Debug)]
struct Approved {
    call: Call,
    scope: Scope,
}

/// A relay call held until its permission decision or deadline.
#[derive(Debug)]
struct Held {
    id: PermissionRequestId,
    call: Call,
    scope: Scope,
    deadline: Instant,
}

/// Both hooks of one process, sharing once-only approvals of the original input.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    /// The repository hooks disabled for this process.
    pub(crate) project_hooks: project_hooks::ProjectHooks,
    relay: Option<HookRelay>,
    worktree: PathBuf,
    session_id: Option<String>,
    root_turn: Option<String>,
    /// The running children's tasks, by their session ids.
    children: HashMap<String, String>,
    native_subagents: bool,
    native_memory: bool,
    user_data_home: Option<OsString>,
    held: Vec<Held>,
    allowed: Vec<Approved>,
    interrupt: bool,
    events: VecDeque<Event>,
}

impl Gate {
    /// Owns `relay`, copying gate settings and the user's original `user_data_home`.
    /// Calls remain refused until `set_session_id` supplies the started session's id.
    pub(crate) fn new(
        relay: HookRelay,
        settings: &SpawnSettings,
        user_data_home: Option<OsString>,
    ) -> Self {
        Self {
            relay: Some(relay),
            worktree: settings.working_directory.clone(),
            native_subagents: settings.native_subagents,
            native_memory: settings.native_memory,
            user_data_home,
            ..Self::default()
        }
    }

    /// Returns the relay's hook command, or an explicitly blocking command after close.
    #[cfg(test)]
    pub(crate) fn command(&self) -> String {
        self.relay.as_ref().map_or_else(
            || "echo 'This Session is closed.' >&2; exit 2".to_owned(),
            HookRelay::command,
        )
    }

    /// Replaces the root `id`, denying every old held call and clearing turn identities.
    pub(crate) fn set_session_id(&mut self, id: &str) {
        self.cancel_where(|_| true);
        self.root_turn = None;
        self.children.clear();
        self.session_id = id.parse::<SessionId>().ok().map(|id| id.to_string());
    }

    /// Registers the active root turn `id`, cancelling requests from any previous root turn.
    /// A reminder runs under a turn nobody registers or ends, so an approval of one
    /// that was never used is dropped here.
    pub(crate) fn turn_started(&mut self, id: &str) {
        if self.root_turn.as_deref() == Some(id) {
            return;
        }
        self.turn_ended();
        self.allowed.retain(|approved| {
            let agent = approved.scope.agent_id.as_ref();
            agent.is_none_or(|id| self.children.contains_key(id))
        });
        self.root_turn = id.parse::<SessionId>().ok().map(|id| id.to_string());
    }

    /// Cancels held root calls and approvals, preserving live child scopes across the boundary.
    pub(crate) fn turn_ended(&mut self) {
        self.cancel_where(|scope| scope.agent_id.is_none());
        self.root_turn = None;
    }

    /// Registers a child session `id`, which Muse also uses as that child's wire turn id.
    /// Its requests name it by `task`, as the event that reported its start does.
    pub(crate) fn child_started(&mut self, id: &str, task: &str) {
        if let Ok(id) = id.parse::<SessionId>() {
            self.children.insert(id.to_string(), task.to_owned());
        }
    }

    /// Cancels held calls and approvals for child `id`, queuing their cancellation events.
    pub(crate) fn child_ended(&mut self, id: &str) {
        self.children.remove(id);
        self.cancel_where(|scope| scope.agent_id.as_deref() == Some(id));
    }

    /// Denies held calls whose scope satisfies `cancelled`, drops matching approvals and queues events.
    fn cancel_where(&mut self, cancelled: impl Fn(&Scope) -> bool) {
        for held in std::mem::take(&mut self.held) {
            if cancelled(&held.scope) {
                self.reply(
                    &held.id,
                    &PermissionDecision::deny("This call's turn has ended."),
                );
                self.events.push_back(Event::PermissionCancelled(held.id));
            } else {
                self.held.push(held);
            }
        }
        self.allowed.retain(|approved| !cancelled(&approved.scope));
    }

    /// Returns and consumes whether an answered denial requested `turn/interrupt`.
    pub(crate) fn take_interrupt(&mut self) -> bool {
        std::mem::take(&mut self.interrupt)
    }

    /// Returns the next permission or timeout cancellation event; cancel safe.
    pub(crate) async fn next_event(&mut self) -> Event {
        loop {
            if let Some(event) = self.events.pop_front() {
                return event;
            }
            let deadline = self.held.iter().map(|held| held.deadline).min();
            let Some(relay) = self.relay.as_mut() else {
                return std::future::pending().await;
            };
            let call = tokio::select! {
                call = relay.next_call() => Some(call),
                () = async {
                    match deadline {
                        Some(deadline) => time::sleep_until(deadline).await,
                        None => std::future::pending().await,
                    }
                } => None,
            };
            match call {
                Some(call) => {
                    if let Some(event) = self.received(call) {
                        return event;
                    }
                }
                None => {
                    if let Some(index) = self
                        .held
                        .iter()
                        .position(|held| held.deadline <= Instant::now())
                    {
                        let held = self.held.remove(index);
                        self.reply(
                            &held.id,
                            &PermissionDecision::deny("This call waited too long for an answer."),
                        );
                        return Event::PermissionCancelled(held.id);
                    }
                }
            }
        }
    }

    /// Validates raw relay `hook`, denying invalid or disabled tools and returning a permission event.
    fn received(&mut self, hook: HookCall) -> Option<Event> {
        let Some((call, scope, tool_use_id)) = self.validated(&hook.input) else {
            self.reply(&hook.id, &PermissionDecision::deny(UNCHECKED));
            return None;
        };
        if !self.native_subagents
            && scope.agent_id.is_some()
            && call.tool != "submit_reminder_decision"
        {
            self.reply(
                &hook.id,
                &PermissionDecision::deny("Sub-agents are off in this Session."),
            );
            return None;
        }
        if let Some(reason) = self.refusal(&call) {
            self.reply(&hook.id, &PermissionDecision::deny(reason));
            return None;
        }
        let remaining = TOOL_GATE_HOLD.saturating_sub(hook.waited);
        if remaining.is_zero() {
            self.reply(
                &hook.id,
                &PermissionDecision::deny("This call waited too long for an answer."),
            );
            return Some(Event::PermissionCancelled(hook.id));
        }
        if matches!(
            call.tool.as_str(),
            "submit_reminder_decision" | "request_user_input"
        ) {
            self.allow_original(&hook.id, call, scope);
            return None;
        }
        let agent = scope.agent_id.as_ref();
        let request = permission_request(
            &hook,
            &call,
            &self.worktree,
            agent.map(|id| self.children.get(id).unwrap_or(id).clone()),
            &tool_use_id,
        );
        self.held.push(Held {
            id: hook.id,
            call,
            scope,
            deadline: Instant::now() + remaining,
        });
        Some(Event::PermissionRequest(request))
    }

    /// Parses `PreToolUse` `input`, returning the original call, registered scope and tool-use id.
    fn validated(&self, input: &Value) -> Option<(Call, Scope, String)> {
        if input["hook_event_name"] != "PreToolUse" {
            return None;
        }
        let call = Call::parse(&input["tool_name"], &input["tool_input"])?;
        let scope = self.scope(input, &call)?;
        let id = text(&input["tool_use_id"])?;
        Some((call, scope, id.to_owned()))
    }

    /// Releases the relay `id` and records `call` under `scope`, or denies if allowances are full.
    fn allow_original(&mut self, id: &PermissionRequestId, call: Call, scope: Scope) {
        if self.allowed.len() >= MAX_ALLOWANCES {
            self.reply(id, &PermissionDecision::deny(UNCHECKED));
        } else if self.reply(id, &PermissionDecision::allow()) {
            self.allowed.push(Approved { call, scope });
        }
    }

    /// Validates parent session and turn from `input`, resolving `call` only within registered scopes.
    /// A hidden reminder may submit its decision under its own otherwise unregistered turn.
    fn scope(&self, input: &Value, call: &Call) -> Option<Scope> {
        let parent = self.session_id.as_deref()?;
        let session = text(&input["session_id"])?;
        let turn = text(&input["turn_id"])?;
        turn.parse::<SessionId>().ok()?;
        if session != parent {
            return None;
        }
        let agent_id = if self.root_turn.as_deref() == Some(turn) {
            None
        } else if self.children.contains_key(turn) || call.tool == "submit_reminder_decision" {
            Some(turn.to_owned())
        } else {
            return None;
        };
        Some(Scope {
            session: session.to_owned(),
            turn: turn.to_owned(),
            agent_id,
        })
    }

    /// Refuses unsupported Bash overrides in `call`, or native tools whose feature is disabled.
    fn refusal(&self, call: &Call) -> Option<&'static str> {
        if call.tool == "bash"
            && (call.input.get("sandbox_permissions").is_some()
                || call.input.get("unix_socket_paths").is_some())
        {
            Some(
                "Bash inputs with sandbox_permissions or unix_socket_paths are not supported in this Session.",
            )
        } else if !self.native_subagents
            && matches!(call.tool.as_str(), "subagent_spawn" | "workflow")
        {
            Some("Sub-agents are off in this Session.")
        } else if !self.native_memory
            && matches!(
                call.tool.as_str(),
                "read_memory" | "add_memory" | "edit_memory"
            )
        {
            Some("Native memory is off in this Session. Use shared memory instead.")
        } else {
            None
        }
    }

    /// Answers a wire request with exact MSP JSON, consuming at most one matching allowance.
    ///
    /// Muse supplies no call id here: identical calls within a turn are indistinguishable.
    /// The caller must clear unused allowances with `turn_ended` at each turn boundary.
    pub(crate) fn wire_request(&mut self, params: &Value) -> Value {
        let Some(root) = self.session_id.as_deref() else {
            return last_word::deny(UNCHECKED);
        };
        let input = &params["input"];
        if params["pluginId"] != "ensemblr"
            || params["hookId"] != "gate"
            || params["event"] != "preToolUse"
            || params["sessionId"].as_str() != Some(root)
            || input["session"].as_str() != Some(root)
            || text(&params["turnId"]).is_none()
            || params["turnId"] != input["turn"]
        {
            return last_word::deny(UNCHECKED);
        }
        let Some(call) = Call::parse(&input["tool"], &input["input"]) else {
            return last_word::deny(UNCHECKED);
        };
        if let Some(reason) = self.refusal(&call) {
            return last_word::deny(reason);
        }
        let Some(index) = self.allowed.iter().position(|approved| {
            approved.scope.session == root
                && params["turnId"].as_str() == Some(approved.scope.turn.as_str())
                && approved.call.matches(&call, &self.worktree)
        }) else {
            return last_word::deny(UNCHECKED);
        };
        self.allowed.remove(index);
        if call.tool == "bash" || (call.tool == "monitor" && call.input.get("command").is_some()) {
            return shell_env::restore(&call.input, self.user_data_home.as_deref()).map_or_else(
                || last_word::deny(UNCHECKED),
                |input| last_word::allowed(Some(input)),
            );
        }
        last_word::allowed(None)
    }

    /// Answers held `id` once, rejecting changed input the shared relay cannot apply.
    /// Returns whether this gate held the request; interrupt requests are consumed separately.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> bool {
        let Some(index) = self.held.iter().position(|held| &held.id == id) else {
            return false;
        };
        let held = self.held.remove(index);
        if held.deadline <= Instant::now() {
            self.reply(
                id,
                &PermissionDecision::deny("This call waited too long for an answer."),
            );
            self.events
                .push_back(Event::PermissionCancelled(id.clone()));
            return true;
        }
        match decision {
            PermissionDecision::Allow { updated_input } => {
                if updated_input.as_ref().is_some_and(|input| {
                    input
                        != &crate::translate::tools::canonical(
                            &held.call.tool,
                            &held.call.input,
                            &self.worktree,
                        )
                        .1
                }) {
                    self.reply(
                        id,
                        &PermissionDecision::deny(
                            "This call could not be approved without changing its input.",
                        ),
                    );
                } else {
                    self.allow_original(id, held.call, held.scope);
                }
            }
            PermissionDecision::Deny { interrupt, .. } => {
                self.reply(id, decision);
                self.interrupt |= interrupt;
            }
        }
        true
    }

    /// Sends `decision` to `id` through the relay and returns whether it existed.
    fn reply(&mut self, id: &PermissionRequestId, decision: &PermissionDecision) -> bool {
        self.relay
            .as_mut()
            .is_some_and(|relay| relay.answer(id, decision))
    }

    /// Denies all held calls, drops the relay and unused allowances, and returns cancellations.
    pub(crate) fn closed(&mut self) -> Vec<Event> {
        let held = std::mem::take(&mut self.held);
        for call in &held {
            self.reply(
                &call.id,
                &PermissionDecision::deny("This Session has closed."),
            );
        }
        self.relay.take();
        self.allowed.clear();
        self.session_id = None;
        self.root_turn = None;
        self.children.clear();
        self.events
            .drain(..)
            .chain(
                held.into_iter()
                    .map(|call| Event::PermissionCancelled(call.id)),
            )
            .collect()
    }
}

/// Builds the caller's permission request from `hook` and raw `call`, canonicalized
/// against `worktree`, assigning `agent_id` and the validated `tool_use_id`.
fn permission_request(
    hook: &HookCall,
    call: &Call,
    worktree: &Path,
    agent_id: Option<String>,
    tool_use_id: &str,
) -> PermissionRequest {
    let (tool_name, input) = crate::translate::tools::canonical(&call.tool, &call.input, worktree);
    let extra = Map::from_iter([(WAITED_SECS.to_owned(), hook.waited.as_secs().into())]);
    PermissionRequest {
        id: hook.id.clone(),
        tool_name,
        input,
        tool_use_id: Some(tool_use_id.to_owned()),
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id,
        extra,
    }
}
