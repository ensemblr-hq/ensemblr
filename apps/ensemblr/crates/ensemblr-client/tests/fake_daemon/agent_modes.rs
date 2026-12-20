//! Phase 11's modes, plans and compute queue (Builder B): each method sends
//! the request its name says and reads the answer the daemon gives it.

use ensemblr_client::{
    AgentFailure, Client, ClientError, Failure, FeedEvent, JobDetail, JobHistory, JobState,
    JobView, PlanAnswer, SessionState, SessionSummary,
};
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::plan::{PlanRecord, PlanState};
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_protocol::{AgentRequest, AgentResponse, AgentUpdate, Request, Response, Update};

use super::{FakeDaemon, within, workspace_id};

const SESSION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c2";
const OTHER: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c3";
const JOB: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";

fn session_id() -> SessionId {
    SESSION.parse().unwrap()
}

fn plan() -> PlanRecord {
    PlanRecord {
        path: ".context/plans/20261025-1400-sort.md".to_owned(),
        title: "Sort".to_owned(),
        revision: 2,
        state: PlanState::Pending,
    }
}

/// A queued Workspace job.
///
/// # Returns
///
/// The job as the fake daemon lists it.
fn job() -> JobView {
    JobView {
        id: JOB.parse().unwrap(),
        owner: JobOwner::Workspace {
            workspace: workspace_id(),
        },
        session: None,
        label: "cargo test".to_owned(),
        command: "cargo test".to_owned(),
        state: JobState::Queued { position: 1 },
        queued_at: 1,
        log: ".context/compute-queue/x.log".to_owned(),
    }
}

#[tokio::test]
async fn modes_and_plans_send_their_requests_and_read_the_answers() {
    let daemon = FakeDaemon::bind();
    let opened = SessionSummary::new(
        OTHER.parse().unwrap(),
        workspace_id(),
        HarnessId::Fake,
        None,
        SessionState::Running,
    );
    let answers = [
        Response::Agent(AgentResponse::Modes {
            modes: SessionModes {
                plan: true,
                afk: false,
            },
        }),
        Response::Agent(AgentResponse::PlanAnswered {
            opened: Some(opened.clone()),
        }),
        Response::Agent(AgentResponse::Plan {
            plan: plan(),
            markdown: "# Sort".to_owned(),
        }),
    ];
    let server = async {
        let mut peer = daemon.accept().await;
        let mut asked = Vec::new();
        for answer in answers {
            let frame = peer.request().await;
            asked.push(frame.request);
            peer.respond(frame.id, answer).await;
        }
        let frame = peer.request().await;
        asked.push(frame.request);
        let failure = Failure::Agent(AgentFailure::NoPendingPlan {
            session: session_id(),
        });
        peer.refuse(frame.id, failure).await;
        asked
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let modes = client
            .set_session_modes(session_id(), ModeChange::Plan(true))
            .await
            .unwrap();
        let handed = client
            .answer_plan(session_id(), PlanAnswer::HandOff { model: None })
            .await
            .unwrap();
        let read = client.read_plan(session_id()).await.unwrap();
        let refused = client.answer_plan(session_id(), PlanAnswer::Refine).await;
        (modes, handed, read, refused)
    };

    let (asked, (modes, handed, read, refused)) =
        Box::pin(within(async { tokio::join!(server, client) })).await;

    let agent = |request| Request::Agent(request);
    assert_eq!(
        asked,
        [
            agent(AgentRequest::SetSessionModes {
                session: session_id(),
                change: ModeChange::Plan(true),
            }),
            agent(AgentRequest::AnswerPlan {
                session: session_id(),
                answer: PlanAnswer::HandOff { model: None },
                revision: None,
            }),
            agent(AgentRequest::ReadPlan {
                session: session_id(),
            }),
            agent(AgentRequest::AnswerPlan {
                session: session_id(),
                answer: PlanAnswer::Refine,
                revision: None,
            }),
        ]
    );
    assert!(modes.plan && !modes.afk);
    assert_eq!(handed, Some(opened));
    assert_eq!(read, (plan(), "# Sort".to_owned()));
    assert!(matches!(
        refused,
        Err(ClientError::Daemon(Failure::Agent(
            AgentFailure::NoPendingPlan { .. }
        )))
    ));
}

#[tokio::test]
async fn the_queue_lists_cancels_starts_and_follows() {
    let daemon = FakeDaemon::bind();
    let job_id: JobId = JOB.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        let mut asked = Vec::new();
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.respond(
            frame.id,
            Response::Agent(AgentResponse::Jobs { jobs: vec![job()] }),
        )
        .await;
        for _ in 0..2 {
            let frame = peer.request().await;
            asked.push(frame.request);
            peer.respond(frame.id, Response::Done).await;
        }
        let frame = peer.request().await;
        asked.push(frame.request);
        peer.respond(
            frame.id,
            Response::Agent(AgentResponse::Jobs { jobs: Vec::new() }),
        )
        .await;
        let jobs = vec![job()];
        let update = Update::Agent(AgentUpdate::QueueChanged { jobs });
        peer.update(frame.id, update).await;
        (asked, peer)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let jobs = client.list_jobs().await.unwrap();
        client.cancel_job(job_id).await.unwrap();
        client.start_job_now(job_id).await.unwrap();
        let mut feed = client.subscribe_queue().await.unwrap();
        let started = feed.start().to_vec();
        let next = feed.next().await.unwrap();
        (jobs, started, next, client)
    };

    let ((asked, _peer), (jobs, started, next, _client)) =
        within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        asked,
        [
            Request::Agent(AgentRequest::ListJobs),
            Request::Agent(AgentRequest::CancelJob { job: job_id }),
            Request::Agent(AgentRequest::StartJobNow { job: job_id }),
            Request::Agent(AgentRequest::SubscribeQueue),
        ]
    );
    assert_eq!(jobs, [job()]);
    assert_eq!(started, Vec::<JobView>::new());
    assert_eq!(next, FeedEvent::Changed(vec![job()]));
}

#[tokio::test]
async fn job_detail_reads_the_card_and_propagates_an_unknown_job() {
    let daemon = FakeDaemon::bind();
    let job = job().id;
    let detail = JobDetail {
        job,
        worktree: Some("worker".to_owned()),
        dir: Some("crates/daemon".to_owned()),
        history: JobHistory::default(),
        usage: None,
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::Agent(AgentRequest::JobDetail { job })
        );
        peer.respond(
            frame.id,
            Response::Agent(AgentResponse::JobDetail(detail.clone())),
        )
        .await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::Agent(AgentRequest::JobDetail { job })
        );
        peer.refuse(frame.id, Failure::Agent(AgentFailure::UnknownJob { job }))
            .await;
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        assert_eq!(client.job_detail(job).await.unwrap(), detail);
        assert!(matches!(
            client.job_detail(job).await,
            Err(ClientError::Daemon(Failure::Agent(AgentFailure::UnknownJob { job: id }))) if id == job
        ));
    };
    within(async { tokio::join!(server, client) }).await;
}
