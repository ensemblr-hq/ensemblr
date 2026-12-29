//! Closing rules exercised through the tracker control route.
use super::super::double;
use super::*;
use crate::control::ops::workspace::tests::{fixture::Fixture, run};
use crate::integrations::kaneo::tests::{connect as connect_kaneo, fake as kaneo_fake};
use crate::state::lock;
use crate::store::TimelineRow;
use ensemblr_control::Op;
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

/// Appends command `text` at `seq` for `origin` in `shared`.
fn command(shared: &Shared, origin: &Origin, seq: u64, text: &str) {
    let entry = TimelineEntry {
        seq: TimelineSeq(seq),
        turn: 1,
        at: 0,
        parent_call: None,
        kind: EntryKind::UserPrompt {
            text: text.to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
            continued_by: None,
        },
    };
    shared
        .state
        .store()
        .append_timeline(&[TimelineRow::new(origin.session().unwrap(), &entry).unwrap()])
        .unwrap();
}

/// Installs issues in `fixture`, with `current` as the first issue's state; returns the write log.
fn connect(fixture: &Fixture, current: &str) -> Arc<double::Double> {
    let mut account = double::Double::account("acme", "eng", &["ENG-1", "ENG-2"]);
    account.issues[0].state_id = current.to_owned();
    account.metadata.states.push(WorkflowState {
        id: "eng-duplicate".to_owned(),
        name: "Duplicate".to_owned(),
        kind: Some("duplicate".to_owned()),
        team_id: "eng".to_owned(),
    });
    let backend = Arc::new(double::Double {
        accounts: vec![account],
        ..Default::default()
    });
    fixture
        .shared
        .control
        .policy
        .workspace
        .linear
        .connect(backend.clone());
    backend
}

