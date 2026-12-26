//! What another Machine changes: the Projects and the Automations are read
//! again when the Task list says so (ADR 0065).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use concierge_client::TaskListEvent;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use tokio::runtime::Runtime;

use super::{AppState, ListFeed};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

/// An app connected to a daemon that lists a Project only once `changed`,
/// as one does after another Machine made it.
fn connected(
    changed: &Arc<AtomicBool>,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, FakeDaemon, Runtime) {
    let flag = Arc::clone(changed);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("list_projects") => {
            let projects = if flag.load(Ordering::SeqCst) {
                json!([{"id": PROJECT, "name": "Taxes", "folders": [], "read_only": [], "places": [],
                    "conflicts": [], "account": "this-machine", "ensemblr_projects": []}])
            } else {
                json!([])
            };
            json!({"ok": {"type": "projects", "projects": projects}})
        }
        Some("list_automations") => json!({"ok": {"type": "automations", "automations": []}}),
        _ => refused("unsupported", "not in this test"),
    });
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    wait_until(cx, |_| {
        fake.requests("list_projects").len() == 1 && fake.requests("list_automations").len() == 1
    });
    (app, fake, runtime)
}

#[gpui::test]
fn projects_another_machine_changed_are_read_again(cx: &mut TestAppContext) {
    let changed = Arc::new(AtomicBool::new(false));
    let (app, fake, _runtime) = connected(&changed, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.projects().iter().count() == 0)
    });

    changed.store(true, Ordering::SeqCst);
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::ProjectsChanged), cx);
    });

    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.projects().iter().count() == 1)
    });
    assert_eq!(fake.requests("list_projects").len(), 2);
    // Nothing asked for the Automations again.
    assert_eq!(fake.requests("list_automations").len(), 1);
}

#[gpui::test]
fn automations_another_machine_changed_are_read_again(cx: &mut TestAppContext) {
    let (app, fake, _runtime) = connected(&Arc::new(AtomicBool::new(false)), cx);

    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::AutomationsChanged), cx);
    });

    wait_until(cx, |_| fake.requests("list_automations").len() == 2);
    assert_eq!(fake.requests("list_projects").len(), 1);
}
