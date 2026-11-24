//! Permission requests and Questions (ADR 0109, as Concierge ADR 0084):
//! the daemon answers every request a Harness sends by the Workspace's
//! Permission mode (`ensemblr_core::permission::decide`). An Allow is
//! answered at once and leaves no entry; a Refuse is answered `deny` and
//! recorded as `ToolRefused`; an Ask waits for the user, with the Session
//! `AwaitingApproval`. Questions always wait, `AwaitingAnswer`. What
//! "Allow for this session" allows is kept in `session_allowances`, so it
//! outlives a restart. Pending requests live in memory only: they die with
//! the Harness process.
//!
//! Phase 11 (Builder B): every request asks the gate first (`gate.rs`);
//! under Read only a call the gate passed is a read (ADR 0109 over phase
//! 6's table, Q22). While AFK is on, an `Ask(ApprovalRequired)` is
//! approved, an `Ask(OutsideWorkspace)` refused with what to do instead,
//! and Questions refused the same way, so nothing waits on an absent user.
//! A plan that waits for review shows the Session `AwaitingPlanReview`.
//! The gate's snapshot of the Session ([`super::modes::Modes`]) lives as
//! long as this does.
//!
//! Phase 12 (Builder C): a call of one of Ensemblr's own control tools
//! is allowed at once, since the control layer judges it itself (no
//! double ask); `ask_user_question`'s Questions take the same slot as a
//! Harness's own ([`ask`]), one at a time, withdrawn when the turn ends or
//! the call goes away.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::permission::{
    ApprovalAnswer, AskReason, Decision, PermissionMode, Place, RefuseReason, ToolClass,
    allowance_key, classify, decide,
};
use ensemblr_core::timeline::{EntryKind, QuestionChoice, QuestionItem};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::{
    BackgroundStarted, PermissionDecision, PermissionRequest, PermissionRequestId, QuestionRequest,
    Reply, ReplyError, Session, SessionError,
};
use ensemblr_policy::{Gate as Verdict, Refusal, reason};
use ensemblr_protocol::{
    Failure, PendingApproval, PendingQuestion, QuestionAnswer, QuestionReply, ReplyProblem,
    SessionState,
};
use rusqlite::params;
use tokio::sync::oneshot;
use tokio::time::Instant;

mod asked;

pub(crate) use self::asked::{Answered, Asked, ask, confirming};
use super::actor::Actor;
use crate::shared::Shared;

/// What the model is told when a Read only Workspace refuses a call. For
/// the model, not the user (ADR 0115).
const READ_ONLY: &str =
    "This workspace is Read only, so Ensemblr refused this call. Reads still work.";
/// What the model is told when the user denies a call.
const DENIED: &str = "The user denied this call.";
/// What the model is told when a held call waited too long for the user.
const UNANSWERED: &str = "Nobody answered in time; ask again if you still need it.";
/// The tool every Harness asks its Questions under.
const QUESTIONS: &str = "AskUserQuestion";
/// What an Ask first approval's key starts with: never an allowance.
const ASK_FIRST: &str = "ask-first:";

/// The key of an Ask first approval for `request`: its call's id.
pub(super) fn ask_first_key(request: &PermissionRequest) -> String {
    let call = request
        .tool_use_id
        .as_deref()
        .unwrap_or(request.id.as_str());
    format!("{ASK_FIRST}{call}")
}

/// A Session's permission state.
#[derive(Debug)]
pub(super) struct Gate {
    /// The daemon, whose snapshot of the Session this keeps.
    shared: Arc<Shared>,
    /// The Session.
    id: SessionId,
    /// What "Allow for this session" allowed.
    allowances: BTreeSet<String>,
    /// The requests waiting for the user, oldest first.
    pending: Vec<Pending>,
    /// Each Subagent's launching call, by the Harness's id for it.
    pub(super) subagents: HashMap<String, String>,
    /// The worktree, canonical.
    pub(super) worktree: PathBuf,
    /// The root worktree, canonical, when the Session works in a Child
    /// worktree (ADR 0207).
    pub(super) root: Option<PathBuf>,
    /// The `.context/` it writes without asking: the root's, which a
    /// Session in a child shares (its own lies inside its worktree).
    context: PathBuf,
    /// Claude Code's `projects` folder, as the disk has it, on a Claude
    /// Code Session: its `<project>/memory/` files are written without
    /// asking (ADR 0198).
    claude_projects: Option<PathBuf>,
    /// Its tab was closed while a turn ran (phase 12's `close_tab`): it
    /// shows closed, and stops once the turn ends.
    pub(super) closing: bool,
    /// The calls of Ask first Connectors the user allowed on Claude Code's
    /// hook, by key, so its permission request that may follow doesn't
    /// ask again (ADR 0145).
    approved_first: BTreeSet<String>,
}

