//! Permission requests and Questions (ADR 0109, as Concierge ADR 0084):
//! the daemon answers every request a Harness sends by the Workspace's
//! Permission mode (`ensemblr_core::permission::decide`). An Allow is
//! answered at once and leaves no entry; a Refuse is answered `deny` and
//! recorded as `ToolRefused`; an Ask waits for the user, with the Session
//! `AwaitingApproval`. Questions always wait, `AwaitingAnswer`. What
//! "Allow for this session" allows is kept in `session_allowances`, so it
//! outlives a restart. Pending requests live in memory only: they die with
//! the Harness process.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use ensemblr_core::SessionId;
use ensemblr_core::permission::{
    ApprovalAnswer, AskReason, Decision, Place, ToolClass, allowance_key, classify, decide,
};
use ensemblr_core::timeline::{EntryKind, QuestionChoice, QuestionItem};
use ensemblr_harness::{
    BackgroundStarted, PermissionDecision, PermissionRequest, PermissionRequestId, QuestionRequest,
    Reply, ReplyError, Session, SessionError,
};
use ensemblr_protocol::{
    Failure, PendingApproval, PendingQuestion, QuestionAnswer, QuestionReply, ReplyProblem,
    SessionState,
};
use rusqlite::params;

use super::actor::Actor;
use crate::shared::Shared;

/// What the model is told when a Read only Workspace refuses a call. For
/// the model, not the user (ADR 0115).
const READ_ONLY: &str =
    "This workspace is Read only, so Ensemblr refused this call. Reads still work.";
/// What the model is told when the user denies a call.
const DENIED: &str = "The user denied this call.";

/// A Session's permission state.
#[derive(Debug)]
pub(super) struct Gate {
    /// What "Allow for this session" allowed.
    allowances: BTreeSet<String>,
    /// The requests waiting for the user, oldest first.
    pending: Vec<Pending>,
    /// Each Subagent's launching call, by the Harness's id for it.
    subagents: HashMap<String, String>,
    /// The worktree, canonical.
    worktree: PathBuf,
    /// Its `.context/`.
    context: PathBuf,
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
    },
    Question {
        request: QuestionRequest,
        shown: PendingQuestion,
    },
}

impl Pending {
    fn id(&self) -> &str {
        match self {
            Self::Approval { id, .. } => id.as_str(),
            Self::Question { request, .. } => request.id.as_str(),
        }
    }
}

impl Gate {
    /// `session`'s allowances from the store, and nothing pending.
    pub(super) fn load(shared: &Shared, session: SessionId, worktree: &Path) -> Self {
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
        Self {
            allowances,
            pending: Vec::new(),
            subagents: HashMap::new(),
            context: worktree.join(".context"),
            worktree,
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
        if waiting(true) {
            SessionState::AwaitingApproval
        } else if waiting(false) {
            SessionState::AwaitingAnswer
        } else {
            state
        }
    }

    fn place(&self) -> Place<'_> {
        Place {
            worktree: &self.worktree,
            context: &self.context,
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

    fn position(&self, request: &str) -> Option<usize> {
        self.pending
            .iter()
            .position(|pending| pending.id() == request)
    }
}

impl Actor {
    /// A permission request: answered at once, refused, or held for the
    /// user, as the Workspace's mode says.
    pub(super) async fn permission(&mut self, request: PermissionRequest) {
        let class = self
            .gate
            .resolved(classify(&request.tool_name, &request.input));
        let key = allowance_key(&request.tool_name, &class);
        let allowed: BTreeSet<String> = self
            .gate
            .allowances
            .get(&key)
            .cloned()
            .into_iter()
            .collect();
        let parent_call = request
            .agent_id
            .as_ref()
            .and_then(|agent| self.gate.subagents.get(agent))
            .cloned();
        let mode = self.out.mode();
        match decide(mode, &class, &self.gate.place(), &allowed) {
            Decision::Allow => {
                self.answer(&request.id, PermissionDecision::allow()).await;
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
            Decision::Ask(reason) => self.ask(request, reason, key, parent_call).await,
        }
    }

    async fn ask(
        &mut self,
        request: PermissionRequest,
        reason: AskReason,
        key: String,
        parent_call: Option<String>,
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
        });
        self.publish_gate();
    }

    /// Questions: always held for the user.
    pub(super) async fn question(&mut self, request: QuestionRequest) {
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
    /// Subagent's request outlives the turn, as Claude Code keeps it.
    pub(super) async fn turn_over(&mut self) {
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
        let Pending::Approval { id, key, .. } = self.gate.pending.remove(index) else {
            return Err(unknown());
        };
        if answer == ApprovalAnswer::AllowForSession {
            self.allow(key);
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
    fn publish_gate(&self) {
        let mut approvals = Vec::new();
        let mut questions = Vec::new();
        for pending in &self.gate.pending {
            match pending {
                Pending::Approval { shown, .. } => approvals.push(shown.clone()),
                Pending::Question { shown, .. } => questions.push(shown.clone()),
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

/// `path` as the disk has it: `~` is the home directory, a relative path
/// is under `cwd`, and the longest part that exists is canonical, so a
/// symlink out of the worktree counts as outside it.
fn resolve(path: &Path, cwd: &Path) -> PathBuf {
    let path = match (path.strip_prefix("~"), std::env::var_os("HOME")) {
        (Ok(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => path.to_owned(),
    };
    if path.starts_with("~") {
        return path;
    }
    let mut normal = PathBuf::new();
    for component in cwd.join(path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    let mut rest = Vec::new();
    let mut existing = normal.as_path();
    loop {
        if let Ok(canonical) = std::fs::canonicalize(existing) {
            return rest
                .iter()
                .rev()
                .fold(canonical, |path, part| path.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return normal,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_harness::{PermissionRequestId, QuestionRequest};
    use ensemblr_protocol::{Failure, QuestionReply, ReplyProblem};
    use serde_json::json;

    use super::{item, problem, reply, resolve};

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
        assert_eq!(
            resolve("/etc/hosts".as_ref(), &worktree),
            fs::canonicalize("/etc/hosts").unwrap_or_else(|_| "/etc/hosts".into())
        );
    }
}
