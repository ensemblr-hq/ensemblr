//! What keeps a Workspace busy, so a Hand-over waits (the plan's §2.3):
//! a Session's turn, messages in a Session's queue, a run or setup script,
//! a compute-queue job. Terminals don't count.
//!
//! [`follow`] keeps `Leases.busy` current for B's idle-part timer: it
//! follows the hub's summaries and the compute queue as one more
//! subscriber, inside the daemon, and works out a Workspace's busyness
//! again only when one of its Sessions starts or ends a turn, its queue
//! grows or shrinks, or its jobs change, then wakes its lease. A run
//! script's own end tells no feed; a Hand-over that waits on one looks
//! again on the lease's own timer.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use ensemblr_core::terminal::{TerminalKind, TerminalState};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    AgentResponse, AgentUpdate, Busy, JobState, JobView, Request, RequestId, Response, ServerFrame,
    SessionState, SessionSummary, TerminalInfo, TerminalRequest, TerminalResponse, Update,
};
use tokio::sync::mpsc;

use super::host::{Daemon, Host as _};
use crate::outbox::{Backlog, ConnectionId, Outbox, Subscriber, encoded_len};
use crate::shared::Shared;
use crate::{compute_queue, sessions, terminals};

/// The connection the lease's own subscriptions use: no client's.
const CONNECTION: ConnectionId = ConnectionId(u64::MAX);

/// How many frames wait for the lease's follower.
const FRAMES: usize = 64;

/// What a Session contributes to its Workspace's busyness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SessionFacts {
    workspace: WorkspaceId,
    running: bool,
    queued: u32,
}

impl SessionFacts {
    const fn of(summary: &SessionSummary) -> Self {
        Self {
            workspace: summary.workspace,
            running: turn_runs(&summary.state),
            queued: summary.queued,
        }
    }
}