impl Drop for Gate {
    /// The actor ended: the gate's snapshot of the Session goes, and the
    /// inhibitor hears that its turn, if one ran, is over.
    fn drop(&mut self) {
        // A Session started again already has its next actor's snapshot.
        if self.shared.sessions.commands(self.id).is_none() {
            self.shared.agent.modes.forget(self.id);
        }
        crate::power::update(&self.shared);
    }
}

/// A request waiting for the user.
#[derive(Debug)]
enum Pending {
    Approval {
        id: PermissionRequestId,
        /// The Subagent it came from, which outlives the turn.
        agent: Option<String>,
        key: String,
        shown: PendingApproval,
        /// For a call held on Claude Code's hook: when the daemon refuses
        /// it, before the hook's timeout would let it through.
        hook_deadline: Option<Instant>,
    },
    Question {
        request: QuestionRequest,
        shown: PendingQuestion,
    },
    /// `ask_user_question`'s Questions (phase 12): answered through
    /// `reply`, never the Harness.
    Asked {
        request: QuestionRequest,
        shown: PendingQuestion,
        reply: oneshot::Sender<Answered>,
    },
}

impl Pending {
    fn id(&self) -> &str {
        match self {
            Self::Approval { id, .. } => id.as_str(),
            Self::Question { request, .. } | Self::Asked { request, .. } => request.id.as_str(),
        }
    }

    const fn hook_deadline(&self) -> Option<Instant> {
        match self {
            Self::Approval { hook_deadline, .. } => *hook_deadline,
            Self::Question { .. } | Self::Asked { .. } => None,
        }
    }
}

/// When the first call held on the hook must be refused.
fn next_deadline(pending: &[Pending]) -> Option<Instant> {
    pending.iter().filter_map(Pending::hook_deadline).min()
}

/// The calls held on the hook whose deadline came by `now`, taken out.
fn take_expired(pending: &mut Vec<Pending>, now: Instant) -> Vec<Pending> {
    pending
        .extract_if(.., |held| {
            held.hook_deadline().is_some_and(|due| due <= now)
        })
        .collect()
}

impl Gate {
    /// `session`'s allowances from the store, and nothing pending; the
    /// gate's snapshot of it taken.
    pub(super) fn load(
        shared: &Arc<Shared>,
        session: SessionId,
        workspace: WorkspaceId,
        harness: HarnessId,
        worktree: &Path,
    ) -> Self {
        if let Some(facts) = super::modes::read_facts(shared, session) {
            shared.agent.modes.put(session, facts);
        } else {
            tracing::warn!(%session, "a Session started without a record; the gate refuses its calls");
        }
        let allowances = shared
            .state
            .store()
            .read(|sql| {
                let mut select =
                    sql.prepare_cached("SELECT key FROM session_allowances WHERE session = ?1")?;
                let keys = select
                    .query_map([session.to_string()], |row| row.get::<_, String>(0))?
                    .collect::<Result<BTreeSet<_>, _>>()?;
                Ok(keys)
            })
            .unwrap_or_else(|error| {
                tracing::warn!(%session, %error, "couldn't read a Session's allowances");
                BTreeSet::new()
            });
        let worktree = std::fs::canonicalize(worktree).unwrap_or_else(|_| worktree.to_owned());
        let root = root_worktree(shared, workspace, session);
        // Resolved as a write's path is, so the two compare.
        let claude_projects =
            matches!(harness, HarnessId::ClaudeCode | HarnessId::Fake).then(|| {
                let projects = shared.config.harness_homes.home.join(".claude/projects");
                resolve(&projects, &worktree)
            });
        Self {
            shared: Arc::clone(shared),
            id: session,
            allowances,
            pending: Vec::new(),
            subagents: HashMap::new(),
            context: context_of(&worktree, root.as_deref()),
            claude_projects,
            worktree,
            root,
            closing: false,
            approved_first: BTreeSet::new(),
        }
    }

    /// A Subagent started: its requests name its launching call.
    pub(super) fn subagent(&mut self, started: &BackgroundStarted) {
        self.subagents
            .insert(started.id.clone(), started.call.clone());
    }

