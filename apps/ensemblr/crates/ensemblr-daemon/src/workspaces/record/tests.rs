use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::events::{self, WorkspaceEvent, fold_workspace};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::modes::{ModeEvent, SessionModes};
use ensemblr_core::plan::PlanDecision;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{
    HarnessSessionId, Lifecycle, PermissionMode, SessionId, SessionRecord, Source, ThinkingLevel,
    Tracker, WorkspaceId,
};
use ensemblr_event::Subject;
use ensemblr_protocol::SessionState;

use super::{insert, record};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::hub::sessions::SessionFeed;
use crate::hub::tests::{subscriber, updates};
use crate::integrations::trackers::marked;
use crate::sessions::modes::{Facts, read_facts};
use crate::sessions::{at_rest, opened};
use crate::store::StoreError;

/// Records `event` about the fixture's Workspace.
fn tell(fixture: &Fixture, event: &WorkspaceEvent) {
    record(&fixture.shared, fixture.workspace, event, |_| Ok(())).unwrap();
}

/// The record of `session`.
fn record_of(fixture: &Fixture, session: SessionId) -> SessionRecord {
    fixture
        .shared
        .state
        .records()
        .session(session)
        .map(|(_, record)| record.clone())
        .unwrap()
}

/// A Session of the fixture's Workspace with `lineage`, and its feed.
fn feed_of(fixture: &Fixture, lineage: Lineage) -> (SessionId, Arc<SessionFeed>) {
    let session = fixture.session(lineage, SessionModes::default());
    let feed = opened(&fixture.shared, session, SessionState::Idle, false).unwrap();
    (session, feed)
}

#[tokio::test]
async fn each_session_event_leaves_the_feed_as_a_new_feed_would_show_it() {
    let fixture = Fixture::new().await;
    let manager = Lineage {
        parent: Some(SessionId::from_uuid(uuid::Uuid::from_u128(1))),
        depth: 1,
        ..Lineage::ROOT
    };
    let (session, feed) = feed_of(&fixture, manager);
    let planned = |revision| {
        WorkspaceEvent::Mode(ModeEvent::PlanSubmitted {
            session,
            path: "plans/one.md".to_owned(),
            title: "One".to_owned(),
            revision,
        })
    };
    let story = [
        WorkspaceEvent::SessionHarnessStarted {
            session,
            harness_session: HarnessSessionId::from_uuid(uuid::Uuid::from_u128(2)),
        },
        WorkspaceEvent::SessionResumable { session },
        WorkspaceEvent::SessionRenamed {
            session,
            name: "Parser".to_owned(),
        },
        WorkspaceEvent::SessionModelChanged {
            session,
            model: Some("fake/other".to_owned()),
        },
        WorkspaceEvent::SessionThinkingChanged {
            session,
            thinking: Some(ThinkingLevel::High),
        },
        WorkspaceEvent::SessionMoved {
            session,
            rank: "m".to_owned(),
        },
        WorkspaceEvent::SessionRead {
            session,
            through: TimelineSeq(3),
        },
        WorkspaceEvent::Mode(ModeEvent::ModesChanged {
            session,
            modes: SessionModes {
                plan: true,
                afk: false,
            },
        }),
        planned(1),
        WorkspaceEvent::Mode(ModeEvent::PlanDecided {
            session,
            decision: PlanDecision::Refining,
        }),
        planned(2),
        WorkspaceEvent::SessionClosed {
            session,
            at: Some(4),
        },
        WorkspaceEvent::SessionReopened { session },
        WorkspaceEvent::SessionPromoted { session },
    ];

    for event in story {
        tell(&fixture, &event);

        let record = record_of(&fixture, session);
        let state = if record.closed {
            SessionState::Closed
        } else {
            at_rest(&record)
        };
        let new = SessionFeed::new(session, fixture.workspace, record, state, false);
        new.set_mode(feed.detail().mode);
        assert_eq!(feed.summary(), new.summary(), "{event:?}");
        assert_eq!(feed.detail(), new.detail(), "{event:?}");
    }
}

#[tokio::test]
async fn an_event_that_changes_nothing_reaches_no_subscriber() {
    let fixture = Fixture::new().await;
    let (session, _feed) = feed_of(&fixture, Lineage::ROOT);
    let pin = WorkspaceEvent::PinChanged { pinned: true };
    let name = WorkspaceEvent::SessionRenamed {
        session,
        name: "Parser".to_owned(),
    };
    tell(&fixture, &pin);
    tell(&fixture, &name);
    let hub = &fixture.shared.live.hub;
    hub.flush();
    let (summaries, mut received) = subscriber(1, 1, 16);
    hub.subscribe_summaries(summaries);
    hub.flush();
    updates(&mut received);

    tell(&fixture, &pin);
    tell(&fixture, &name);
    hub.flush();

    assert_eq!(updates(&mut received), []);
}

