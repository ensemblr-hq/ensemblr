//! Phase 11's compute queue (Builder B): each method sends
//! the request its name says and reads the answer the daemon gives it.

use ensemblr_client::{
    AgentFailure, Client, ClientError, Failure, FeedEvent, JobDetail, JobHistory, JobState,
    JobView,
};
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_protocol::{AgentRequest, AgentResponse, AgentUpdate, Request, Response, Update};

use super::{FakeDaemon, within, workspace_id};

const JOB: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";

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
