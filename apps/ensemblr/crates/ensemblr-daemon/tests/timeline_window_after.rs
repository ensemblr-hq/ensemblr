//! `ReadTimeline { after }` through the daemon (phase 8, Builder A): a tab
//! whose window evicted its bottom comes back down a page at a time, up to
//! the latest entry, and says when it got there.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::TimelinePage;
use ensemblr_core::timeline::TimelineSeq;
use support::timeline::{ended, until, world};

fn seqs(page: &TimelinePage) -> Vec<u64> {
    page.entries.iter().map(|entry| entry.seq.0).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_after_a_point_reads_up_to_the_latest() {
    let world = world(50.0, &[]).await;
    let client = &world.client;
    let mut summaries = client.subscribe_workspaces().await.unwrap();
    let session = client
        .start_session(world.workspace, "fake/e2e", "go")
        .await
        .unwrap()
        .id;
    until(&mut summaries, session, |summary| ended(summary.state)).await;

    let first = client
        .read_timeline_after(session, TimelineSeq(3), 5)
        .await
        .unwrap();
    let rest = client
        .read_timeline_after(session, TimelineSeq(8), 5)
        .await
        .unwrap();
    let past = client
        .read_timeline_after(session, TimelineSeq(13), 5)
        .await
        .unwrap();
    let latest = client.read_timeline(session, None, 500).await.unwrap();

    assert_eq!(
        (seqs(&first), first.more, first.more_after),
        ((4..=8).collect(), true, true)
    );
    assert_eq!(
        (seqs(&rest), rest.more, rest.more_after),
        ((9..=13).collect(), true, false)
    );
    assert_eq!((seqs(&past), past.more_after), (Vec::new(), false));
    assert!(!latest.more_after, "the latest page never has more after");
    let walked: Vec<_> = first.entries.iter().chain(&rest.entries).cloned().collect();
    assert_eq!(walked, latest.entries[3..]);
    drop((summaries, world.client));
    world.daemon.shutdown().await;
}
