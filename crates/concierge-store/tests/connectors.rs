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
    ConnectorName, ConnectorSetting, Name, TaskDefinition, Trigger,
};
use concierge_store::{AutomationEvent, Event, ProjectEvent, TaskEvent};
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
        home,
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

    let check = |store: &concierge_store::Store| {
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