    /// The state for a Session the normalizer says is in `state`: waiting
    /// for the user while a request is pending.
    pub(super) fn state(&self, state: SessionState) -> SessionState {
        let waiting = |approval: bool| {
            self.pending
                .iter()
                .any(|pending| matches!(pending, Pending::Approval { .. }) == approval)
        };
        let plan_waits = || {
            self.shared
                .agent
                .modes
                .facts(self.id)
                .is_some_and(|facts| facts.plan_pending)
        };
        if self.closing {
            SessionState::Closed
        } else if waiting(true) || crate::control::confirming(&self.shared, self.id) {
            SessionState::AwaitingApproval
        } else if waiting(false) {
            SessionState::AwaitingAnswer
        } else if state == SessionState::Idle && plan_waits() {
            SessionState::AwaitingPlanReview
        } else {
            state
        }
    }

    /// AFK is on for the Session.
    fn afk(&self) -> bool {
        self.shared
            .agent
            .modes
            .facts(self.id)
            .is_some_and(|facts| facts.modes.afk)
    }

    fn place(&self) -> Place<'_> {
        Place {
            worktree: &self.worktree,
            context: &self.context,
            claude_projects: self.claude_projects.as_deref(),
        }
    }

    /// `class` with the paths it writes resolved as the disk has them.
    fn resolved(&self, class: ToolClass) -> ToolClass {
        match class {
            ToolClass::Write { paths } => ToolClass::Write {
                paths: paths
                    .iter()
                    .map(|path| resolve(path, &self.worktree))
                    .collect(),
            },
            class => class,
        }
    }

    /// Whether the user allowed `request`'s call already, on the hook;
    /// forgotten once used.
    fn approved_first(&mut self, request: &PermissionRequest) -> bool {
        self.approved_first.remove(&ask_first_key(request))
    }

    /// When the first call held on the hook must be refused.
    pub(super) fn next_deadline(&self) -> Option<Instant> {
        next_deadline(&self.pending)
    }

    fn position(&self, request: &str) -> Option<usize> {
        self.pending
            .iter()
            .position(|pending| pending.id() == request)
    }
}

/// The `.context/` a Session in `worktree` writes without asking: the
/// `root` worktree's when it works in a child, which shares it (ADR 0207).
pub(super) fn context_of(worktree: &Path, root: Option<&Path>) -> PathBuf {
    root.unwrap_or(worktree).join(".context")
}

/// The root worktree of `workspace`, canonical, when `session` works in one
/// of its Child worktrees; `None` when it works in the root.
fn root_worktree(shared: &Shared, workspace: WorkspaceId, session: SessionId) -> Option<PathBuf> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace)?;
    entry.workspace.sessions.get(&session)?.worktree?;
    let root = &entry.place.path;
    Some(std::fs::canonicalize(root).unwrap_or_else(|_| root.clone()))
}

impl Actor {
    /// A permission request: the gate first, then answered at once,
    /// refused, or held for the user, as the Workspace's mode says.
    pub(super) async fn permission(&mut self, request: PermissionRequest) {
        let parent_call = self.parent_call(&request);
        let mode = self.out.mode();
        match self.judge(&request, Some(mode)) {
            Verdict::Pass => {}
            Verdict::Refuse(refusal) => return self.refuse(request, refusal, parent_call).await,
            Verdict::SubmitPlan { title, plan } => {
                return self.submit_plan(request, title, plan, parent_call).await;
            }
            // Asked once: the hook asked already, and the user said yes.
            Verdict::AskFirst { .. } if self.gate.approved_first(&request) => {
                return self.answer(&request.id, PermissionDecision::allow()).await;
            }
            Verdict::AskFirst { .. } => return self.ask_first(request, parent_call, None).await,
        }
        // The control layer judges its own tools (phase 12): asking here
        // too would ask twice.
        if self.controls(&request.tool_name) {
            return self.answer(&request.id, PermissionDecision::allow()).await;
        }
        // Under Read only the gate classified the call, and it passed as a
        // read (ADR 0109 over phase 6's table, Q22).
        let class = if mode == PermissionMode::ReadOnly {
            ToolClass::Read
        } else {
            self.gate
                .resolved(classify(&request.tool_name, &request.input))
        };
        if let Some(refusal) = self
            .linked_write(&request.tool_name, &class)
            .or_else(|| self.other_worktree_write(&request.tool_name, &class))
        {
            return self.refuse(request, refusal, parent_call).await;
        }
        let key = allowance_key(
            &request.tool_name,
            &request.input,
            &class,
            &self.gate.place(),
        );
        let allowed: BTreeSet<String> = self
            .gate
            .allowances
            .get(&key)
            .cloned()
            .into_iter()
            .collect();
        match decide(mode, &class, &self.gate.place(), &allowed) {
            Decision::Allow => {
                self.answer(&request.id, PermissionDecision::allow()).await;
            }
            // AFK approves only what Approval required would ask about, and
            // refuses what needs the user's own confirmation.
            Decision::Ask(AskReason::ApprovalRequired) if self.gate.afk() => {
                self.answer(&request.id, PermissionDecision::allow()).await;
            }
            Decision::Ask(AskReason::OutsideWorkspace) if self.gate.afk() => {
                let refusal = Refusal {
                    code: RefuseReason::Afk,
                    message: reason::AFK_OUTSIDE.to_owned(),
                };
                self.refuse(request, refusal, parent_call).await;
            }
            Decision::Refuse(reason) => {
                self.answer(&request.id, PermissionDecision::deny(READ_ONLY))
                    .await;
                let kind = EntryKind::ToolRefused {
                    request: request.id.as_str().to_owned(),
                    tool: request.tool_name,
                    reason,
                };
                self.out.record(kind, parent_call).await;
            }
            Decision::Ask(reason) => {
                self.ask_approval(request, reason, key, parent_call, None)
                    .await;
            }
        }
    }

