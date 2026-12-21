//! What an automation run reads and starts through the conversation ops
//! (ADR 0251): `list_tabs`' `status` for every caller, and `firstPrompt` and
//! `omittedOpenTabs` for a run alone; `start_conversation` opening a root
//! Orchestrator that records which run started it.

use ensemblr_control::{Code, Op, Origin, OriginKind};
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{
    AutomationName, AutomationRef, AutomationRunId, HarnessId, ProjectId, SessionId,
};
use ensemblr_policy::Spelling;
use serde_json::{Value, json};

use super::{World, code, id, world};
use crate::control::dispatch::linked;

/// The run the tests' automation origins stand for.
fn run() -> AutomationRunId {
    AutomationRunId::from_uuid(uuid::Uuid::from_u128(7))
}

/// The Project `world` was opened with.
fn project(world: &World) -> ProjectId {
    *world.shared.state.records().projects.keys().next().unwrap()
}

/// The origin of an automation run of `project`.
fn automation(project: ProjectId) -> Origin {
    let name = AutomationName::new("factory-dispatch").unwrap();
    Origin {
        kind: OriginKind::Automation {
            project,
            automation: name,
            run: run(),
        },
        workspace: None,
        lineage: Lineage {
            automation: Some(AutomationRef {
                project,
                automation: name,
                run: run(),
            }),
            ..Lineage::ROOT
        },
        has_chat_tab: false,
        spelling: Spelling::Bare,
    }
}

/// `list_tabs` of `world`'s Workspace as `origin`.
async fn list(world: &World, origin: &Origin) -> Value {
    world
        .call(
            origin,
            Op::ListTabs,
            json!({"workspaceId": world.workspace.to_string()}),
        )
        .await
        .unwrap()
}

/// A secret `world` redacts everywhere.
fn remember(world: &World, value: &str) {
    let secret = ensemblr_secrets::Secret::from(value.to_owned());
    world
        .shared
        .integrations
        .secrets
        .redaction
        .remember(world.workspace, &[("API_KEY".to_owned(), secret)]);
}

