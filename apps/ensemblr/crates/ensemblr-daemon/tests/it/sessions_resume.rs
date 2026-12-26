//! A recorded Session after a daemon restart (spec 5; plan §5.1 #5–7): the
//! next message starts its Harness again on the same conversation, a
//! conversation the Harness lost fails with a code and never starts
//! fresh, and a Harness that picks its own ids has its id recorded before
//! the first message, so the restart resumes it.

use crate::support;
use crate::support::sessions::{World, fake, prompts};
use ensemblr_client::{ClientError, Failure, ResumeProblem, SessionState};
use ensemblr_core::followup::Disposition;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use ensemblr_harness::SessionStart;

/// The Harness's id for `session`'s conversation when the daemon picks it.
fn own(session: SessionId) -> ensemblr_base::SessionId {
    ensemblr_base::SessionId::from_uuid(session.uuid())
}

/// Asserts that the Harness starts `journal` recorded are `session`'s own id
/// started new, then resumed.
fn assert_started_new_then_resumed(journal: &FakeJournal, session: SessionId) {
    let starts: Vec<_> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Start(start) => Some(start),
            _ => None,
        })
        .collect();
    assert_eq!(
        starts,
        [
            SessionStart::New(own(session)),
            SessionStart::Resume(own(session))
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recorded_session_takes_a_message_after_a_restart() {
    let mut world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;

    world.restart(None).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let state = support::sessions::session_in(summaries.sessions(), session)
        .map(|summary| (summary.state, summary.unread));
    // Its unread answer counts as one after a restart, however long.
    assert_eq!(state, Some((SessionState::Idle, 1)));
    let before = world.stored(session).len();
    let mut follow = world.follow(session).await;

    let sent = world.client.send_message(session, "again").await.unwrap();

    assert_eq!(sent, Disposition::Start);
    follow
        .until(|view| view.entries.len() > 1 && support::sessions::ended(view.summary.state))
        .await;
    assert_eq!(prompts(&follow.view.entries), [("again", false, 2)]);
    assert_eq!(
        follow.view.entries[0].seq.0,
        u64::try_from(before).unwrap() + 1
    );
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_resumes_the_same_conversation_after_a_restart() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let mut world = World::new(config, None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;

    world.restart(None).await;
    world.client.send_message(session, "again").await.unwrap();
    world
        .follow(session)
        .await
        .until(|view| !view.entries.is_empty())
        .await;

    assert_started_new_then_resumed(&journal, session);
    world.shutdown().await;
}

/// ADR 0154: no agent writes into a worktree that is being archived.
#[tokio::test(flavor = "multi_thread")]
async fn archiving_stops_a_sessions_harness_and_restoring_resumes_it() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;

    world
        .client
        .archive_workspace(world.workspace)
        .await
        .unwrap();
    let refused = world.client.send_message(session, "too soon").await;
    world
        .client
        .restore_workspace(world.workspace)
        .await
        .unwrap();
    world.client.send_message(session, "again").await.unwrap();
    world
        .follow(session)
        .await
        .until(|view| !view.entries.is_empty())
        .await;

    assert!(
        matches!(refused, Err(ClientError::Daemon(Failure::NoLiveWorkspace))),
        "{refused:?}"
    );
    assert_started_new_then_resumed(&journal, session);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_conversation_fails_resume_and_never_starts_fresh() {
    let config = FakeConfig {
        journal: Some(FakeJournal::default()),
        ..fake(50.0)
    };
    let mut world = World::new(config, None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;
    let forgetful = FakeJournal::default();

    world
        .restart(Some(FakeConfig {
            journal: Some(forgetful.clone()),
            ..fake(50.0)
        }))
        .await;
    let refused = world.client.send_message(session, "again").await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::ResumeFailed {
                harness: HarnessId::Fake,
                reason: ResumeProblem::NotFound,
                ..
            }))
        ),
        "{refused:?}"
    );
    let new = forgetful
        .calls()
        .into_iter()
        .any(|call| matches!(call, FakeCall::Start(SessionStart::New(_))));
    assert!(!new, "{:?}", forgetful.calls());
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_picked_id_is_recorded_before_the_first_message() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        picks_id: true,
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let mut world = World::new(config, None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;
    let picked = journal
        .calls()
        .into_iter()
        .find_map(|call| match call {
            FakeCall::Send { session, .. } => Some(session),
            _ => None,
        })
        .unwrap();
    assert_ne!(picked, own(session));

    world.restart(None).await;
    world.client.send_message(session, "again").await.unwrap();
    world
        .follow(session)
        .await
        .until(|view| !view.entries.is_empty())
        .await;

    assert!(
        journal
            .calls()
            .contains(&FakeCall::Start(SessionStart::Resume(picked))),
        "{:?}",
        journal.calls()
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reopen_that_cant_record_the_picked_id_does_not_stay_starting() {
    let mut world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;
    let journal = FakeJournal::default();
    let config = FakeConfig {
        picks_id: true,
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    world.restart(Some(config)).await;
    rusqlite::Connection::open(world.fixture.config().places.database())
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON events
             BEGIN SELECT RAISE(ABORT, 'test'); END;",
        )
        .unwrap();

    let refused = world.client.send_message(session, "again").await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();

    assert!(refused.is_err(), "{refused:?}");
    assert!(
        matches!(journal.calls().first(), Some(FakeCall::Start(_))),
        "{:?}",
        journal.calls()
    );
    let state =
        support::sessions::session_in(summaries.sessions(), session).map(|summary| summary.state);
    assert_eq!(state, Some(SessionState::Idle));
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_that_cant_record_its_id_or_its_close_does_not_stay_starting() {
    let config = FakeConfig {
        branches: true,
        picks_id: true,
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let parent = world.open("hello", "go").await.id;
    world.follow(parent).await.until_idle().await;
    rusqlite::Connection::open(world.fixture.config().places.database())
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON events
             WHEN NEW.payload LIKE '%session_harness_started%'
                 OR NEW.payload LIKE '%session_closed%'
             BEGIN SELECT RAISE(ABORT, 'test'); END;",
        )
        .unwrap();

    let refused = world.client.branch_session(parent, TimelineSeq(1)).await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();

    assert!(refused.is_err(), "{refused:?}");
    let states: Vec<_> = summaries
        .sessions()
        .iter()
        .filter(|summary| summary.id != parent)
        .map(|summary| summary.state)
        .collect();
    assert_eq!(states, [SessionState::Idle]);
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_session_takes_no_message_after_a_restart() {
    let mut world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;
    assert_eq!(world.client.close_session(session).await.unwrap(), 0);

    world.restart(None).await;
    let refused = world.client.send_message(session, "again").await;
    let summaries = world.client.subscribe_workspaces().await.unwrap();

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::SessionClosed { session: closed })) if closed == session
        ),
        "{refused:?}"
    );
    let state =
        support::sessions::session_in(summaries.sessions(), session).map(|summary| summary.state);
    assert_eq!(state, Some(SessionState::Closed));
    drop(summaries);
    world.shutdown().await;
}