    /// Whether `tool` is one of Ensemblr's control tools as this
    /// Session's Harness spells them.
    fn controls(&self, tool: &str) -> bool {
        ensemblr_policy::Spelling::of(self.out.harness).controls(tool)
    }

    /// The refusal of a write whose resolved path lies under one of the
    /// Session's linked directories as the disk has them: the gate compares
    /// spellings, and a symlink or an alias (`/tmp` on macOS) slips past it.
    fn linked_write(&self, tool: &str, class: &ToolClass) -> Option<Refusal> {
        let ToolClass::Write { paths } = class else {
            return None;
        };
        let dirs = crate::links::real(&self.out.shared, self.out.id);
        paths.iter().find_map(|path| {
            let dir = dirs.iter().find(|dir| path.starts_with(dir))?;
            Some(Refusal::linked(tool, path, dir))
        })
    }

    /// The refusal of a write, its path resolved as the disk has it, from a
    /// Session in a Child worktree into the root outside its `.context/`, or
    /// into a sibling child: the gate compares spellings, and a symlink or
    /// `~` slips past it (ADR 0207).
    fn other_worktree_write(&self, tool: &str, class: &ToolClass) -> Option<Refusal> {
        let ToolClass::Write { paths } = class else {
            return None;
        };
        let root = self.gate.root.as_deref()?;
        let worktree = &self.gate.worktree;
        paths
            .iter()
            .find(|path| ensemblr_policy::in_other_worktree(worktree, root, path))
            .map(|path| Refusal::other_worktree(tool, path, worktree, &self.gate.context))
    }

    pub(super) async fn ask_approval(
        &mut self,
        request: PermissionRequest,
        reason: AskReason,
        key: String,
        parent_call: Option<String>,
        hook_deadline: Option<Instant>,
    ) {
        let shown = PendingApproval {
            request: request.id.as_str().to_owned(),
            tool: request.tool_name.clone(),
            input: request.input.clone(),
            reason,
            parent_call: parent_call.clone(),
        };
        let kind = EntryKind::ApprovalRequested {
            request: shown.request.clone(),
            tool: request.tool_name,
            input: request.input,
            reason,
        };
        self.out.record(kind, parent_call).await;
        self.gate.pending.push(Pending::Approval {
            id: request.id,
            agent: request.agent_id,
            key,
            shown,
            hook_deadline,
        });
        self.publish_gate();
    }

    /// Refuses each call held on the hook past its deadline (ADR 0145):
    /// its card is withdrawn, the timeline says nobody answered, and the
    /// model reads why. The hook's own timeout would let the call run.
    pub(super) async fn refuse_unanswered(&mut self) {
        let expired = take_expired(&mut self.gate.pending, Instant::now());
        if expired.is_empty() {
            return;
        }
        for pending in expired {
            let Pending::Approval { id, shown, .. } = pending else {
                continue;
            };
            self.answer_gate(&id, PermissionDecision::deny(UNANSWERED))
                .await;
            self.withdraw_entry(id.as_str()).await;
            let kind = EntryKind::ToolRefused {
                request: id.as_str().to_owned(),
                tool: shown.tool.clone(),
                reason: RefuseReason::Unanswered,
            };
            self.out.record(kind, shown.parent_call).await;
            self.tell_model(&shown.tool, UNANSWERED).await;
        }
        self.publish_gate();
    }

