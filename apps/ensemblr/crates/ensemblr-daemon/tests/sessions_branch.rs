//! Session branches (spec 6; plan §5.1 #12): a branch at a user prompt
//! opens with the parent's timeline before it, on a Harness that can fork
//! there; a Harness that can't answers `branch_unsupported`, and an entry
//! that isn't a prompt `branch_point_missing`.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

#[path = "live/branch_history.rs"]
mod branch_history;

use ensemblr_client::{ClientError, Failure};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineSeq};
use ensemblr_core::{BranchOrigin, HarnessId};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use ensemblr_harness::{HarnessWarning, HarnessWarningSource};
use support::sessions::{World, fake, prompts};

fn branching() -> FakeConfig {
    FakeConfig {
        branches: true,
        ..fake(50.0)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_opens_last_after_a_move() {
    let world = World::new(branching(), None).await;
    let parent = world.open("hello", "go").await.id;
    world.follow(parent).await.until_idle().await;
    let peer = world.open("hello", "another").await.id;
    let moved = world.client.move_session(parent, None).await.unwrap();

    let branch = world
        .client
        .branch_session(parent, TimelineSeq(1))
        .await
        .unwrap();
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let mut tabs = summaries.sessions().to_vec();
    tabs.sort_by(|a, b| (&a.rank, a.id).cmp(&(&b.rank, b.id)));
    assert_eq!(
        tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
        [peer, parent, branch.id]
    );
    assert!(branch.rank > moved.rank);
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_without_branches_answers_branch_unsupported() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;

    let refused = world.client.branch_session(session, TimelineSeq(1)).await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::BranchUnsupported {
                harness: HarnessId::Fake
            }))
        ),
        "{refused:?}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_at_the_first_prompt_keeps_nothing_and_runs() {
    let world = World::new(branching(), None).await;
    let parent = world.open("hello", "go").await.id;
    world.follow(parent).await.until_idle().await;

    let branch = world
        .client
        .branch_session(parent, TimelineSeq(1))
        .await
        .unwrap();
    let mut follow = world.follow(branch.id).await;
    world
        .client
        .send_message(branch.id, "instead")
        .await
        .unwrap();
    follow
        .until(|view| view.entries.len() > 1 && support::sessions::ended(view.summary.state))
        .await;

    assert_eq!(
        follow.view.detail.branch_of,
        Some(BranchOrigin {
            session: parent,
            at: TimelineSeq(1)
        })
    );
    assert_eq!(prompts(&follow.view.entries), [("instead", false, 1)]);
    assert_eq!(follow.view.entries[0].seq, TimelineSeq(1));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_at_an_entry_that_isnt_a_prompt_is_refused() {
    let world = World::new(branching(), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;

    let refused = world.client.branch_session(session, TimelineSeq(2)).await;
    let past = world.client.branch_session(session, TimelineSeq(99)).await;

    for refused in [refused, past] {
        assert!(
            matches!(
                refused,
                Err(ClientError::Daemon(Failure::BranchPointMissing { .. }))
            ),
            "{refused:?}"
        );
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_keeps_history_up_to_the_prompt() {
    let journal = FakeJournal::default();
    let world = World::new(
        FakeConfig {
            journal: Some(journal.clone()),
            ..branching()
        },
        None,
    )
    .await;
    let parent = world.open("hello", "go").await.id;
    let mut follow = world.follow(parent).await;
    follow.until_idle().await;
    world.client.send_message(parent, "again").await.unwrap();
    follow
        .until(|view| prompts(&view.entries).len() == 2 && view.entries.len() > 3)
        .await;
    follow.until_idle().await;
    let at = follow
        .view
        .entries
        .iter()
        .rev()
        .find(|entry| {
            matches!(
                entry.kind,
                ensemblr_core::timeline::EntryKind::UserPrompt { .. }
            )
        })
        .map(|entry| entry.seq)
        .unwrap();

    let branch = world.client.branch_session(parent, at).await.unwrap();
    world.follow(branch.id).await;

    let kept: Vec<_> = world
        .stored(parent)
        .into_iter()
        .filter(|entry| entry.seq < at)
        .collect();
    assert_eq!(world.stored(branch.id), kept);
    assert!(
        journal
            .calls()
            .iter()
            .any(|call| matches!(call, FakeCall::Branch { .. })),
        "{:?}",
        journal.calls()
    );
    world.shutdown().await;
}

/// Checks the copied exchange even when the fork produces a startup notice.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_can_warn_during_startup_without_changing_the_copied_exchange() {
    let world = World::new(
        FakeConfig {
            branch_warning: Some(HarnessWarning {
                source: HarnessWarningSource::Harness,
                name: None,
                text: "A synthetic startup warning.".to_owned(),
            }),
            ..branching()
        },
        None,
    )
    .await;
    let parent = world.open("hello", "go").await.id;
    let mut follow = world.follow(parent).await;
    follow.until_idle().await;
    world.client.send_message(parent, "again").await.unwrap();
    follow.until(|view| prompts(&view.entries).len() == 2).await;
    follow.until_idle().await;
    let parent_entries = world
        .client
        .read_timeline(parent, None, 500)
        .await
        .unwrap()
        .entries;
    let at = parent_entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::UserPrompt { .. }))
        .nth(1)
        .unwrap()
        .seq;
    let branch = world.client.branch_session(parent, at).await.unwrap();
    world
        .follow(branch.id)
        .await
        .until(|view| {
            view.entries.iter().any(|entry| {
                matches!(
                    &entry.kind,
                    EntryKind::Notice {
                        notice: SessionNotice::HarnessWarning { .. },
                        ..
                    }
                )
            })
        })
        .await;
    let actual = world
        .client
        .read_timeline(branch.id, None, 500)
        .await
        .unwrap()
        .entries;
    branch_history::check(&parent_entries, &actual, at);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_takes_the_id_the_app_gave_it() {
    let world = World::new(branching(), None).await;
    let parent = world.open("hello", "go").await.id;
    world.follow(parent).await.until_idle().await;
    let named = ensemblr_core::SessionId::from_uuid(uuid::Uuid::now_v7());

    let branch = world
        .client
        .branch_session_as(parent, TimelineSeq(1), named)
        .await
        .unwrap();

    assert_eq!(branch.id, named);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_named_for_a_session_that_exists_is_refused() {
    let world = World::new(branching(), None).await;
    let parent = world.open("hello", "go").await.id;
    world.follow(parent).await.until_idle().await;

    let refused = world
        .client
        .branch_session_as(parent, TimelineSeq(1), parent)
        .await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::InvalidRequest { ref field })) if field == "id"
        ),
        "{refused:?}"
    );
    world.shutdown().await;
}
