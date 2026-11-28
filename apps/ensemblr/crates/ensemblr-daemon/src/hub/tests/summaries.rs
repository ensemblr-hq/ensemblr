//! What summaries subscribers hear of Sessions (phase 6): each Workspace's
//! Activity, the quarter-second throttle on quiet changes, and the
//! Harnesses.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::activity::{Activity, Mark, NeedsYou};
use ensemblr_core::failure::StartCause;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{HarnessId, SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{
    HarnessInfo, LiveKind, ProblemKind, Readiness, ResumeProblem, SessionProblem, SessionState,
    Update,
};

use super::{detail, subscriber, updates, workspace_id};
use crate::hub::sessions::SessionFeed;
use crate::hub::{FRAME, Hub, QUIET};

fn session_id(n: u8) -> SessionId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e{n:02x}")
        .parse()
        .unwrap()
}

/// A Session of `workspace` the hub knows, running.
fn session(hub: &Hub, n: u8, workspace: WorkspaceId) -> Arc<SessionFeed> {
    let feed = Arc::new(SessionFeed::new(
        session_id(n),
        workspace,
        SessionRecord::opened(HarnessId::Fake, Some("fake/e2e".to_owned())),
        SessionState::Starting,
        false,
    ));
    hub.put_session(Arc::clone(&feed));
    feed
}

/// The Activity of each `WorkspaceChanged` in `updates`.
fn activities(updates: &[Update]) -> Vec<Activity> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::WorkspaceChanged { summary } => Some(summary.activity.clone()),
            _ => None,
        })
        .collect()
}

fn sessions_changed(updates: &[Update]) -> usize {
    updates
        .iter()
        .filter(|update| matches!(update, Update::SessionsChanged { .. }))
        .count()
}

#[test]
fn a_workspace_shows_its_most_urgent_sessions_mark_and_line() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (reading, asking) = (session(&hub, 1, id), session(&hub, 2, id));
    hub.flush();
    let (summaries, mut received) = subscriber(1, 1, 16);
    hub.subscribe_summaries(summaries);

    reading.begin(&hub, 0, LiveKind::Text);
    reading.append(&hub, 0, "Reading the module");
    reading.set_state(&hub, SessionState::Running);
    hub.flush();
    let working = activities(&updates(&mut received));
    asking.update_summary(&hub, |summary| {
        summary.state = SessionState::AwaitingApproval;
    });
    hub.flush();
    let waiting = activities(&updates(&mut received));

    // The other one is starting, which is working too.
    assert_eq!(
        working,
        [Activity {
            mark: Mark::Working,
            last_line: Some("Reading the module".to_owned()),
            unread: false,
            running: 2,
            waiting: 0,
        }]
    );
    let needs_you = Activity {
        mark: Mark::NeedsYou {
            why: NeedsYou::Approval,
        },
        last_line: None,
        unread: false,
        running: 1,
        waiting: 1,
    };
    assert_eq!(waiting, std::slice::from_ref(&needs_you));
    assert_eq!(hub.activity(id), needs_you);
    assert_eq!(hub.summaries()[0].activity, needs_you);
}

#[test]
fn an_idle_session_with_unread_entries_is_finished_and_a_failed_one_failed() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let feed = session(&hub, 1, id);

    feed.update_summary(&hub, |summary| {
        summary.state = SessionState::Idle;
        summary.unread = 3;
    });
    hub.flush();
    let finished = hub.activity(id);
    let failure = TurnFailure::RateLimit { resets_at: None };
    feed.set_state(&hub, SessionState::Failed { failure });
    hub.flush();
    let failed = hub.activity(id);
    feed.set_state(&hub, SessionState::Closed);
    hub.flush();

    assert_eq!((finished.mark, finished.unread), (Mark::Finished, true));
    assert_eq!(failed.mark, Mark::Failed { failure });
    // A closed Session counts for nothing.
    assert_eq!(hub.activity(id), Activity::default());
}

#[test]
fn a_start_or_resume_problem_fails_the_workspace_until_it_clears() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let feed = session(&hub, 1, id);

    feed.set_state(&hub, SessionState::Idle);
    hub.flush();
    assert_eq!(hub.activity(id).mark, Mark::Idle);
    for kind in [
        ProblemKind::StartFailed {
            cause: StartCause::Program,
        },
        ProblemKind::ResumeFailed {
            reason: ResumeProblem::Refused,
        },
    ] {
        feed.update_summary(&hub, |summary| {
            summary.problem = Some(SessionProblem { kind, detail: None });
        });
        hub.flush();
        assert_eq!(
            hub.activity(id).mark,
            Mark::Failed {
                failure: TurnFailure::Other
            }
        );
        feed.update_summary(&hub, |summary| summary.problem = None);
        hub.flush();
        assert_eq!(hub.activity(id).mark, Mark::Idle);
    }
}

