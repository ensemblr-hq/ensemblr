//! What refuses a Move (ADR 0194): a turn, messages queued for a Session, a
//! run script, the setup script or a compute-queue job. Terminals that are
//! shells don't count: they don't move. A port of the former lease's busy
//! check, with a queue counted per Session.
//!
//! A queue that is parked, held since an interrupt, doesn't refuse: parked
//! messages travel with their Session (ADR 0194). Only messages that would
//! be sent on their own do.

use std::collections::BTreeSet;
use std::sync::Arc;

use ensemblr_core::terminal::{TerminalKind, TerminalState};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    AgentResponse, JobState, JobView, MoveBusy, Response, SessionState, SessionSummary,
    TerminalInfo, TerminalRequest, TerminalResponse,
};
use rusqlite::params;

use crate::shared::Shared;
use crate::{compute_queue, terminals};

/// What a Session contributes to its Workspace's busyness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SessionFacts {
    running: bool,
    /// Messages that would be sent on their own.
    queued: u32,
}

/// Whether a Session in `state` runs a turn.
pub(crate) const fn turn_runs(state: &SessionState) -> bool {
    matches!(
        state,
        SessionState::Starting
            | SessionState::Running
            | SessionState::AwaitingApproval
            | SessionState::AwaitingAnswer
    )
}

/// Whether `job` still waits or runs.
const fn job_live(job: &JobView) -> bool {
    matches!(
        job.state,
        JobState::Queued { .. } | JobState::Running { .. }
    )
}

/// The busyness of one Workspace from its Sessions, jobs and terminals, in a
/// stable order: turns, queued messages, scripts, jobs, then setup.
fn busy_from(
    workspace: WorkspaceId,
    sessions: impl Iterator<Item = (SessionId, SessionFacts)>,
    jobs: &[JobView],
    terminals: &[TerminalInfo],
    setup_runs: bool,
) -> Vec<MoveBusy> {
    let mut turns = BTreeSet::new();
    let mut queued = Vec::new();
    for (session, facts) in sessions {
        if facts.running {
            turns.insert(session);
        }
        if facts.queued > 0 {
            queued.push((session, facts.queued));
        }
    }
    queued.sort_unstable();
    let mut scripts = BTreeSet::new();
    let mut labels = BTreeSet::new();
    for job in jobs
        .iter()
        .filter(|job| job.owner.workspace() == Some(workspace) && job_live(job))
    {
        match job.session {
            // A Session's job is part of its turn.
            Some(session) => {
                turns.insert(session);
            }
            None => {
                labels.insert(job.label.clone());
            }
        }
    }
    let mut setup = setup_runs;
    for terminal in terminals
        .iter()
        .filter(|terminal| terminal.state == TerminalState::Running)
    {
        match &terminal.kind {
            TerminalKind::Run { script } => {
                scripts.insert(script.clone());
            }
            TerminalKind::Setup => setup = true,
            TerminalKind::Shell { .. } => {}
        }
    }
    let mut busy: Vec<MoveBusy> = turns
        .into_iter()
        .map(|session| MoveBusy::Turn { session })
        .collect();
    busy.extend(
        queued
            .into_iter()
            .map(|(session, count)| MoveBusy::Queued { session, count }),
    );
    busy.extend(scripts.into_iter().map(|name| MoveBusy::RunScript { name }));
    busy.extend(labels.into_iter().map(|label| MoveBusy::Job { label }));
    if setup {
        busy.push(MoveBusy::Setup);
    }
    busy
}

/// Everything that is busy in `workspace`; empty when it can move.
pub(crate) async fn of(shared: &Arc<Shared>, workspace: WorkspaceId) -> Vec<MoveBusy> {
    let sessions: Vec<_> = shared
        .live
        .hub
        .session_feeds()
        .iter()
        .filter(|feed| feed.workspace() == workspace)
        .map(|feed| facts(shared, &feed.summary()))
        .collect();
    let jobs = jobs(&compute_queue::list(shared));
    let terminals = terminals_of(shared, workspace).await;
    let setup = shared.state.setups().contains_key(&workspace);
    busy_from(workspace, sessions.into_iter(), &jobs, &terminals, setup)
}

/// What `summary`'s Session contributes: its turn, a hand-off of its plan
/// still opening the implementer (which records the plan's decision after
/// a package would have taken it), and the messages of its queue that
/// aren't parked.
fn facts(shared: &Shared, summary: &SessionSummary) -> (SessionId, SessionFacts) {
    let queued = if summary.queued == 0 {
        0
    } else {
        unparked(shared, summary.id).unwrap_or(summary.queued)
    };
    (
        summary.id,
        SessionFacts {
            running: turn_runs(&summary.state) || shared.agent.plans.handing_off(summary.id),
            queued,
        },
    )
}

/// How many messages of `session`'s queue aren't parked. `None` when the
/// store can't say: the caller counts them all, so the Move is refused
/// rather than risked.
fn unparked(shared: &Shared, session: SessionId) -> Option<u32> {
    shared
        .state
        .store()
        .read(|sql| {
            Ok(sql.query_row(
                "SELECT COUNT(*) FROM queued_messages WHERE session = ?1 AND parked = 0",
                params![session.to_string()],
                |row| row.get::<_, u32>(0),
            )?)
        })
        .inspect_err(|error| {
            tracing::warn!(%session, %error, "couldn't count a Session's queued messages");
        })
        .ok()
}

