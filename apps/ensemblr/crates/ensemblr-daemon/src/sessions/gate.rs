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
//!   (`Session::refusal_reaches_model`, Codex) steer the message in
//!   after;
//! - `SubmitPlan`: `crate::plans::submit` (once per tool call), then deny
//!   with `ensemblr_policy::reason::PLAN_SUBMITTED` and `interrupt`, the
//!   turn ending as `Notice::PlanSubmitted`;
//! - `Pass` on the hook: allow, so Claude Code's own permission flow runs;
//!   on a permission request, phase 6's `decide`, AFK approving an
//!   `Ask(ApprovalRequired)` and refusing an `Ask(OutsideWorkspace)`. A
//!   scratch write Plan Mode passed is first followed on disk
//!   ([`scratch_on_disk`]): the one call the gate answers with I/O.

use std::path::Path;

use ensemblr_claude::skill_command;
use ensemblr_core::HarnessId;
use ensemblr_core::permission::{AskReason, PermissionMode, RefuseReason};
use ensemblr_core::timeline::EntryKind;
use ensemblr_harness::{PermissionDecision, PermissionRequest, PermissionRequestId, STOPPED};
use ensemblr_policy::{Call, Gate, Moment, Refusal, Spelling, ToolKind, reason};
use ensemblr_protocol::{AgentFailure, Failure};
use tokio::time::Instant;

use super::actor::Actor;
use super::modes::Facts;

/// What the model is told when its plan is longer than phase 12's limit.
const PLAN_TOO_LONG: &str = "The plan is longer than Ensemblr keeps (60,000 characters). \
     Shorten it, then submit the whole plan again.";
/// What the model is told when its plan couldn't be saved.
const PLAN_NOT_SAVED: &str = "Ensemblr couldn't save the plan. Submit the whole plan again.";

impl Actor {
    /// A tool call about to run, from Claude Code's `PreToolUse` hook, or a
    /// command a skill runs while it loads, from its `PreSkillShellCommand`
    /// hook (ADR 0309). No permission request follows the second, so the
    /// Permission mode settles it here, whoever loaded the skill: Claude Code
    /// calls a message an agent sent the user's own.
    ///
    /// It is judged in the mode as it is now: a switch to Read only mid-turn
    /// holds for a tool the user allowed in Claude Code, which never asks
    /// again. A call to ask about holds the hook until the user answers
    /// (ADR 0145), since Claude Code would run a tool the user allowed in
    /// its own settings without asking anyone; it is refused before the
    /// hook's timeout, which would let it run.
    pub(super) async fn tool_gate(&mut self, request: PermissionRequest) {
        let parent_call = self.parent_call(&request);
        let mode = self.out.mode();
        match self.judge(&request, Some(mode)) {
            Gate::Pass if skill_command(&request).is_some() => {
                let deadline = Instant::now() + self.out.shared.config.tool_gate_hold;
                self.settle_mode(request, mode, parent_call, Some(deadline))
                    .await;
            }
            Gate::Pass => {
                self.answer_gate(&request.id, PermissionDecision::allow())
                    .await;
            }
            Gate::Refuse(refusal) => self.refuse(request, refusal, parent_call).await,
            Gate::Stopped => {
                self.answer_gate(&request.id, PermissionDecision::deny(STOPPED))
                    .await;
            }
            Gate::SubmitPlan { title, plan } => {
                self.submit_plan(request, title, plan, parent_call).await;
            }
            Gate::AskFirst { .. } => {
                let hold = request.hold_left(self.out.shared.config.tool_gate_hold);
                let deadline = Instant::now() + hold;
                self.ask_first(request, parent_call, Some(deadline)).await;
            }
        }
    }

    /// The gate's verdict on `request`, in the Workspace's Permission mode
    /// `mode` when the caller read it live, else the snapshot's. A write
    /// Plan Mode passed as a scratch file is checked again on disk.
    pub(super) fn judge(&self, request: &PermissionRequest, mode: Option<PermissionMode>) -> Gate {
        let shared = &self.out.shared;
        let facts = shared.agent.modes.facts(self.out.id);
        let place = (self.gate.worktree.as_path(), self.gate.root.as_deref());
        let planning = facts.as_ref().is_some_and(|facts| facts.modes.plan);
        let stopped = self.stop_hold.refuses(None);
        if let Some(refusal) = memory_on_disk(
            self.gate.memory_folder.as_deref(),
            &self.gate.worktree,
            request,
            Spelling::of(self.out.harness),
        ) {
            return Gate::Refuse(refusal);
        }
        match verdict_with_memory(
            facts.as_deref(),
            place,
            request,
            mode,
            stopped,
            self.gate.memory_folder.as_deref(),
        ) {
            Gate::Pass if planning => {
                scratch_on_disk(place, request).map_or(Gate::Pass, Gate::Refuse)
            }
            gate => gate,
        }
    }