#[tokio::test]
async fn writers_at_once_leave_the_record_and_the_feed_as_the_log_ends() {
    let fixture = Fixture::new().await;
    let (session, feed) = feed_of(&fixture, Lineage::ROOT);

    std::thread::scope(|scope| {
        for writer in ["a", "b"] {
            let fixture = &fixture;
            scope.spawn(move || {
                for n in 0..50 {
                    tell(
                        fixture,
                        &WorkspaceEvent::SessionRenamed {
                            session,
                            name: format!("{writer}{n}"),
                        },
                    );
                }
            });
        }
    });

    let subject = Subject {
        kind: events::WORKSPACE,
        id: fixture.workspace.uuid(),
    };
    let log = fixture
        .shared
        .state
        .store()
        .subject_events(subject)
        .unwrap();
    let folded = log
        .iter()
        .map(|event| ensemblr_event::from_json::<WorkspaceEvent>(&event.payload).unwrap())
        .fold(None, |state, event| {
            fold_workspace(state, fixture.workspace, &event)
        })
        .unwrap();
    let name = folded.sessions[&session].name.clone();
    assert_eq!(record_of(&fixture, session).name, name);
    assert_eq!(feed.summary().name, name);
}

#[tokio::test]
async fn a_failed_write_changes_and_tells_nothing() {
    let fixture = Fixture::new().await;
    let (session, feed) = feed_of(&fixture, Lineage::ROOT);
    let hub = &fixture.shared.live.hub;
    hub.flush();
    let (summaries, mut received) = subscriber(1, 1, 16);
    hub.subscribe_summaries(summaries);
    hub.flush();
    updates(&mut received);
    let renamed = WorkspaceEvent::SessionRenamed {
        session,
        name: "Parser".to_owned(),
    };

    let failed = record(&fixture.shared, fixture.workspace, &renamed, |_| {
        Err(StoreError::Encode("no".to_owned()))
    });
    hub.flush();

    assert!(failed.is_err());
    assert_eq!(record_of(&fixture, session).name, None);
    assert_eq!(feed.summary().name, None);
    assert_eq!(updates(&mut received), []);
}

#[tokio::test]
async fn a_copy_that_replaces_a_record_reaches_its_kept_feeds() {
    let fixture = Fixture::new().await;
    let (session, feed) = feed_of(&fixture, Lineage::ROOT);
    let mut entry = fixture.shared.state.records().workspaces[&fixture.workspace].clone();
    let kept = entry.workspace.sessions.get_mut(&session).unwrap();
    kept.name = Some("Elsewhere".to_owned());
    kept.model = Some("fake/other".to_owned());
    kept.rank = "m".to_owned();

    insert(&fixture.shared, entry);

    let summary = feed.summary();
    assert_eq!(summary.name.as_deref(), Some("Elsewhere"));
    assert_eq!(summary.model.as_deref(), Some("fake/other"));
    assert_eq!(summary.rank, "m");
}

#[tokio::test]
async fn the_backlog_is_marked_only_when_a_live_workspace_takes_or_leaves_an_issue() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let issue = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let mut entry = shared.state.records().workspaces[&fixture.workspace].clone();
    entry.workspace.id = issue;
    entry.workspace.source = Source::Issue {
        title: "Fix the parser".to_owned(),
        url: "https://github.com/octocat/demo/issues/1".to_owned(),
        tracker: Tracker::Github {
            number: 1,
            id: None,
        },
    };
    let tell = |workspace, event: WorkspaceEvent| {
        record(shared, workspace, &event, |_| Ok(())).unwrap();
    };
    shared.state.stop_tasks();
    tokio::task::yield_now().await;
    marked(shared);

    insert(shared, entry);
    assert!(marked(shared), "a new Workspace takes its issue");
    tell(issue, WorkspaceEvent::PinChanged { pinned: true });
    assert!(!marked(shared), "a pin");
    let archive = || WorkspaceEvent::Archived {
        branch_deleted: false,
    };
    tell(issue, archive());
    assert!(marked(shared), "an archive");
    tell(issue, WorkspaceEvent::Restored);
    assert!(marked(shared), "a restore");
    tell(issue, WorkspaceEvent::Deleted);
    assert!(marked(shared), "a deletion");
    tell(fixture.workspace, archive());
    assert!(!marked(shared), "a Workspace without an issue");
    assert_eq!(
        shared.state.records().workspaces[&fixture.workspace]
            .workspace
            .lifecycle,
        Lifecycle::Archived
    );
}

#[tokio::test]
async fn a_mode_change_reaches_the_gate_and_the_inhibitor() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let session = fixture.session(Lineage::ROOT, SessionModes::default());
    let running = Facts {
        running: true,
        ..read_facts(shared, session).unwrap()
    };
    shared.agent.modes.put(session, running);
    assert!(!shared.agent.modes.inhibits(false));

    let modes = SessionModes {
        plan: false,
        afk: true,
    };
    tell(
        &fixture,
        &WorkspaceEvent::Mode(ModeEvent::ModesChanged { session, modes }),
    );

    assert!(shared.agent.modes.facts(session).unwrap().modes.afk);
    assert!(shared.agent.modes.inhibits(false));
}

#[tokio::test]
async fn a_workspaces_mode_reaches_its_sessions_details() {
    let fixture = Fixture::new().await;
    let (_, feed) = feed_of(&fixture, Lineage::ROOT);

    fixture.mode(PermissionMode::ReadOnly);
    assert_eq!(feed.detail().mode, PermissionMode::ReadOnly);

    tell(
        &fixture,
        &WorkspaceEvent::PermissionModeChanged { mode: None },
    );
    let project = fixture.shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .project;
    let personal = PersonalSetting::PermissionMode(Some(PermissionMode::ApprovalRequired));
    crate::projects::set_personal(&fixture.shared, project, personal).unwrap();

    assert_eq!(feed.detail().mode, PermissionMode::ApprovalRequired);
}
