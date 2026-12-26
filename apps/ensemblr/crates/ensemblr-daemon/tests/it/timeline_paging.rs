//! `ReadTimeline` through the daemon (phase 6 plan §5.1 #1): a scripted
//! Session's entries read back a page at a time, newest last, the entries
//! the writer still held included, and the requests it refuses. Then
//! `ReadPrompts`: every prompt, however far back, with its answer's start.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::timeline::{World, ended, until, world};
use ensemblr_client::{ClientError, Failure, TimelinePage, WorkspacesSubscription};
use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};

const E2E: [&str; 13] = [
    "user_prompt",
    "thinking",
    "text",
    "tool_call",
    "tool_result",
    "tool_call",
    "task_list",
    "tool_result",
    "tool_call",
    "subagent_started",
    "text",
    "subagent_ended",
    "text",
];

fn seqs(page: &TimelinePage) -> Vec<u64> {
    page.entries.iter().map(|entry| entry.seq.0).collect()
}

/// A daemon whose `e2e` Session has run to its end: the daemon's world, the
/// subscription that watched the run, held through the reads, and the Session.
pub(crate) async fn ran_e2e() -> (World, WorkspacesSubscription, SessionId) {
    let world = world(50.0, &[]).await;
    let mut summaries = world.client.subscribe_workspaces().await.unwrap();
    let session = world
        .client
        .start_session(world.workspace, "fake/e2e", "go")
        .await
        .unwrap()
        .id;
    until(&mut summaries, session, |summary| ended(summary.state)).await;
    (world, summaries, session)
}

/// Reads at once: the writer may still hold the last entries.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_streams_into_the_timeline_and_reads_back_paged() {
    let (world, summaries, session) = ran_e2e().await;
    let client = &world.client;

    let latest = client.read_timeline(session, None, 5).await.unwrap();
    let middle = client
        .read_timeline(session, Some(TimelineSeq(9)), 5)
        .await
        .unwrap();
    let first = client
        .read_timeline(session, Some(TimelineSeq(4)), 5)
        .await
        .unwrap();
    let whole = client.read_timeline(session, None, 500).await.unwrap();

    assert_eq!((seqs(&latest), latest.more), ((9..=13).collect(), true));
    assert_eq!((seqs(&middle), middle.more), ((4..=8).collect(), true));
    assert_eq!((seqs(&first), first.more), ((1..=3).collect(), false));
    let paged: Vec<_> = [first, middle, latest]
        .into_iter()
        .flat_map(|page| page.entries)
        .collect();
    assert_eq!(paged, whole.entries);
    assert!(!whole.more);
    let codes: Vec<_> = whole
        .entries
        .iter()
        .map(|entry| entry.kind.code())
        .collect();
    assert_eq!(codes, E2E);
    drop((summaries, world.client));
    world.daemon.shutdown().await;
}

/// Reads at once: the writer may still hold the last entries. E2E's first
/// text is the answer.
#[tokio::test(flavor = "multi_thread")]
async fn every_prompt_reads_back_with_the_start_of_its_answer() {
    let (world, summaries, session) = ran_e2e().await;
    let client = &world.client;

    let prompts = client.read_prompts(session).await.unwrap();
    let whole = client.read_timeline(session, None, 500).await.unwrap();
    let nobody: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5dff".parse().unwrap();
    let unknown = client.read_prompts(nobody).await;

    let text = whole
        .entries
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::Text { text, .. } => Some(text),
            _ => None,
        })
        .unwrap();
    let read: Vec<_> = prompts
        .iter()
        .map(|prompt| (prompt.seq, prompt.text.as_str(), prompt.reply.as_str()))
        .collect();
    assert_eq!(read, [(TimelineSeq(1), "go", text.as_str())]);
    assert!(
        matches!(
            unknown,
            Err(ClientError::Daemon(Failure::UnknownSession { session })) if session == nobody
        ),
        "{unknown:?}"
    );
    drop((summaries, world.client));
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_past_the_limits_or_of_no_session_is_refused() {
    let world = world(50.0, &[]).await;
    let client = &world.client;
    let session = client
        .start_session(world.workspace, "fake/e2e", "go")
        .await
        .unwrap()
        .id;
    let nobody: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5dff".parse().unwrap();

    for limit in [0, 501] {
        let refused = client.read_timeline(session, None, limit).await;
        assert!(
            matches!(
                &refused,
                Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "limit"
            ),
            "{limit}: {refused:?}"
        );
    }
    let unknown = client.read_timeline(nobody, None, 10).await;
    assert!(
        matches!(
            unknown,
            Err(ClientError::Daemon(Failure::UnknownSession { session })) if session == nobody
        ),
        "{unknown:?}"
    );
    drop(world.client);
    world.daemon.shutdown().await;
}