    /// The call that launched the Subagent `request` comes from, if any.
    pub(super) fn parent_call(&self, request: &PermissionRequest) -> Option<String> {
        request
            .agent_id
            .as_ref()
            .and_then(|agent| self.gate.subagents.get(agent))
            .cloned()
    }

    /// Refuses `request` with `refusal`, recording its code and the
    /// [`recorded_tool`] name under `parent_call` and steering the message to
    /// Codex. Codex's Unvouched message already names the tool.
    pub(super) async fn refuse(
        &mut self,
        request: PermissionRequest,
        refusal: Refusal,
        parent_call: Option<String>,
    ) {
        let Refusal { code, message } = refusal;
        self.answer_gate(&request.id, PermissionDecision::deny(message.as_str()))
            .await;
        let name = recorded_tool(self.out.harness, &request);
        let kind = EntryKind::ToolRefused {
            request: request.id.as_str().to_owned(),
            tool: name.clone(),
            reason: code,
        };
        self.out.record(kind, parent_call).await;
        let tool = (self.out.harness != HarnessId::Codex || code != RefuseReason::Unvouched)
            .then_some(name.as_str());
        self.tell_model(tool, &message).await;
    }

    /// Steers `message` into the turn when the Harness cannot deliver refusal
    /// text itself (D11), naming the refused `tool` if supplied.
    pub(super) async fn tell_model(&mut self, tool: Option<&str>, message: &str) {
        if self.session.refusal_reaches_model() {
            return;
        }
        let text = tool.map_or_else(
            || message.to_owned(),
            |tool| format!("Ensemblr refused {tool}: {message}"),
        );
        if let Err(error) = self.session.steer(&text).await {
            tracing::warn!(session = %self.out.id, %error, "couldn't tell a Harness why a call was refused");
        }
    }

    /// Saves the submitted `plan` and optional `title` under `parent_call`,
    /// answers the `request` and ends the turn. If saving fails, the model
    /// receives a refusal and the turn continues.
    pub(super) async fn submit_plan(
        &mut self,
        request: PermissionRequest,
        title: Option<String>,
        plan: String,
        parent_call: Option<String>,
    ) {
        let call = request
            .tool_use_id
            .clone()
            .unwrap_or_else(|| request.id.as_str().to_owned());
        let shared = std::sync::Arc::clone(&self.out.shared);
        let submitted = crate::plans::submit(&shared, self.out.id, &call, title.as_deref(), &plan);
        let record = match submitted {
            Ok(record) => record,
            Err(failure) => {
                let message = match failure {
                    Failure::Agent(AgentFailure::NotPlanning { .. }) => reason::NOT_PLANNING,
                    Failure::Agent(AgentFailure::PlanTooLong { .. }) => PLAN_TOO_LONG,
                    _ => PLAN_NOT_SAVED,
                };
                self.answer_gate(&request.id, PermissionDecision::deny(message))
                    .await;
                self.tell_model(Some(&request.tool_name), message).await;
                return;
            }
        };
        let ends = PermissionDecision::Deny {
            message: reason::PLAN_SUBMITTED.to_owned(),
            interrupt: true,
        };
        self.out.normalizer.plan_submitted();
        self.answer_gate(&request.id, ends).await;
        let kind = EntryKind::Plan {
            title: record.title,
            path: record.path,
            revision: record.revision,
            markdown: plan,
        };
        self.out.record(kind, parent_call).await;
    }

    /// A call of a Connector set to Ask first: shown to the user as any
    /// approval, but never kept as an allowance, since every call asks.
    /// One held on the hook is refused at `hook_deadline`.
    pub(super) async fn ask_first(
        &mut self,
        request: PermissionRequest,
        parent_call: Option<String>,
        hook_deadline: Option<Instant>,
    ) {
        let key = super::approvals::ask_first_key(&request);
        self.ask_approval(
            request,
            AskReason::ConnectorAskFirst,
            key,
            parent_call,
            hook_deadline,
        )
        .await;
    }

    /// Answers the Harness for a call the gate decided.
    pub(super) async fn answer_gate(
        &mut self,
        id: &PermissionRequestId,
        decision: PermissionDecision,
    ) {
        if let Err(error) = self.session.answer_permission(id, decision).await {
            tracing::warn!(session = %self.out.id, %error, "couldn't answer a tool call's gate");
        }
    }
}