/// Whether a Session in `state` runs a turn.
const fn turn_runs(state: &SessionState) -> bool {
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

/// `workspace`'s busyness from its Sessions, its jobs and its terminals,
/// in a stable order: turns, scripts, setup, then the queue.
fn busy_from(
    workspace: WorkspaceId,
    sessions: impl Iterator<Item = (SessionId, SessionFacts)>,
    jobs: &[JobView],
    terminals: &[TerminalInfo],
    setup_runs: bool,
) -> Vec<Busy> {
    let mut turns = BTreeSet::new();
    let mut scripts = BTreeSet::new();
    let mut queued = 0_u32;
    for (session, facts) in sessions.filter(|(_, facts)| facts.workspace == workspace) {
        if facts.running {
            turns.insert(session);
        }
        queued = queued.saturating_add(facts.queued);
    }
    for job in jobs
        .iter()
        .filter(|job| job.workspace == workspace && job_live(job))
    {
        match job.session {
            Some(session) => {
                turns.insert(session);
            }
            None => {
                scripts.insert(job.label.clone());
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
            TerminalKind::Shell { .. } | TerminalKind::Agent { .. } => {}
        }
    }
    let mut busy: Vec<Busy> = turns
        .into_iter()
        .map(|session| Busy::Turn { session })
        .collect();
    busy.extend(scripts.into_iter().map(|name| Busy::RunScript { name }));
    if setup {
        busy.push(Busy::Setup);
    }
    if queued > 0 {
        busy.push(Busy::Queued { count: queued });
    }
    busy
}

/// What keeps `workspace` busy now.
pub(crate) async fn of(shared: &Arc<Shared>, workspace: WorkspaceId) -> Vec<Busy> {
    let sessions: Vec<_> = shared
        .live
        .hub
        .session_feeds()
        .iter()
        .filter(|feed| feed.workspace() == workspace)
        .map(|feed| {
            let summary = feed.summary();
            (summary.id, SessionFacts::of(&summary))
        })
        .collect();
    let jobs = jobs(&compute_queue::list(shared));
    let terminals = terminals_of(shared, workspace).await;
    let setup = shared.state.setups().contains_key(&workspace);
    busy_from(workspace, sessions.into_iter(), &jobs, &terminals, setup)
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

/// Stops `workspace`'s turns and run scripts, for "Stop it and move here"
/// and a lease that went elsewhere (ADR 0113, Concierge ADR 0077).
pub(crate) async fn stop(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let running: Vec<SessionId> = shared
        .live
        .hub
        .session_feeds()
        .iter()
        .filter(|feed| feed.workspace() == workspace)
        .map(|feed| feed.summary())
        .filter(|summary| turn_runs(&summary.state))
        .map(|summary| summary.id)
        .collect();
    for session in running {
        if let Err(failure) = sessions::handle(shared, Request::InterruptSession { session }).await
        {
            tracing::warn!(?failure, %session, "couldn't stop a turn for the lease");
        }
    }
    for terminal in terminals_of(shared, workspace).await {
        let script = matches!(terminal.kind, TerminalKind::Run { .. });
        if script && terminal.state == TerminalState::Running {
            let stop = TerminalRequest::Stop {
                terminal: terminal.id,
                close: false,
            };
            if let Err(failure) = terminals::handle(shared, stop).await {
                tracing::warn!(?failure, "couldn't stop a run script for the lease");
            }
        }
    }
}

/// What the follower knows of every Session and job.
#[derive(Debug, Default)]
struct Facts {
    sessions: HashMap<SessionId, SessionFacts>,
    jobs: Vec<JobView>,
}

impl Facts {
    /// Takes in `update`: the Workspaces whose busyness may have changed.
    fn apply(&mut self, update: &Update) -> BTreeSet<WorkspaceId> {
        let mut touched = BTreeSet::new();
        match update {
            Update::SessionsChanged { sessions } => {
                for summary in sessions {
                    let facts = SessionFacts::of(summary);
                    if self.sessions.insert(summary.id, facts) != Some(facts) {
                        touched.insert(facts.workspace);
                    }
                }
            }
            Update::WorkspaceChanged { summary } => {
                touched.insert(summary.id);
            }
            Update::Agent(AgentUpdate::QueueChanged { jobs }) => {
                touched.extend(self.jobs.iter().chain(jobs).map(|job| job.workspace));
                self.jobs.clone_from(jobs);
            }
            _ => {}
        }
        touched
    }
}

/// Starts following what keeps each Workspace busy.
pub(crate) fn follow(shared: &Arc<Shared>) {
    let (frames, receiver) = mpsc::channel(FRAMES);
    let outbox = Outbox::new(CONNECTION, frames);
    let backlog = outbox.backlog();
    let (_, _, sessions) = shared
        .live
        .hub
        .subscribe_summaries(Subscriber::new(RequestId(0), outbox.clone()));
    let jobs = jobs(&compute_queue::subscribe(
        shared,
        Subscriber::new(RequestId(1), outbox),
    ));
    let facts = Facts {
        sessions: sessions
            .iter()
            .map(|summary| (summary.id, SessionFacts::of(summary)))
            .collect(),
        jobs,
    };
    let host = Daemon(Arc::clone(shared));
    host.spawn(watch(Arc::clone(shared), receiver, backlog, facts));
}

/// The follower: each frame's Workspaces worked out again.
async fn watch(
    shared: Arc<Shared>,
    mut frames: mpsc::Receiver<ServerFrame>,
    backlog: Backlog,
    mut facts: Facts,
) {
    let all: BTreeSet<_> = facts
        .sessions
        .values()
        .map(|session| session.workspace)
        .chain(facts.jobs.iter().map(|job| job.workspace))
        .collect();
    publish(&shared, &facts, all).await;
    while let Some(frame) = frames.recv().await {
        backlog.written(encoded_len(&frame));
        if let ServerFrame::Update { update, .. } = frame {
            let touched = facts.apply(&update);
            publish(&shared, &facts, touched).await;
        }
    }
}

/// Puts `touched`'s busyness in `Leases.busy`, and wakes each one's lease.
async fn publish(shared: &Arc<Shared>, facts: &Facts, touched: BTreeSet<WorkspaceId>) {
    for workspace in touched {
        let terminals = terminals_of(shared, workspace).await;
        let setup = shared.state.setups().contains_key(&workspace);
        let sessions = facts.sessions.iter().map(|(id, facts)| (*id, *facts));
        let busy = busy_from(workspace, sessions, &facts.jobs, &terminals, setup);
        shared.sync.leases.busy.send_if_modified(|map| {
            let before = map.get(&workspace).cloned().unwrap_or_default();
            if busy.is_empty() {
                map.remove(&workspace);
            } else {
                map.insert(workspace, busy.clone());
            }
            before != busy
        });
        shared.sync.leases.table.wake(workspace);
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
    use ensemblr_core::{SessionId, WorkspaceId};
    use ensemblr_protocol::{Busy, JobState, JobView, TerminalInfo};

    use super::{SessionFacts, busy_from};

    fn id(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    fn terminal(kind: TerminalKind, state: TerminalState) -> TerminalInfo {
        TerminalInfo {
            id: TerminalId::from_uuid(id(40)),
            kind,
            state,
            title: None,
            prompt: None,
            port: None,
            restored: false,
        }
    }

    #[test]
    fn a_turn_a_queue_a_script_and_a_job_keep_a_workspace_busy_and_a_shell_doesnt() {
        let workspace = WorkspaceId::from_uuid(id(1));
        let other = WorkspaceId::from_uuid(id(2));
        let running = SessionId::from_uuid(id(10));
        let waiting = SessionId::from_uuid(id(11));
        let sessions = [
            (
                running,
                SessionFacts {
                    workspace,
                    running: true,
                    queued: 0,
                },
            ),
            (
                waiting,
                SessionFacts {
                    workspace,
                    running: false,
                    queued: 2,
                },
            ),
            (
                SessionId::from_uuid(id(12)),
                SessionFacts {
                    workspace: other,
                    running: true,
                    queued: 5,
                },
            ),
        ];
        let job = JobView {
            id: ensemblr_core::queue::JobId::from_uuid(id(30)),
            workspace,
            session: None,
            label: "cargo test".to_owned(),
            command: "cargo test".to_owned(),
            state: JobState::Running { started_at: 0 },
            queued_at: 0,
            log: String::new(),
        };
        let terminals = [
            terminal(
                TerminalKind::Run {
                    script: "dev".to_owned(),
                },
                TerminalState::Running,
            ),
            terminal(TerminalKind::Shell { ordinal: 1 }, TerminalState::Running),
        ];

        let busy = busy_from(workspace, sessions.into_iter(), &[job], &terminals, false);

        assert_eq!(
            busy,
            [
                Busy::Turn { session: running },
                Busy::RunScript {
                    name: "cargo test".to_owned()
                },
                Busy::RunScript {
                    name: "dev".to_owned()
                },
                Busy::Queued { count: 2 },
            ]
        );
        let idle = busy_from(
            workspace,
            std::iter::empty(),
            &[],
            &[terminal(
                TerminalKind::Shell { ordinal: 1 },
                TerminalState::Running,
            )],
            false,
        );
        assert_eq!(idle, Vec::<Busy>::new());
        assert_eq!(
            busy_from(workspace, std::iter::empty(), &[], &[], true),
            [Busy::Setup]
        );
    }
}
