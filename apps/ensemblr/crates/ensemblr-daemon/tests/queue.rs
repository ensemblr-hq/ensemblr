//! The compute queue through the socket (phase 11, Builder B): with no
//! job queued yet (phase 12's `run_queued` queues them), the panel's list
//! and feed are empty, and naming a job nobody queued is `unknown_job`.
//! The slots, Start now, a Session's end and the logs are the daemon's
//! own tests (`compute_queue/tests.rs`).

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::{AgentFailure, ClientError, Failure};
use ensemblr_core::queue::JobId;
use support::sessions::{World, fake};

#[tokio::test(flavor = "multi_thread")]
async fn the_queue_starts_empty_and_an_unknown_job_is_a_code() {
    let world = World::new(fake(50.0), None).await;
    let job = JobId::from_uuid(uuid::Uuid::now_v7());

    let jobs = world.client.list_jobs().await.unwrap();
    let feed = world.client.subscribe_queue().await.unwrap();
    let cancelled = world.client.cancel_job(job).await;
    let started = world.client.start_job_now(job).await;

    assert!(jobs.is_empty() && feed.start().is_empty());
    for answer in [cancelled, started] {
        assert!(
            matches!(
                answer,
                Err(ClientError::Daemon(Failure::Agent(AgentFailure::UnknownJob { job: named }))) if named == job
            ),
            "{answer:?}"
        );
    }
    world.shutdown().await;
}
