//! Records the events a real daemon writes, on a temporary socket and
//! database with the fake `claude`, into `concierge-event`'s
//! `tests/fixtures/recorded/` (TSC-315). `concierge-event`'s `fixtures`
//! test reads them back; this only ever writes them, once.
//!
//! `CONCIERGE_WRITE_FIXTURES=$PWD/apps/concierge/crates/concierge-event/tests/fixtures/recorded
//! cargo nextest run -p concierge-daemon --run-ignored only -E 'test(record_event_fixtures)'`

#![expect(
    clippy::unwrap_used,
    reason = "a recorder that can't record fails by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::PathBuf;

use concierge_client::{AutomationSpec, TriggerSpec};
use concierge_core::{AccessLevel, ApprovalMode};
use concierge_event::{decode_event, encode_event};
use concierge_store::Store;

use support::{HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

const SKILL: &str = "---\nname: pdf-forms\ndescription: Fill in PDF forms\n---\nUse it.\n";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "writes the fixtures, which are made once"]
async fn record_event_fixtures() {
    let Some(out) = std::env::var_os("CONCIERGE_WRITE_FIXTURES") else {
        return;
    };
    let out = PathBuf::from(out);
    assert!(out.is_absolute(), "give an absolute directory");
    fs::create_dir_all(&out).unwrap();

    let mut harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let notes = harness.folder("notes");
    let project = client
        .create_project("Journal", vec![notes.clone()])
        .await
        .unwrap()
        .id;
    client.rename_project(project, "Diary").await.unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap().id;
    client.attach_folder(task, &notes).await.unwrap();
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    client
        .rename_task(task, "Greetings".to_owned())
        .await
        .unwrap();
    client.save_skill(None, SKILL).await.unwrap();
    client
        .create_automation(AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: Some(project),
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::Schedule {
                cron: "0 9 * * 1".to_owned(),
            },
            machines: None,
        })
        .await
        .unwrap();
    drop(subscription);
    drop(client);
    harness.stop().await;

    let store = Store::open(harness.data().join("concierge.db")).unwrap();
    let events = store.own_events_after(0, usize::MAX, usize::MAX).unwrap();
    assert!(events.len() >= 5, "only {} events", events.len());
    for (n, event) in events.iter().enumerate() {
        let decoded = decode_event(&event.payload);
        let read = decoded.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(encode_event(read).unwrap(), event.payload);
        let name = format!("{:02}-{}", n + 1, kind(&event.payload));
        let task = event
            .task
            .map_or_else(|| "-".to_owned(), |task| task.to_string());
        fs::write(out.join(format!("{name}.json")), &event.payload).unwrap();
        fs::write(
            out.join(format!("{name}.envelope")),
            format!(
                "{} {} {} {task}\n",
                event.id.machine,
                event.id.sequence,
                event.at.to_packed()
            ),
        )
        .unwrap();
        fs::write(out.join(format!("{name}.debug")), format!("{decoded:#?}\n")).unwrap();
    }
}

/// `group-kind` of `payload`, such as `task-renamed`.
fn kind(payload: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(payload).unwrap();
    let word = |key: &str| value[key].as_str().unwrap_or("none").replace('_', "-");
    format!("{}-{}", word("group"), word("kind"))
}