#[test]
fn a_sub_agent_never_makes_its_workspace_need_you_fail_or_finish() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let feed = session(&hub, 1, id);
    let at = |state, unread| {
        feed.update_summary(&hub, |summary| {
            summary.depth = 1;
            summary.state = state;
            summary.unread = unread;
        });
        hub.flush();
        hub.activity(id)
    };

    let asking = at(SessionState::AwaitingApproval, 2);
    let failure = TurnFailure::RateLimit { resets_at: None };
    let failed = at(SessionState::Failed { failure }, 3);
    let finished = at(SessionState::Idle, 4);

    assert_eq!(
        (asking.mark, asking.unread, asking.waiting, asking.running),
        (Mark::Working, false, 0, 1)
    );
    assert_eq!((failed.mark, failed.unread), (Mark::Idle, false));
    assert_eq!((finished.mark, finished.unread), (Mark::Idle, false));
}

#[test]
fn a_chat_shows_unread_only_once_its_turn_ended() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let feed = session(&hub, 1, id);

    feed.update_summary(&hub, |summary| {
        summary.state = SessionState::Running;
        summary.unread = 3;
    });
    hub.flush();
    let working = hub.activity(id);
    feed.set_state(&hub, SessionState::Idle);
    hub.flush();

    assert_eq!((working.mark, working.unread), (Mark::Working, false));
    assert!(hub.activity(id).unread);
}

#[test]
fn the_lifecycle_cannot_overwrite_the_activity_the_hub_folds() {
    let hub = Hub::new();
    let id = workspace_id(1);
    session(&hub, 1, id).set_state(&hub, SessionState::Running);
    hub.flush();
    let mut stale = detail(id, "bach");
    stale.summary.activity.mark = Mark::Finished;

    hub.put_workspace(stale);

    assert_eq!(hub.summaries()[0].activity.mark, Mark::Working);
    let (follower, _received) = subscriber(1, 1, 1);
    let (detail, _) = hub.subscribe_detail(id, follower).unwrap();
    assert_eq!(detail.summary.activity.mark, Mark::Working);
}

#[tokio::test(start_paused = true)]
async fn quiet_changes_go_at_most_every_quarter_second_and_a_state_change_at_once() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let feed = session(&hub, 1, id);
    let (summaries, mut received) = subscriber(1, 1, 256);
    hub.subscribe_summaries(summaries);
    tokio::time::sleep(QUIET * 2).await;
    updates(&mut received);
    feed.begin(&hub, 0, LiveKind::Text);

    // A new last line every 10 ms for a second.
    for line in 0..100 {
        feed.append(&hub, 0, &format!("\nline {line}"));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(QUIET).await;
    let quiet = updates(&mut received);
    feed.set_state(&hub, SessionState::Idle);
    tokio::time::sleep(FRAME + Duration::from_millis(1)).await;
    let loud = updates(&mut received);

    let sent = sessions_changed(&quiet);
    assert!((4..=6).contains(&sent), "{sent} quiet updates in 1.25 s");
    // The Workspace's last line follows them, as often and no more.
    let lines = activities(&quiet);
    assert!(lines.len() <= sent, "{lines:?}");
    assert_eq!(
        lines
            .last()
            .and_then(|activity| activity.last_line.as_deref()),
        Some("line 99")
    );
    let idle = loud.iter().find_map(|update| match update {
        Update::SessionsChanged { sessions } => Some(sessions[0].state),
        _ => None,
    });
    assert_eq!(idle, Some(SessionState::Idle), "{loud:?}");
}

#[tokio::test(start_paused = true)]
async fn a_state_change_overtakes_a_quiet_one_waiting_for_its_turn() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (quiet, loud) = (session(&hub, 1, id), session(&hub, 2, id));
    let (summaries, mut received) = subscriber(1, 1, 64);
    hub.subscribe_summaries(summaries);
    tokio::time::sleep(QUIET * 2).await;
    updates(&mut received);
    quiet.begin(&hub, 0, LiveKind::Text);
    quiet.append(&hub, 0, "first");
    tokio::time::sleep(FRAME * 2).await;
    updates(&mut received);

    // Within the quarter second: this one waits, the state change doesn't.
    quiet.append(&hub, 0, "\nsecond");
    loud.set_state(&hub, SessionState::Running);
    tokio::time::sleep(FRAME * 2).await;
    let soon = updates(&mut received);
    tokio::time::sleep(QUIET).await;
    let later = updates(&mut received);

    let ids = |updates: &[Update]| -> Vec<SessionId> {
        updates
            .iter()
            .filter_map(|update| match update {
                Update::SessionsChanged { sessions } => Some(sessions.iter().map(|s| s.id)),
                _ => None,
            })
            .flatten()
            .collect()
    };
    assert_eq!(ids(&soon), [session_id(2)]);
    assert_eq!(ids(&later), [session_id(1)]);
}