/// Updates ENG-1 through `fixture` for `origin`, returning its status for `state` and `original`.
async fn update(fixture: &Fixture, origin: &Origin, state: &str, original: Option<&str>) -> Value {
    run(
        &fixture.shared,
        origin,
        Op::LinearUpdateIssue,
        json!({"issueId": "ENG-1", "stateId": state, "duplicateOf": original, "title": "Changed"}),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn a_triage_run_cancels_but_never_completes_and_implement_closes_nothing() {
    let fixture = Fixture::new().await;
    let backend = connect(&fixture, "eng-todo");
    let origin = fixture.root(SessionModes::OFF);
    command(&fixture.shared, &origin, 1, "/factory:maintain explore");
    assert_eq!(
        update(&fixture, &origin, "eng-canceled", None).await["status"],
        "ok"
    );
    assert_eq!(
        update(&fixture, &origin, "eng-done", None).await["status"],
        "refused"
    );
    command(&fixture.shared, &origin, 2, "/factory:maintain implement");
    assert_eq!(
        update(&fixture, &origin, "eng-canceled", None).await["status"],
        "refused"
    );
    assert_eq!(lock(&backend.writes).len(), 1);
}

#[tokio::test]
async fn a_started_issue_is_left_to_a_person() {
    let fixture = Fixture::new().await;
    let backend = connect(&fixture, "eng-in-progress");
    let origin = fixture.root(SessionModes::OFF);
    command(&fixture.shared, &origin, 1, "/factory:maintain explore");
    assert_eq!(
        update(&fixture, &origin, "eng-canceled", None).await["status"],
        "refused"
    );
    assert!(lock(&backend.writes).is_empty());
}

#[tokio::test]
async fn a_duplicate_requires_a_distinct_known_original_in_the_same_account() {
    let fixture = Fixture::new().await;
    let backend = connect(&fixture, "eng-todo");
    let origin = fixture.root(SessionModes::OFF);
    command(&fixture.shared, &origin, 1, "/factory:maintain explore");
    for original in [None, Some("ENG-1"), Some("missing")] {
        assert_ne!(
            update(&fixture, &origin, "eng-duplicate", original).await["status"],
            "ok"
        );
    }
    assert!(lock(&backend.writes).is_empty());
    assert_eq!(
        update(&fixture, &origin, "eng-duplicate", Some("ENG-2")).await["status"],
        "ok"
    );
}

#[tokio::test]
async fn a_peer_an_agent_started_with_the_command_closes_nothing() {
    let fixture = Fixture::new().await;
    let backend = connect(&fixture, "eng-todo");
    let mut origin = fixture.root(SessionModes::OFF);
    origin.lineage.spawn = Some(SpawnKind::Peer);
    let session = fixture.session(origin.lineage, SessionModes::OFF);
    if let ensemblr_control::OriginKind::Session { session: id, .. } = &mut origin.kind {
        *id = session;
    }
    command(&fixture.shared, &origin, 1, "/factory:maintain explore");
    assert_eq!(
        update(&fixture, &origin, "eng-canceled", None).await["status"],
        "refused"
    );
    assert!(lock(&backend.writes).is_empty());
}

#[test]
fn command_automations_are_refused_even_without_a_spawn() {
    let automation = serde_json::from_value(json!({
        "project": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01", "automation": "triage",
        "run": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02", "pickup": false
    }))
    .unwrap();
    let lineage = Lineage {
        automation: Some(automation),
        ..Lineage::ROOT
    };
    assert!(!eligible(&lineage));
    let pickup = Lineage {
        automation: lineage.automation.map(|run| ensemblr_core::AutomationRef {
            pickup: true,
            ..run
        }),
        ..lineage
    };
    assert!(eligible(&pickup));
}

#[tokio::test]
async fn canceled_duplicate_and_unknown_originals_are_refused() {
    for state in ["eng-canceled", "eng-duplicate", "eng-mystery"] {
        let fixture = Fixture::new().await;
        let mut account = double::Double::account("acme", "eng", &["ENG-1", "ENG-2"]);
        account.issues[1].state_id = state.to_owned();
        let backend = Arc::new(double::Double {
            accounts: vec![account],
            ..Default::default()
        });
        fixture
            .shared
            .control
            .policy
            .workspace
            .linear
            .connect(backend.clone());
        let origin = fixture.root(SessionModes::OFF);
        command(&fixture.shared, &origin, 1, "/factory:maintain explore");
        assert_eq!(
            update(&fixture, &origin, "eng-canceled", Some("ENG-2")).await["status"],
            "refused"
        );
        assert!(lock(&backend.writes).is_empty());
    }
}

#[tokio::test]
async fn a_kaneo_issue_in_triage_is_canceled_and_a_waiting_one_is_left() {
    for (slug, status, left_in) in [
        ("needs-triage", "ok", "canceled"),
        ("waiting", "refused", "waiting"),
    ] {
        let fake = kaneo_fake().await;
        fake.set("/column/project", json!([
            {"id":"open","projectId":"project","name":"Open","slug":slug,"position":0,"isFinal":false,"createdAt":"x","updatedAt":"x"},
            {"id":"gone","projectId":"project","name":"Canceled","slug":"canceled","position":1,"isFinal":false,"createdAt":"x","updatedAt":"x"}
        ]));
        fake.set("/task/issue", json!({"id":"issue","projectId":"project","number":1,"title":"Fix the bug","status":slug,"priority":"high","createdAt":"2026-01-01"}));
        let fixture = Fixture::new().await;
        connect_kaneo(&fixture.shared, &fake).await;
        let origin = fixture.root(SessionModes::OFF);
        command(&fixture.shared, &origin, 1, "/factory:maintain explore");

        let reply = run(
            &fixture.shared,
            &origin,
            Op::KaneoUpdateIssue,
            json!({"organization":"org", "issueId":"issue", "stateId":"gone"}),
        )
        .await
        .unwrap();

        assert_eq!(reply["status"], status, "{slug}: {reply}");
        assert_eq!(fake.column_of("issue").as_deref(), Some(left_in));
    }
}
