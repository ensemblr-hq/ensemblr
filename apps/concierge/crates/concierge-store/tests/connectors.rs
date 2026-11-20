//! What Projects, Automations and Tasks say about Connectors, through the
//! log and its projections (ADR 0056).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{project, project_id, store, task, task_id};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, ConnectorChange, ConnectorChoices,
    ConnectorName, ConnectorSetting, Name, RunMachines, TaskDefinition, Trigger,
};
use concierge_event::{AutomationEvent, Event, ProjectEvent, TaskEvent};
use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport, Store};
use uuid::Uuid;

fn connector(name: &str) -> ConnectorName {
    ConnectorName::new(name).unwrap()
}

fn off(name: &str) -> ConnectorChoices {
    ConnectorChoices::new().changed(&ConnectorChange {
        connector: Some(connector(name)),
        setting: Some(ConnectorSetting::Off),
    })
}

fn automation(home: concierge_core::MachineId) -> Automation {
    let definition = TaskDefinition::new(
        "Triage my mail",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300)),
        Name::new("Triage").unwrap(),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(home),
    )
}

#[test]
fn each_scope_reads_back_what_it_said_last_and_survives_a_rebuild() {
    let (_directory, mut store, _) = store();
    let automation = automation(store.machine());
    let limited = ConnectorChoices::only([connector("plugin:hm:mailspring")]);
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Automation(AutomationEvent::Saved(automation.clone())),
            Event::Project(ProjectEvent::ConnectorsChanged {
                project: project_id(1),
                choices: off("linear"),
            }),
            Event::Task(TaskEvent::ConnectorsChanged {
                task: task_id(1),
                choices: off("rea"),
            }),
            Event::Automation(AutomationEvent::ConnectorsChanged {
                automation: automation.id(),
                choices: limited.clone(),
            }),
            // Saving the Automation again keeps what it says about them.
            Event::Automation(AutomationEvent::Saved(automation.clone())),
        ])
        .unwrap();

    let check = |store: &Store| {
        let reader = store.reader().unwrap();
        assert_eq!(
            reader.project_connectors(project_id(1)).unwrap(),
            Some(off("linear"))
        );
        assert_eq!(
            reader.task_connectors(task_id(1)).unwrap(),
            Some(off("rea"))
        );
        assert_eq!(
            reader.automation_connectors(automation.id()).unwrap(),
            Some(limited.clone())
        );
        assert_eq!(reader.project_connectors(project_id(2)).unwrap(), None);
    };
    check(&store);
    store.rebuild_projections().unwrap();
    check(&store);

    store
        .append(Event::Task(TaskEvent::ConnectorsChanged {
            task: task_id(1),
            choices: ConnectorChoices::new(),
        }))
        .unwrap();
    assert_eq!(
        store.reader().unwrap().task_connectors(task_id(1)).unwrap(),
        Some(ConnectorChoices::new())
    );
}

#[test]
fn the_connectors_before_an_event_are_what_its_task_last_changed_them_to() {
    let (_directory, mut store, _) = store();
    let recorded = store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::ConnectorsChanged {
                task: task_id(1),
                choices: off("rea"),
            }),
            Event::Task(TaskEvent::ConnectorsChanged {
                task: task_id(2),
                choices: off("linear"),
            }),
            Event::Task(TaskEvent::ConnectorsChanged {
                task: task_id(1),
                choices: ConnectorChoices::new(),
            }),
        ])
        .unwrap();
    let reader = store.reader().unwrap();
    let before = |recorded: &concierge_event::Recorded| {
        reader
            .connectors_before(
                task_id(1),
                concierge_store::Cursor {
                    at: recorded.at,
                    id: recorded.id,
                },
            )
            .unwrap()
    };

    assert_eq!(before(&recorded[1]), None);
    assert_eq!(before(&recorded[3]), Some(off("rea")));
}