#[test]
fn removing_a_workspace_forgets_its_sessions() {
    let hub = Hub::new();
    let (bach, liszt) = (workspace_id(1), workspace_id(2));
    hub.put_workspace(detail(bach, "bach"));
    hub.put_workspace(detail(liszt, "liszt"));
    session(&hub, 1, bach);
    session(&hub, 2, liszt);

    hub.remove_workspace(bach);

    assert!(hub.session(session_id(1)).is_none());
    assert!(hub.session(session_id(2)).is_some());
    let (summaries, _received) = subscriber(1, 1, 8);
    let (_, _, sessions) = hub.subscribe_summaries(summaries);
    assert_eq!(sessions.len(), 1);
}

#[test]
fn summaries_subscribers_hear_of_the_harnesses_only_when_they_change() {
    let hub = Hub::new();
    let info = |readiness| HarnessInfo {
        harness: HarnessId::Codex,
        readiness,
        program: None,
        can_branch: true,
    };
    hub.put_harnesses(vec![info(Readiness::Unprobed)]);
    let (summaries, mut received) = subscriber(1, 1, 8);
    hub.subscribe_summaries(summaries);

    hub.put_harnesses(vec![info(Readiness::Unprobed)]);
    hub.flush();
    let same = updates(&mut received);
    hub.put_harnesses(vec![info(Readiness::NotSignedIn)]);
    hub.flush();
    let changed = updates(&mut received);

    assert_eq!(same, []);
    assert_eq!(
        changed,
        [Update::HarnessesChanged {
            harnesses: vec![info(Readiness::NotSignedIn)]
        }]
    );
    assert_eq!(hub.harnesses(), [info(Readiness::NotSignedIn)]);
}

#[test]
fn a_pull_request_pill_reaches_summaries_and_answers() {
    use ensemblr_core::review::pr::PrPill;

    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    hub.flush();
    let (summaries, mut received) = subscriber(1, 1, 16);
    hub.subscribe_summaries(summaries);

    hub.put_pr(id, Some(PrPill::Checking), Some(93));
    hub.put_pr(id, Some(PrPill::Checking), Some(93));
    hub.flush();

    let pills: Vec<_> = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::WorkspaceChanged { summary } => Some((summary.pr, summary.pr_number)),
            _ => None,
        })
        .collect();
    assert_eq!(pills, [(Some(PrPill::Checking), Some(93))]);
    assert_eq!(hub.pr(id), Some(PrPill::Checking));
    assert_eq!(hub.pr_number(id), Some(93));
    // The lifecycle's view of the Workspace doesn't reset it.
    hub.put_workspace(detail(id, "bach"));
    assert_eq!(hub.summaries()[0].pr, Some(PrPill::Checking));
    assert_eq!(hub.summaries()[0].pr_number, Some(93));
}

#[test]
fn a_dev_server_starting_reaches_summaries_but_its_title_changing_doesnt() {
    use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
    use ensemblr_protocol::{Dock, Running, TerminalInfo};

    let dock = |title: &str| Dock {
        terminals: vec![TerminalInfo {
            id: TerminalId::from_uuid(uuid::Uuid::from_u128(7)),
            kind: TerminalKind::Run {
                script: "dev".to_owned(),
            },
            state: TerminalState::Running,
            title: Some(title.to_owned()),
            prompt: None,
            port: Some(3000),
            restored: false,
            command: None,
            worktree: None,
        }],
        ..Dock::default()
    };
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    hub.flush();
    let (summaries, mut received) = subscriber(1, 1, 16);
    hub.subscribe_summaries(summaries);

    hub.put_dock(id, dock("next dev"));
    hub.flush();
    hub.put_dock(id, dock("next dev: ready"));
    hub.flush();

    let running: Vec<_> = updates(&mut received)
        .into_iter()
        .filter_map(|update| match update {
            Update::WorkspaceChanged { summary } => Some(summary.running),
            _ => None,
        })
        .collect();
    let dev = vec![Running::RunScript {
        script: "dev".to_owned(),
        port: Some(3000),
    }];
    assert_eq!(running, std::slice::from_ref(&dev));
    assert_eq!(hub.running(id), dev);
    // The lifecycle's view of the Workspace doesn't reset it.
    hub.put_workspace(detail(id, "bach"));
    assert_eq!(hub.summaries()[0].running, dev);
}