/// The name the timeline and a steered message give the tool of `request`, a
/// call refused on `harness`.
///
/// On Codex that is the name its hook reported, cleaned for display, since
/// `request.tool_name` is then the gate's stand-in for every MCP call. The
/// gate never judges by the reported name. Without one, and on every other
/// Harness, it is `tool_name`.
fn recorded_tool(harness: HarnessId, request: &PermissionRequest) -> String {
    request
        .display_name
        .as_deref()
        .filter(|_| harness == HarnessId::Codex)
        .map(ensemblr_policy::codex_tool_label)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| request.tool_name.clone())
}

/// The gate's verdict on `request` from a Session with `facts` working in
/// `worktree` (with the `root` worktree when that is a Child worktree). A
/// Session the snapshot doesn't hold is refused: the gate couldn't judge it.
/// An explicit `mode` overrides the snapshot's permission mode. `stopped` says
/// the user's Stop holds. `memory_folder` protects native memory files.
fn verdict_with_memory(
    facts: Option<&Facts>,
    (worktree, root): (&Path, Option<&Path>),
    request: &PermissionRequest,
    mode: Option<PermissionMode>,
    stopped: bool,
    memory_folder: Option<&Path>,
) -> Gate {
    let Some(facts) = facts else {
        return Gate::Refuse(Refusal::unreachable());
    };
    let moment = Moment {
        stopped,
        plan: facts.modes.plan,
        afk: facts.modes.afk,
        mode: mode.unwrap_or(facts.mode),
        role: facts.role,
        harness: facts.harness,
        spelling: Spelling::of(facts.harness),
        trusted: &facts.trusted,
        queue: &facts.queue,
        linked: &facts.linked,
        worktree,
        root,
        memory_folder,
        connectors: &facts.connectors,
        annotated: &facts.annotated,
    };
    let call = Call {
        tool: &request.tool_name,
        input: &request.input,
        sub_agent: request.agent_id.is_some(),
    };
    ensemblr_policy::gate_with_display_name(&moment, &call, request.display_name.as_deref())
}

/// Refuses a write in `request` whose resolved path reaches `projects`
/// from `worktree`, naming the save tool in `spelling`.
fn memory_on_disk(
    projects: Option<&Path>,
    worktree: &Path,
    request: &PermissionRequest,
    spelling: Spelling,
) -> Option<Refusal> {
    let projects = projects?;
    let ToolKind::Write { path, from } = ensemblr_policy::kind(&request.tool_name, &request.input)
    else {
        return None;
    };
    [path, from]
        .into_iter()
        .flatten()
        .any(|path| {
            ensemblr_core::permission::in_claude_memory(
                &super::approvals::resolve(Path::new(path), worktree),
                worktree,
                projects,
            )
        })
        .then(|| Refusal::harness_memory(spelling))
}

/// Returns the verdict for test `request` using `facts`, `place`, `mode`
/// and `stopped`, without shared memory enforcement.
#[cfg(test)]
fn verdict(
    facts: Option<&Facts>,
    place: (&Path, Option<&Path>),
    request: &PermissionRequest,
    mode: Option<PermissionMode>,
    stopped: bool,
) -> Gate {
    verdict_with_memory(facts, place, request, mode, stopped, None)
}