#[tokio::test]
async fn list_tabs_says_the_status_of_every_tab_to_every_origin() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Say hello.")).await;
    world.settled(root).await;
    let me = world.origin(root);
    let child = id(&world
        .call(
            &me,
            Op::StartConversation,
            json!({"prompt": "Work.", "model": "fake/hello"}),
        )
        .await
        .unwrap()["agentSessionId"]);
    world.settled(child).await;
    world
        .call(&me, Op::CloseTab, json!({"chatTabId": child.to_string()}))
        .await
        .unwrap();
    let concierge = Origin {
        kind: OriginKind::Concierge {
            task: "task-1".to_owned(),
            title: "Plan".to_owned(),
            lease: ensemblr_control::LeaseId::from_bytes([1; 16]),
            projects: vec![project(&world)],
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    };

    for origin in [&me, &automation(project(&world)), &concierge] {
        let answer = list(&world, origin).await;
        let status_of = |session: SessionId| {
            answer["tabs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["agentSessionId"] == session.to_string())
                .map(|row| row["status"].clone())
        };
        assert_eq!(status_of(root), Some(json!("idle")), "{answer}");
        assert_eq!(status_of(child), Some(json!("closed")), "{answer}");
    }
    world.close();
}

#[tokio::test]
async fn first_prompt_is_the_automation_runs_alone_and_null_before_a_message() {
    let world = world().await;
    let root = world
        .root("fake/hello", None, Some("Triage the backlog."))
        .await;
    world.settled(root).await;
    let me = world.origin(root);
    let empty = id(&world.call(&me, Op::SpawnChatTab, json!({})).await.unwrap()["chatTabId"]);

    let seen = list(&world, &automation(project(&world))).await;
    let row = |session: SessionId| {
        seen["tabs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["agentSessionId"] == session.to_string())
            .cloned()
            .unwrap()
    };
    assert_eq!(row(root)["firstPrompt"], "Triage the backlog.");
    assert_eq!(
        row(empty)["firstPrompt"],
        Value::Null,
        "no message sent yet"
    );
    let own = list(&world, &me).await;
    for tab in own["tabs"].as_array().unwrap() {
        assert!(tab.get("firstPrompt").is_none(), "{tab}");
    }
    assert!(own.get("omittedOpenTabs").is_none());
    world.close();
}

#[tokio::test]
async fn first_prompt_is_redacted_then_cut_to_500_characters() {
    let world = world().await;
    let secret = "SECRET-VALUE-12345";
    remember(&world, secret);
    let short = format!("use KEY={secret} now");
    let crossing = format!("{}{secret} and then some", "a".repeat(497));
    let short_root = world.root("fake/hello", None, Some(&short)).await;
    let crossing_root = world.root("fake/hello", None, Some(&crossing)).await;
    world.settled(short_root).await;
    world.settled(crossing_root).await;

    let seen = list(&world, &automation(project(&world))).await;
    let first = |session: SessionId| {
        seen["tabs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["agentSessionId"] == session.to_string())
            .and_then(|row| row["firstPrompt"].as_str())
            .map(str::to_owned)
            .unwrap()
    };

    assert_eq!(first(short_root), "use KEY=[redacted:API_KEY] now");
    let cut = first(crossing_root);
    assert_eq!(cut.chars().count(), 500);
    assert_eq!(cut, format!("{}[re", "a".repeat(497)));
    assert!(
        !cut.contains('S') && !cut.contains("SECRET"),
        "no prefix of the secret survives the cut: {cut}"
    );
    world.close();
}

#[tokio::test]
async fn a_provisional_title_holding_a_secret_is_redacted_for_an_automation_run_alone() {
    let world = world().await;
    let secret = "SECRET-VALUE-12345";
    remember(&world, secret);
    let root = world
        .root("fake/hello", None, Some(&format!("{secret} please")))
        .await;
    world.settled(root).await;

    let seen = list(&world, &automation(project(&world))).await;
    let title = seen["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["agentSessionId"] == root.to_string())
        .and_then(|row| row["title"].as_str())
        .unwrap()
        .to_owned();
    assert!(!title.contains("SECRET"), "{title}");
    world.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_secret_row_only_in_the_store_is_redacted_from_first_prompt_after_a_restart() {
    let world = world().await;
    let secret = "WSONLY-SECRET-VALUE-9876";
    crate::integrations::handle(
        &world.shared,
        ensemblr_protocol::IntegrationsRequest::SetSecretRow {
            scope: ensemblr_core::integrations::SecretScope::Workspace(world.workspace),
            name: "WS_KEY".to_owned(),
            value: ensemblr_protocol::SecretValue::new(secret.to_owned()),
            only_here: None,
        },
    )
    .await
    .unwrap();
    assert!(
        crate::integrations::secrets::pairs(&world.shared, None)
            .iter()
            .all(|(_, value)| value != secret.as_bytes()),
        "the value is in the store alone, as after a fresh start"
    );
    let crossing = format!("{}{secret} and then some", "a".repeat(497));
    let root = world.root("fake/hello", None, Some(&crossing)).await;
    world.settled(root).await;

    let seen = list(&world, &automation(project(&world))).await;
    let cut = seen["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["agentSessionId"] == root.to_string())
        .and_then(|row| row["firstPrompt"].as_str())
        .unwrap()
        .to_owned();
    assert_eq!(cut, format!("{}[re", "a".repeat(497)));
    assert!(
        !cut.contains('W'),
        "no prefix of the secret survives: {cut}"
    );
    world.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_first_prompt_past_the_first_page_of_entries_is_still_found() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Find me.")).await;
    world.settled(root).await;
    let fillers: i64 = 150;
    world
        .shared
        .state
        .store()
        .local(|sql| {
            let session = root.to_string();
            let mut select = sql.prepare("SELECT seq, body FROM timeline WHERE session = ?1")?;
            let rows = select
                .query_map([&session], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(select);
            let mut template = serde_json::from_str::<Value>(&rows[0].1).unwrap();
            for (seq, body) in &rows {
                let mut moved = serde_json::from_str::<Value>(body).unwrap();
                moved["seq"] = json!(seq + fillers);
                sql.execute(
                    "UPDATE timeline SET seq = ?2, body = ?3 WHERE session = ?1 AND seq = ?4",
                    rusqlite::params![session, seq + fillers, moved.to_string(), seq],
                )?;
            }
            template["kind"] = json!({"type": "text", "text": "x", "incomplete": false});
            for seq in 1..=fillers {
                template["seq"] = json!(seq);
                sql.execute(
                    "INSERT INTO timeline (session, seq, turn, kind, body, at) \
                     VALUES (?1, ?2, 1, 'text', ?3, 0)",
                    rusqlite::params![session, seq, template.to_string()],
                )?;
            }
            Ok(())
        })
        .unwrap();

    let seen = list(&world, &automation(project(&world))).await;
    let first = seen["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["agentSessionId"] == root.to_string())
        .and_then(|row| row["firstPrompt"].as_str())
        .map(str::to_owned);
    assert_eq!(first.as_deref(), Some("Find me."));
    world.close();
}

#[tokio::test]
async fn omitted_open_tabs_counts_what_was_cut_to_fit_and_is_an_explicit_zero_otherwise() {
    let world = world().await;
    let root = world.root("fake/hello", None, Some("Say hello.")).await;
    world.settled(root).await;
    let run = automation(project(&world));

    let fits = list(&world, &run).await;
    assert_eq!(fits["omittedOpenTabs"], json!(0), "{fits}");
    assert!(fits.get("note").is_none());

    let long_title = "t".repeat(2_000);
    for _ in 0..20 {
        let session = SessionId::from_uuid(uuid::Uuid::now_v7());
        for event in [
            WorkspaceEvent::SessionOpened {
                session,
                harness: HarnessId::Fake,
                model: None,
                thinking: None,
                harness_session: None,
                branch_of: None,
                modes: SessionModes::OFF,
                lineage: Lineage::ROOT,
                worktree: None,
            },
            WorkspaceEvent::SessionRenamed {
                session,
                name: long_title.clone(),
            },
        ] {
            crate::workspaces::record(&world.shared, world.workspace, &event, |_| Ok(())).unwrap();
        }
    }

    let cut = list(&world, &run).await;
    let kept = cut["tabs"].as_array().unwrap().len();
    let omitted = cut["omittedOpenTabs"].as_u64().unwrap();
    assert!(omitted > 0, "the tabs overflow the 32,000-character budget");
    assert_eq!(kept as u64 + omitted, 21, "{kept} kept, {omitted} omitted");
    assert!(cut["note"].as_str().unwrap().contains("aren't listed"));
    assert!(cut.to_string().len() < 33_000);
    world.close();
}

#[tokio::test]
async fn an_automation_run_starts_a_root_orchestrator_that_records_the_run() {
    let world = world().await;
    let origin = automation(project(&world));

    let started = world
        .call(
            &origin,
            Op::StartConversation,
            json!({
                "workspaceId": world.workspace.to_string(),
                "prompt": "Say hello.",
                "title": "Item 1",
                "model": "fake/hello",
                "afkMode": true,
            }),
        )
        .await;
    let started = started.unwrap();
    let session = id(&started["agentSessionId"]);
    assert_eq!(started["chatTabId"], started["agentSessionId"]);
    world.settled(session).await;

    let record = world.record(session);
    assert_eq!(record.name.as_deref(), Some("Item 1"));
    assert!(record.modes.afk, "AFK from its first turn");
    assert_eq!(
        (
            record.lineage.parent,
            record.lineage.root,
            record.lineage.depth
        ),
        (None, None, 0),
        "a root of its own tree"
    );
    assert_eq!(record.lineage.spawn, Some(SpawnKind::Peer));
    assert_eq!(
        record.lineage.automation, origin.lineage.automation,
        "the run that started it"
    );
    let sub = id(&world
        .call(
            &world.origin(session),
            Op::StartConversation,
            json!({"prompt": "Help.", "model": "fake/hello"}),
        )
        .await
        .unwrap()["agentSessionId"]);
    assert_eq!(
        world.record(sub).lineage.automation,
        None,
        "only the root names the run"
    );
    world.close();
}

#[tokio::test]
async fn only_a_root_an_automation_started_shows_the_run_in_its_summary() {
    let world = world().await;
    let origin = automation(project(&world));
    let args = |prompt: &str| json!({"workspaceId": world.workspace.to_string(), "prompt": prompt, "model": "fake/hello"});
    let started = world
        .call(&origin, Op::StartConversation, args("Say hello."))
        .await
        .unwrap();
    let root = id(&started["agentSessionId"]);
    world.settled(root).await;
    let sub = id(&world
        .call(
            &world.origin(root),
            Op::StartConversation,
            json!({"prompt": "Help.", "model": "fake/hello"}),
        )
        .await
        .unwrap()["agentSessionId"]);
    let by_user = id(&world
        .call(&world.origin(root), Op::StartConversation, args("Hi."))
        .await
        .unwrap()["agentSessionId"]);
    let summary = |session| world.shared.live.hub.session(session).unwrap().summary();

    assert_eq!(
        summary(root).started_by_automation,
        origin.lineage.automation
    );
    assert_eq!(summary(sub).started_by_automation, None);
    assert_eq!(summary(by_user).started_by_automation, None);
    world.close();
}

#[tokio::test]
async fn an_automation_run_names_the_workspace_it_acts_in() {
    let world = world().await;
    let origin = automation(project(&world));
    let reply = world.call(&origin, Op::ListTabs, json!({})).await;
    assert_eq!(code(&reply), Some(Code::InvalidArgs));
    assert!(linked::reaches(&origin, project(&world)));
    world.close();
}