    /// Questions: held for the user, but refused with what to do instead
    /// while AFK is on (D10: every Harness hands the refusal on).
    pub(super) async fn question(&mut self, request: QuestionRequest) {
        if self.gate.afk() {
            let refused = request.refuse(reason::AFK_QUESTION);
            self.answer(&request.id, refused).await;
            let kind = EntryKind::ToolRefused {
                request: request.id.as_str().to_owned(),
                tool: QUESTIONS.to_owned(),
                reason: RefuseReason::Afk,
            };
            self.out.record(kind, None).await;
            self.tell_model(QUESTIONS, reason::AFK_QUESTION).await;
            return;
        }
        let questions: Vec<QuestionItem> = request.questions.iter().map(item).collect();
        let shown = PendingQuestion {
            request: request.id.as_str().to_owned(),
            questions: questions.clone(),
            parent_call: None,
        };
        let kind = EntryKind::QuestionAsked {
            request: shown.request.clone(),
            questions,
        };
        self.out.record(kind, None).await;
        self.gate.pending.push(Pending::Question { request, shown });
        self.publish_gate();
    }

    /// The Harness withdrew a request.
    pub(super) async fn withdrawn(&mut self, request: &PermissionRequestId) {
        if let Some(index) = self.gate.position(request.as_str()) {
            self.gate.pending.remove(index);
            self.withdraw_entry(request.as_str()).await;
            self.publish_gate();
        }
    }

    /// The turn ended: what its main thread asked dies with it. A
    /// Subagent's request outlives the turn, as Claude Code keeps it. The
    /// inhibitor hears that the turn is over.
    pub(super) async fn turn_over(&mut self) {
        let shared = &self.out.shared;
        shared
            .agent
            .modes
            .change(self.out.id, |facts| facts.running = false);
        crate::power::update(shared);
        let gone: Vec<Pending> = self
            .gate
            .pending
            .extract_if(.., |pending| {
                !matches!(pending, Pending::Approval { agent: Some(_), .. })
            })
            .collect();
        for pending in &gone {
            self.withdraw_entry(pending.id()).await;
        }
        if !gone.is_empty() || !self.gate.pending.is_empty() {
            self.publish_gate();
        }
    }

    async fn withdraw_entry(&mut self, request: &str) {
        let kind = EntryKind::ApprovalWithdrawn {
            request: request.to_owned(),
        };
        self.out.record(kind, None).await;
    }

    /// `AnswerApproval`.
    pub(super) async fn answer_approval(
        &mut self,
        request: &str,
        answer: ApprovalAnswer,
    ) -> Result<(), Failure> {
        let unknown = || Failure::UnknownPrompt {
            request: request.to_owned(),
        };
        let index = self
            .gate
            .position(request)
            .filter(|index| {
                matches!(
                    self.gate.pending.get(*index),
                    Some(Pending::Approval { .. })
                )
            })
            .ok_or_else(unknown)?;
        let Pending::Approval {
            id,
            key,
            hook_deadline,
            ..
        } = self.gate.pending.remove(index)
        else {
            return Err(unknown());
        };
        match kept(&key, hook_deadline.is_some(), answer) {
            Kept::UntilItsRequest => {
                self.gate.approved_first.insert(key);
            }
            Kept::ForTheSession => self.allow(key),
            Kept::Nothing => {}
        }
        let decision = match answer {
            ApprovalAnswer::Allow | ApprovalAnswer::AllowForSession => PermissionDecision::allow(),
            ApprovalAnswer::Deny => PermissionDecision::deny(DENIED),
        };
        self.settle(&id, decision).await?;
        let kind = EntryKind::ApprovalAnswered {
            request: request.to_owned(),
            answer,
        };
        self.out.record(kind, None).await;
        self.publish_gate();
        Ok(())
    }