#[test]
fn changing_a_tasks_connectors_counts_as_activity() {
    let (_directory, mut store, clock) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let before = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();

    clock.set(1_800_000_000_000);
    store
        .append(Event::Task(TaskEvent::ConnectorsChanged {
            task: task_id(1),
            choices: off("rea"),
        }))
        .unwrap();

    let after = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert!(after.last_activity > before.last_activity);
}

#[test]
fn a_database_from_before_connectors_takes_them_on_and_rebuilds() {
    let (directory, mut store, _) = store();
    let automation = automation(store.machine());
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Automation(AutomationEvent::Saved(automation.clone())),
        ])
        .unwrap();
    drop(store);
    // What schema 8 had: no `connectors` columns and no catalog, and none
    // of what schemas 10 to 12 added.
    let path = directory.path().join("concierge.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "ALTER TABLE events DROP COLUMN seal;
             ALTER TABLE tasks DROP COLUMN epoch;
             DROP TABLE sealed_keys;
             DROP TABLE task_keys;
             DROP TABLE pending_events;
             ALTER TABLE projects DROP COLUMN connectors;
             ALTER TABLE tasks DROP COLUMN connectors;
             ALTER TABLE automations DROP COLUMN connectors;
             DROP TABLE connectors;
             ALTER TABLE outputs DROP COLUMN machine;
             DROP TABLE event_scopes;
             DROP TABLE folders;
             DROP TABLE folder_places;
             DROP TABLE scratch_files;
             DROP TABLE session_parts;
             DROP TABLE project_files;
             DROP TABLE project_blobs;
             DROP TABLE file_hashes;
             DROP TABLE machine_accounts;
             DROP TABLE collaborators;
             ALTER TABLE tasks DROP COLUMN owner;
             ALTER TABLE tasks DROP COLUMN owner_email;
             ALTER TABLE deleted_tasks DROP COLUMN owner;
             ALTER TABLE tasks DROP COLUMN conversation_started;
             DROP TABLE skills;
             DROP TABLE streams;
             DROP TABLE sources;
             DROP TABLE homes;
             DROP TABLE home_arrivals;
             DROP TABLE picks;
             DROP TABLE removals;
             DROP TABLE forgetting;
             PRAGMA user_version = 8;",
        )
        .unwrap();

    let mut store = Store::open(&path).unwrap();
    let check = |store: &Store| {
        let reader = store.reader().unwrap();
        assert!(reader.task(task_id(1)).unwrap().is_some());
        assert!(reader.automation(automation.id()).unwrap().is_some());
        assert_eq!(
            reader.project_connectors(project_id(1)).unwrap(),
            Some(ConnectorChoices::new())
        );
        assert_eq!(
            reader.task_connectors(task_id(1)).unwrap(),
            Some(ConnectorChoices::new())
        );
        assert_eq!(
            reader.automation_connectors(automation.id()).unwrap(),
            Some(ConnectorChoices::new())
        );
    };
    check(&store);
    store.rebuild_projections().unwrap();
    check(&store);

    let entry = CatalogEntry {
        name: connector("linear"),
        transport: CatalogTransport::Http {
            url: "https://mcp.linear.app/mcp".to_owned(),
        },
        status: CatalogStatus::Connected,
        error: None,
        error_code: None,
        tools: Vec::new(),
        scope: Some("user".to_owned()),
        source: Some("user".to_owned()),
        directory: None,
        reported_in: None,
        seen: 1,
    };
    store
        .update_catalog(std::slice::from_ref(&entry), &[])
        .unwrap();
    store
        .append(Event::Task(TaskEvent::ConnectorsChanged {
            task: task_id(1),
            choices: off("rea"),
        }))
        .unwrap();
    let reader = store.reader().unwrap();
    assert_eq!(reader.catalog().unwrap(), vec![entry]);
    assert_eq!(
        reader.task_connectors(task_id(1)).unwrap(),
        Some(off("rea"))
    );
}