/// The jobs in a `ListJobs` answer.
fn jobs(response: &Response) -> Vec<JobView> {
    match response {
        Response::Agent(AgentResponse::Jobs { jobs }) => jobs.clone(),
        _ => Vec::new(),
    }
}

/// `workspace`'s terminals, as its dock lists them.
async fn terminals_of(shared: &Arc<Shared>, workspace: WorkspaceId) -> Vec<TerminalInfo> {
    match terminals::handle(shared, TerminalRequest::List { workspace }).await {
        Ok(Response::Terminal(TerminalResponse::List { terminals })) => terminals,
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
    use ensemblr_core::{SessionId, WorkspaceId};
    use ensemblr_protocol::{JobState, JobView, MoveBusy, TerminalInfo};

    use super::{SessionFacts, busy_from};

    /// A test id made from `n`.
    ///
    /// # Arguments
    ///
    /// * `n` - the number the id is made from.
    ///
    /// # Returns
    ///
    /// The id.
    fn id(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    /// A terminal of `kind` in `state` for the busy checks.
    ///
    /// # Arguments
    ///
    /// * `kind` - what the terminal is.
    /// * `state` - how it stands.
    ///
    /// # Returns
    ///
    /// Its info.
    fn terminal(kind: TerminalKind, state: TerminalState) -> TerminalInfo {
        TerminalInfo {
            id: TerminalId::from_uuid(id(40)),
            kind,
            state,
            title: None,
            prompt: None,
            port: None,
            command: None,
            restored: false,
            worktree: None,
        }
    }

    /// A queue job of `workspace` in `state`, started by `session` if any.
    ///
    /// # Arguments
    ///
    /// * `workspace` - the Workspace that owns it.
    /// * `session` - the Session that queued it, if one did.
    /// * `state` - how it stands.
    ///
    /// # Returns
    ///
    /// Its view.
    fn job(workspace: WorkspaceId, session: Option<SessionId>, state: JobState) -> JobView {
        JobView {
            id: ensemblr_core::queue::JobId::from_uuid(id(30)),
            owner: ensemblr_core::queue::JobOwner::Workspace { workspace },
            session,
            label: "cargo test".to_owned(),
            command: "cargo test".to_owned(),
            state,
            queued_at: 0,
            log: String::new(),
        }
    }

    #[test]
    fn a_turn_a_queue_a_script_and_a_job_keep_a_workspace_busy_and_a_shell_doesnt() {
        let workspace = WorkspaceId::from_uuid(id(1));
        let running = SessionId::from_uuid(id(10));
        let waiting = SessionId::from_uuid(id(11));
        let sessions = [
            (
                running,
                SessionFacts {
                    running: true,
                    queued: 0,
                },
            ),
            (
                waiting,
                SessionFacts {
                    running: false,
                    queued: 2,
                },
            ),
        ];
        let jobs = [job(workspace, None, JobState::Running { started_at: 0 })];
        let terminals = [
            terminal(
                TerminalKind::Run {
                    script: "dev".to_owned(),
                },
                TerminalState::Running,
            ),
            terminal(TerminalKind::Shell { ordinal: 1 }, TerminalState::Running),
        ];

        let busy = busy_from(workspace, sessions.into_iter(), &jobs, &terminals, false);

        assert_eq!(
            busy,
            [
                MoveBusy::Turn { session: running },
                MoveBusy::Queued {
                    session: waiting,
                    count: 2
                },
                MoveBusy::RunScript {
                    name: "dev".to_owned()
                },
                MoveBusy::Job {
                    label: "cargo test".to_owned()
                },
            ]
        );
    }

    #[test]
    fn a_shell_alone_is_idle_and_the_setup_script_is_busy() {
        let workspace = WorkspaceId::from_uuid(id(1));
        let shell = [terminal(
            TerminalKind::Shell { ordinal: 1 },
            TerminalState::Running,
        )];
        assert_eq!(
            busy_from(workspace, std::iter::empty(), &[], &shell, false),
            Vec::<MoveBusy>::new()
        );
        assert_eq!(
            busy_from(workspace, std::iter::empty(), &[], &[], true),
            [MoveBusy::Setup]
        );
        let setup = [terminal(TerminalKind::Setup, TerminalState::Running)];
        assert_eq!(
            busy_from(workspace, std::iter::empty(), &[], &setup, false),
            [MoveBusy::Setup]
        );
    }

    #[test]
    fn a_job_of_a_session_is_its_turn_and_another_workspaces_job_is_not_counted() {
        let workspace = WorkspaceId::from_uuid(id(1));
        let other = WorkspaceId::from_uuid(id(2));
        let session = SessionId::from_uuid(id(10));
        let jobs = [
            job(workspace, Some(session), JobState::Queued { position: 1 }),
            job(other, None, JobState::Running { started_at: 0 }),
        ];

        let busy = busy_from(workspace, std::iter::empty(), &jobs, &[], false);

        assert_eq!(busy, [MoveBusy::Turn { session }]);
    }

    #[test]
    fn an_ended_job_and_a_stopped_script_keep_nothing_busy() {
        let workspace = WorkspaceId::from_uuid(id(1));
        let jobs = [job(workspace, None, JobState::Exited { code: Some(0) })];
        let stopped = [terminal(
            TerminalKind::Run {
                script: "dev".to_owned(),
            },
            TerminalState::Exited {
                code: Some(0),
                signal: None,
            },
        )];

        let busy = busy_from(workspace, std::iter::empty(), &jobs, &stopped, false);

        assert_eq!(busy, Vec::<MoveBusy>::new());
    }
}