    /// `AnswerQuestion`. Replies that don't fit leave the Questions waiting.
    pub(super) async fn answer_question(
        &mut self,
        request: &str,
        answer: QuestionAnswer,
    ) -> Result<(), Failure> {
        let unknown = || Failure::UnknownPrompt {
            request: request.to_owned(),
        };
        let index = self.gate.position(request).ok_or_else(unknown)?;
        if matches!(self.gate.pending.get(index), Some(Pending::Asked { .. })) {
            return self.answer_asked(index, request, answer).await;
        }
        let Some(Pending::Question { request: asked, .. }) = self.gate.pending.get(index) else {
            return Err(unknown());
        };
        let (decision, answers, declined) = match answer {
            QuestionAnswer::Replies { replies } => {
                let replies: Vec<Reply> = replies.into_iter().map(reply).collect();
                let answers = asked.answer(&replies).map_err(|error| problem(&error))?;
                (answers.decision, answers.answers, false)
            }
            QuestionAnswer::Decline => (asked.decline(), Vec::new(), true),
        };
        let id = asked.id.clone();
        self.gate.pending.remove(index);
        self.settle(&id, decision).await?;
        let kind = EntryKind::QuestionAnswered {
            request: request.to_owned(),
            answers,
            declined,
        };
        self.out.record(kind, None).await;
        self.publish_gate();
        Ok(())
    }

    /// Answers the Harness for a request the user answered. One it no
    /// longer waits on was withdrawn.
    async fn settle(
        &mut self,
        id: &PermissionRequestId,
        decision: PermissionDecision,
    ) -> Result<(), Failure> {
        match self.session.answer_permission(id, decision).await {
            Ok(()) => Ok(()),
            Err(SessionError::UnknownPermissionRequest(_)) => {
                self.withdraw_entry(id.as_str()).await;
                self.publish_gate();
                Err(Failure::UnknownPrompt {
                    request: id.as_str().to_owned(),
                })
            }
            Err(error) => {
                tracing::warn!(session = %self.out.id, %error, "couldn't answer a Harness");
                Err(Failure::SessionNotRunning {
                    session: self.out.id,
                })
            }
        }
    }

    /// Answers the Harness for a request the daemon decided.
    async fn answer(&mut self, id: &PermissionRequestId, decision: PermissionDecision) {
        if let Err(error) = self.session.answer_permission(id, decision).await {
            tracing::warn!(session = %self.out.id, %error, "couldn't answer a permission request");
        }
    }

    /// Remembers `key` for the rest of the Session, in the store too.
    fn allow(&mut self, key: String) {
        let session = self.out.id;
        let stored = self.out.shared.state.store().local(|sql| {
            sql.execute(
                "INSERT OR IGNORE INTO session_allowances (session, key) VALUES (?1, ?2)",
                params![session.to_string(), key],
            )?;
            Ok(())
        });
        if let Err(error) = stored {
            tracing::warn!(%session, %error, "couldn't keep an allowance");
        }
        self.gate.allowances.insert(key);
    }

    /// The pending requests to the detail, and the state they put the
    /// Session in.
    pub(super) fn publish_gate(&self) {
        let mut approvals = Vec::new();
        let mut questions = Vec::new();
        for pending in &self.gate.pending {
            match pending {
                Pending::Approval { shown, .. } => approvals.push(shown.clone()),
                Pending::Question { shown, .. } | Pending::Asked { shown, .. } => {
                    questions.push(shown.clone());
                }
            }
        }
        self.out.feed.update_detail(|detail| {
            detail.approvals = approvals;
            detail.questions = questions;
        });
        let state = self.gate.state(self.out.state);
        self.out.feed.set_state(&self.out.shared.live.hub, state);
    }
}

/// What an answer to an approval leaves behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// An Ask first call allowed on the hook: its permission request,
    /// which may follow, doesn't ask again, and takes it out.
    UntilItsRequest,
    /// "Allow for this session": the same kind of call is allowed after.
    ForTheSession,
    Nothing,
}

/// What answering the approval `key`, asked on the hook or not, with
/// `answer` keeps. An Ask first call is never an allowance, and one asked
/// on a permission request has nothing to follow it.
fn kept(key: &str, on_hook: bool, answer: ApprovalAnswer) -> Kept {
    let first = key.starts_with(ASK_FIRST);
    match answer {
        ApprovalAnswer::Deny => Kept::Nothing,
        _ if first && on_hook => Kept::UntilItsRequest,
        ApprovalAnswer::AllowForSession if !first => Kept::ForTheSession,
        ApprovalAnswer::Allow | ApprovalAnswer::AllowForSession => Kept::Nothing,
    }
}