/// The refusal of `request`, a write Plan Mode passed as a scratch file
/// from a Session in `worktree` (with the `root` worktree when that is a
/// child), when a path it names leaves the scratch folders once the disk
/// resolves it: the gate reads the path as written, and a link in
/// `.context/` would lead out (`ensemblr_policy::in_scratch`). `None` for
/// any other call.
fn scratch_on_disk(
    (worktree, root): (&Path, Option<&Path>),
    request: &PermissionRequest,
) -> Option<Refusal> {
    let ToolKind::Write { path, from } = ensemblr_policy::kind(&request.tool_name, &request.input)
    else {
        return None;
    };
    [path, from].into_iter().flatten().find_map(|path| {
        let target = super::approvals::resolve(Path::new(path), worktree);
        (!ensemblr_policy::in_scratch(worktree, root, &target))
            .then(|| Refusal::outside_scratch(&request.tool_name, &target))
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::HarnessId;
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::permission::{PermissionMode, RefuseReason};
    use ensemblr_core::queue::QueueSettings;
    use ensemblr_harness::{PermissionRequest, PermissionRequestId};
    use ensemblr_policy::Gate;
    use serde_json::{Map, json};

    use super::{memory_on_disk, recorded_tool, scratch_on_disk, verdict};
    use crate::sessions::modes::Facts;
    use ensemblr_policy::Spelling;

    fn write() -> PermissionRequest {
        write_to("a.rs")
    }

    fn write_to(file: &str) -> PermissionRequest {
        PermissionRequest {
            id: PermissionRequestId::new("gate-1".to_owned()),
            tool_name: "Write".to_owned(),
            input: json!({"file_path": file, "content": ""}),
            tool_use_id: Some("call-1".to_owned()),
            display_name: None,
            description: None,
            decision_reason: None,
            blocked_path: None,
            agent_id: None,
            extra: Map::new(),
        }
    }

    fn facts(plan: bool) -> Facts {
        Facts {
            modes: SessionModes { plan, afk: false },
            plan_pending: false,
            mode: PermissionMode::WorkspaceTrusted,
            harness: HarnessId::ClaudeCode,
            trusted: Vec::new(),
            annotated: Vec::new(),
            queue: QueueSettings::default(),
            linked: Vec::new(),
            running: true,
            role: ensemblr_policy::Role::Root,
            mechanism: ensemblr_policy::brief::Mechanism::Ensemblr,
            connectors: Vec::new(),
        }
    }

    #[test]
    fn an_unreachable_classifier_blocks_the_call() {
        let worktree = Path::new("/work");

        let unknown = verdict(None, (worktree, None), &write(), None, false);

        let Gate::Refuse(refusal) = unknown else {
            panic!("a Session the gate can't read passed: {unknown:?}");
        };
        assert_eq!(refusal.code, RefuseReason::Unreachable);
    }

    #[test]
    fn codex_hook_refusal_names_the_reported_tool() {
        let name = "mcp__plugin__get_issue";
        let request = PermissionRequest {
            tool_name: "Codex MCP tool".to_owned(),
            display_name: Some(name.to_owned()),
            ..write()
        };
        let codex = Facts {
            harness: HarnessId::Codex,
            ..facts(true)
        };
        let Gate::Refuse(refusal) = verdict(
            Some(&codex),
            (Path::new("/work"), None),
            &request,
            None,
            false,
        ) else {
            panic!("an unvouched tool passed");
        };
        assert_eq!(refusal.code, RefuseReason::Unvouched);
        assert!(refusal.message.contains(name), "{}", refusal.message);
        assert!(!refusal.message.contains("Codex MCP tool"));
    }

    /// Returns a request as the Codex hook hands on an MCP call that
    /// reported `name`.
    fn codex_mcp(name: Option<&str>) -> PermissionRequest {
        PermissionRequest {
            tool_name: "Codex MCP tool".to_owned(),
            display_name: name.map(str::to_owned),
            ..write()
        }
    }

    #[test]
    fn a_recorded_codex_name_is_cleaned_and_falls_back_to_the_gates_own() {
        let hostile = format!("mcp__a__b`\n\u{1b}{}", "c".repeat(400));

        let cleaned = recorded_tool(HarnessId::Codex, &codex_mcp(Some(&hostile)));

        assert!(cleaned.starts_with("mcp__a__bccc"), "{cleaned}");
        assert!(cleaned.chars().count() <= 256, "{}", cleaned.len());
        assert!(!cleaned.contains(|c: char| c.is_control() || c == '`'));
        for unnamed in [None, Some(""), Some("`\n")] {
            let recorded = recorded_tool(HarnessId::Codex, &codex_mcp(unnamed));
            assert_eq!(recorded, "Codex MCP tool", "{unnamed:?}");
        }
        let claude = PermissionRequest {
            display_name: Some("Save a file".to_owned()),
            ..write()
        };
        assert_eq!(recorded_tool(HarnessId::ClaudeCode, &claude), "Write");
    }

    #[test]
    fn the_moment_is_the_sessions_and_a_live_mode_wins_over_the_snapshot() {
        let worktree = Path::new("/work");
        let trusting = facts(false);

        assert_eq!(
            verdict(Some(&trusting), (worktree, None), &write(), None, false),
            Gate::Pass
        );
        let read_only = Some(PermissionMode::ReadOnly);
        assert!(matches!(
            verdict(
                Some(&trusting),
                (worktree, None),
                &write(),
                read_only,
                false
            ),
            Gate::Refuse(_)
        ));
        assert!(matches!(
            verdict(Some(&facts(true)), (worktree, None), &write(), None, false),
            Gate::Refuse(_)
        ));
    }

    /// What the Permission mode decides about a write to `file` from a
    /// Session in `worktree`, with the `root` worktree when that is a child,
    /// placed as the Session's gate places it (the cwd is its worktree, ADR
    /// 0206).
    fn writes(
        worktree: &str,
        root: Option<&str>,
        file: &str,
    ) -> ensemblr_core::permission::Decision {
        use ensemblr_core::permission::{Place, ToolClass, decide};
        let context =
            crate::sessions::approvals::context_of(Path::new(worktree), root.map(Path::new));
        let place = Place {
            worktree: Path::new(worktree),
            context: &context,
            claude_projects: None,
        };
        let class = ToolClass::Write {
            paths: vec![file.into()],
        };
        decide(
            PermissionMode::WorkspaceTrusted,
            &class,
            &place,
            &std::collections::BTreeSet::new(),
        )
    }

    #[test]
    fn a_session_in_a_child_writes_the_roots_context_and_nothing_else_of_the_root() {
        use ensemblr_core::permission::Decision;
        let child = "/ensemblr/worktrees/repo/ws/parser";
        let root = "/ensemblr/workspaces/repo/ws";
        let place = (Path::new(child), Some(Path::new(root)));
        let trusting = facts(false);
        let judged = |file: &str| verdict(Some(&trusting), place, &write_to(file), None, false);

        assert_eq!(judged("src/lib.rs"), Gate::Pass);
        assert_eq!(writes(child, Some(root), "src/lib.rs"), Decision::Allow);
        let notes = format!("{root}/.context/notes.md");
        assert_eq!(judged(&notes), Gate::Pass);
        assert_eq!(writes(child, Some(root), &notes), Decision::Allow);
        let Gate::Refuse(refusal) = judged(&format!("{root}/src/lib.rs")) else {
            panic!("a child wrote in the root");
        };
        assert_eq!(refusal.code, RefuseReason::OtherWorktree);
    }

    #[test]
    fn a_session_in_the_root_asks_to_write_in_a_childs_folder() {
        use ensemblr_core::permission::{AskReason, Decision};
        let child = "/ensemblr/worktrees/repo/ws/parser";
        let root = "/ensemblr/workspaces/repo/ws";

        assert_eq!(writes(root, None, "src/lib.rs"), Decision::Allow);
        assert_eq!(
            writes(root, None, &format!("{child}/src/lib.rs")),
            Decision::Ask(AskReason::OutsideWorkspace)
        );
    }

    #[test]
    fn a_planning_scratch_write_passes_until_a_link_leads_it_out() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(worktree.join(".context")).unwrap();
        std::fs::create_dir_all(worktree.join("src")).unwrap();
        std::os::unix::fs::symlink(worktree.join("src"), worktree.join(".context/out")).unwrap();
        let place = (worktree.as_path(), None);
        let planning = facts(true);
        let judged = |file: &str| {
            let request = write_to(file);
            match verdict(Some(&planning), place, &request, None, false) {
                Gate::Pass => scratch_on_disk(place, &request).map_or(Gate::Pass, Gate::Refuse),
                gate => gate,
            }
        };

        assert_eq!(judged(".context/notes.md"), Gate::Pass);
        let Gate::Refuse(refusal) = judged(".context/out/lib.rs") else {
            panic!("a link out of .context/ was written through");
        };
        assert_eq!(refusal.code, RefuseReason::PlanMode);
        assert!(matches!(judged(".context/plans/p.md"), Gate::Refuse(_)));
        assert!(matches!(judged("src/lib.rs"), Gate::Refuse(_)));
    }
    /// Resolved native memory writes are caught through links and missing parents.
    #[test]
    fn native_memory_on_disk_resolves_links_and_missing_parents() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = std::fs::canonicalize(dir.path()).unwrap();
        let projects = worktree.join("projects");
        let memory = projects.join("repo/memory");
        std::fs::create_dir_all(&memory).unwrap();
        std::os::unix::fs::symlink(&memory, worktree.join("linked")).unwrap();
        std::os::unix::fs::symlink(memory.join("missing/parent"), worktree.join("dangling"))
            .unwrap();
        for path in ["linked/note.md", "dangling/note.md"] {
            let request = write_to(path);
            let refused =
                memory_on_disk(Some(&projects), &worktree, &request, Spelling::Mcp).unwrap();
            assert_eq!(refused.code, RefuseReason::HarnessMemory);
            assert!(memory_on_disk(None, &worktree, &request, Spelling::Mcp).is_none());
            let moved = PermissionRequest {
                input: json!({"file_path": "note.md", "moved_from": path}),
                ..write_to("note.md")
            };
            assert_eq!(
                memory_on_disk(Some(&projects), &worktree, &moved, Spelling::Mcp)
                    .unwrap()
                    .code,
                RefuseReason::HarnessMemory,
            );
        }
    }
}