/// A Question as the timeline and the detail show it.
fn item(question: &ensemblr_harness::Question) -> QuestionItem {
    QuestionItem {
        header: question.header.clone(),
        question: question.question.clone(),
        multi_select: question.multi_select,
        options: question
            .options
            .iter()
            .map(|option| QuestionChoice {
                label: option.label.clone(),
                description: option.description.clone(),
            })
            .collect(),
    }
}

/// A reply from the wire, as the driver takes it.
fn reply(reply: QuestionReply) -> Reply {
    Reply {
        picked: reply.picked,
        other: reply.other,
        notes: reply.notes,
    }
}

/// Why replies don't fit, as a code.
fn problem(error: &ReplyError) -> Failure {
    let problem = match error {
        ReplyError::Count { .. } => ReplyProblem::Count,
        ReplyError::UnknownOption { .. } => ReplyProblem::UnknownOption,
        ReplyError::OneAnswer { .. } => ReplyProblem::OneAnswer,
    };
    Failure::InvalidReply { problem }
}

/// `path` as the kernel would walk it: `~` is the home directory, a
/// relative path is under `cwd`, every symlink on the way is followed (a
/// dangling one too, since a create follows it) and each `..` climbs from
/// where the walk has got to, so a link out of the worktree counts as
/// outside it wherever it sits, also after a `..` past a missing directory.
fn resolve(path: &Path, cwd: &Path) -> PathBuf {
    /// The kernel's own limit; past it the call fails with `ELOOP`.
    const MAX_LINKS: usize = 40;
    let path = match (path.strip_prefix("~"), std::env::var_os("HOME")) {
        (Ok(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => path.to_owned(),
    };
    if path.starts_with("~") {
        return path;
    }
    // Still to walk, last part first.
    let reversed = |path: &Path| -> Vec<PathBuf> {
        path.components()
            .rev()
            .map(|part| PathBuf::from(part.as_os_str()))
            .collect()
    };
    let mut pending = reversed(&cwd.join(path));
    let mut walked = PathBuf::new();
    let mut links = 0;
    while let Some(part) = pending.pop() {
        match part.components().next() {
            Some(Component::ParentDir) => {
                walked.pop();
            }
            Some(Component::CurDir) | None => {}
            Some(_) => {
                let next = walked.join(&part);
                match std::fs::read_link(&next) {
                    // A relative target is under the link's directory, which
                    // `walked` still is; an absolute one starts at the root.
                    Ok(target) if links < MAX_LINKS => {
                        links += 1;
                        pending.extend(reversed(&target));
                    }
                    _ => walked = next,
                }
            }
        }
    }
    walked
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_harness::{PermissionRequestId, QuestionRequest};
    use ensemblr_protocol::{Failure, QuestionReply, ReplyProblem};
    use serde_json::json;

    use ensemblr_core::permission::{ApprovalAnswer, AskReason};
    use ensemblr_harness::{TOOL_GATE_HOLD, TOOL_GATE_TIMEOUT};
    use ensemblr_protocol::PendingApproval;
    use tokio::time::{Duration, Instant};

    use super::{Kept, Pending, item, kept, next_deadline, problem, reply, resolve, take_expired};

    /// An Ask first approval, held on the hook until `hook_deadline`.
    fn approval(request: &str, hook_deadline: Option<Instant>) -> Pending {
        Pending::Approval {
            id: PermissionRequestId::new(request.to_owned()),
            agent: None,
            key: format!("ask-first:{request}"),
            shown: PendingApproval {
                request: request.to_owned(),
                tool: "mcp__notes__write".to_owned(),
                input: json!({}),
                reason: AskReason::ConnectorAskFirst,
                parent_call: None,
            },
            hook_deadline,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_held_on_the_hook_is_taken_at_its_deadline_before_the_hook_gives_up() {
        let start = Instant::now();
        let mut pending = vec![
            approval("asked-on-a-request", None),
            approval("held-on-the-hook", Some(start + TOOL_GATE_HOLD)),
        ];

        let due = next_deadline(&pending).unwrap();
        tokio::time::sleep_until(due - Duration::from_secs(1)).await;
        assert!(take_expired(&mut pending, Instant::now()).is_empty());
        tokio::time::sleep_until(due).await;
        let expired = take_expired(&mut pending, Instant::now());

        assert!(start.elapsed() < TOOL_GATE_TIMEOUT);
        assert_eq!(
            expired.iter().map(Pending::id).collect::<Vec<_>>(),
            ["held-on-the-hook"]
        );
        // A permission request's approval has no timeout to beat.
        assert_eq!(next_deadline(&pending), None);
        assert_eq!(pending.len(), 1);
    }

    #[test]
    fn only_an_ask_first_allow_on_the_hook_is_kept_for_its_request() {
        let first = "ask-first:call-1";
        let read = "Read";

        assert_eq!(
            kept(first, true, ApprovalAnswer::Allow),
            Kept::UntilItsRequest
        );
        assert_eq!(
            kept(first, true, ApprovalAnswer::AllowForSession),
            Kept::UntilItsRequest
        );
        assert_eq!(kept(first, false, ApprovalAnswer::Allow), Kept::Nothing);
        assert_eq!(
            kept(first, false, ApprovalAnswer::AllowForSession),
            Kept::Nothing
        );
        assert_eq!(kept(first, true, ApprovalAnswer::Deny), Kept::Nothing);
        assert_eq!(
            kept(read, false, ApprovalAnswer::AllowForSession),
            Kept::ForTheSession
        );
        assert_eq!(kept(read, false, ApprovalAnswer::Allow), Kept::Nothing);
        assert_eq!(kept(read, false, ApprovalAnswer::Deny), Kept::Nothing);
    }

    fn asked() -> QuestionRequest {
        let input = json!({"questions": [{
            "question": "Which parser?",
            "header": "Parser",
            "multiSelect": false,
            "options": [{"label": "pest", "description": "PEG"}, {"label": "nom"}],
        }]});
        QuestionRequest::read(PermissionRequestId::new("q-1".to_owned()), &input, None).unwrap()
    }

    #[test]
    fn a_question_shows_its_options_and_replies_that_dont_fit_are_codes() {
        let asked = asked();
        let shown = item(&asked.questions[0]);
        let answer = |replies: Vec<QuestionReply>| {
            let replies: Vec<_> = replies.into_iter().map(reply).collect();
            asked.answer(&replies).map_err(|error| problem(&error))
        };
        let picked = |labels: &[&str]| QuestionReply {
            picked: labels.iter().map(|label| (*label).to_owned()).collect(),
            ..QuestionReply::default()
        };

        assert_eq!((shown.header.as_str(), shown.options.len()), ("Parser", 2));
        assert_eq!(shown.options[1].description, "");
        assert_eq!(
            answer(vec![picked(&["pest"])]).unwrap().answers,
            [Some("pest".to_owned())]
        );
        for (replies, expected) in [
            (vec![], ReplyProblem::Count),
            (vec![picked(&["yacc"])], ReplyProblem::UnknownOption),
            (vec![picked(&["pest", "nom"])], ReplyProblem::OneAnswer),
        ] {
            assert_eq!(
                answer(replies).unwrap_err(),
                Failure::InvalidReply { problem: expected }
            );
        }
    }

    #[test]
    fn a_path_resolves_under_the_cwd_and_through_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let worktree = root.join("ws");
        fs::create_dir_all(worktree.join("src")).unwrap();
        std::os::unix::fs::symlink(&root, worktree.join("out")).unwrap();

        assert_eq!(
            resolve("src/new.rs".as_ref(), &worktree),
            worktree.join("src/new.rs")
        );
        assert_eq!(
            resolve("a/../b/c".as_ref(), &worktree),
            worktree.join("b/c")
        );
        assert_eq!(resolve("../x".as_ref(), &worktree), root.join("x"));
        assert_eq!(resolve("out/y".as_ref(), &worktree), root.join("y"));
        // `..` climbs from where the link points, as the kernel does.
        fs::create_dir_all(root.join("a/b")).unwrap();
        std::os::unix::fs::symlink(root.join("a/b"), worktree.join("deep")).unwrap();
        assert_eq!(resolve("deep/../x".as_ref(), &worktree), root.join("a/x"));
        // A `..` past a missing directory still meets the link after it.
        assert_eq!(
            resolve("nope/../deep/authorized_keys".as_ref(), &worktree),
            root.join("a/b/authorized_keys")
        );
        // A create through a dangling link writes where it points.
        std::os::unix::fs::symlink(root.join("a/missing"), worktree.join("dangle")).unwrap();
        assert_eq!(
            resolve("dangle".as_ref(), &worktree),
            root.join("a/missing")
        );
        assert_eq!(
            resolve("/etc/hosts".as_ref(), &worktree),
            fs::canonicalize("/etc/hosts").unwrap_or_else(|_| "/etc/hosts".into())
        );
    }
}
