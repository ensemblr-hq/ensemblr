use std::sync::{Arc, Mutex, PoisonError};

use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::NetworkModel;
use crate::model::network::{Entry, HostList};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

/// What the fake's `sandbox.json` says before the test changes anything.
fn file() -> Value {
    json!({
        "file": "/home/ada/.config/concierge/sandbox.json",
        "claude_hosts": ["anthropic.com", "*.anthropic.com"],
        "folder_access_hosts": ["github.com", "*.github.com"],
        "allow": ["mcp.linear.app"],
        "servers": [{
            "name": "notes",
            "read": ["/home/ada/Notes"],
            "hosts": ["api.notes.app"],
        }],
    })
}

fn answer(settings: &Value) -> Value {
    json!({"ok": {"type": "network_settings", "settings": settings}})
}

/// A daemon whose file starts as `start` and takes each change it is sent,
/// unless `refusal` says otherwise.
fn daemon(start: Value, refusal: Option<(&'static str, &'static str)>) -> FakeDaemon {
    let file = Arc::new(Mutex::new(start));
    FakeDaemon::start(move |request| {
        let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
        match request["type"].as_str() {
            Some("network_settings") => answer(&file),
            Some("set_network_settings") => {
                if let Some((kind, message)) = refusal {
                    return refused(kind, message);
                }
                file["allow"] = request["allow"].clone();
                for server in request["servers"].as_array().into_iter().flatten() {
                    for stored in file["servers"].as_array_mut().into_iter().flatten() {
                        if stored["name"] == server["name"] {
                            stored["hosts"] = server["hosts"].clone();
                        }
                    }
                }
                answer(&file)
            }
            _ => refused("unsupported", "not in this test"),
        }
    })
}

/// The settings read from `fake`, with the app connected to it.
fn loaded(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<NetworkModel>, Runtime) {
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
    let model = cx.new(|cx| NetworkModel::new(app.clone(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.shown().is_some())
    });
    (app, model, runtime)
}

fn saved(model: &Entity<NetworkModel>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
}

#[gpui::test]
fn a_typed_host_is_added_shown_at_once_and_the_whole_list_is_sent(cx: &mut TestAppContext) {
    let fake = daemon(file(), None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.set_draft(HostList::Allow, " Sentry.IO ".to_owned(), cx);
        assert!(model.add_draft(&HostList::Allow, cx));
        assert_eq!(
            model.shown().unwrap().allow,
            ["mcp.linear.app", "sentry.io"]
        );
        assert_eq!(model.draft(&HostList::Allow), "");
        assert!(model.is_saving());
    });
    saved(&model, cx);

    let sent = fake.requests("set_network_settings");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["allow"], json!(["mcp.linear.app", "sentry.io"]));
    assert_eq!(sent[0]["servers"], json!([]));
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.shown().unwrap().allow,
            ["mcp.linear.app", "sentry.io"]
        );
        assert_eq!(model.refusal(), None);
    });
}

#[gpui::test]
fn removing_a_servers_host_sends_that_server_only(cx: &mut TestAppContext) {
    let fake = daemon(file(), None);
    let (_app, model, _runtime) = loaded(&fake, cx);
    let notes = HostList::Server("notes".to_owned());

    model.update(cx, |model, cx| model.remove(&notes, "api.notes.app", cx));
    saved(&model, cx);

    let sent = fake.requests("set_network_settings");
    assert_eq!(sent[0]["allow"], json!(["mcp.linear.app"]));
    assert_eq!(sent[0]["servers"], json!([{"name": "notes", "hosts": []}]));
    model.read_with(cx, |model, _| {
        assert_eq!(notes.hosts(model.shown().unwrap()).len(), 0);
    });
}

#[gpui::test]
fn an_invalid_or_repeated_entry_shows_why_and_sends_nothing(cx: &mut TestAppContext) {
    let fake = daemon(file(), None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    for (typed, why) in [
        (
            "a b",
            "`a b` isn't a host name, a `*.` wildcard or an IP address.",
        ),
        (
            "mcp.linear.app",
            "`mcp.linear.app` is already in this list.",
        ),
        ("github.com", "Folder access reaches `github.com` already."),
    ] {
        model.update(cx, |model, cx| {
            model.set_draft(HostList::Allow, typed.to_owned(), cx);
            assert_eq!(
                model.entry(&HostList::Allow),
                Entry::Refused(why.to_owned())
            );
            assert!(!model.add_draft(&HostList::Allow, cx));
            assert_eq!(
                model.draft(&HostList::Allow),
                typed,
                "the text stays to fix"
            );
        });
    }
    cx.run_until_parked();

    assert_eq!(fake.requests("set_network_settings").len(), 0);
}

#[gpui::test]
fn a_refusal_shows_and_the_file_as_it_was_comes_back(cx: &mut TestAppContext) {
    let fake = daemon(
        file(),
        Some((
            "invalid_request",
            "Not while a Task is using your computer.",
        )),
    );
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.add(&HostList::Allow, "sentry.io", cx);
    });
    saved(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().allow, ["mcp.linear.app"]);
        assert_eq!(
            model.refusal(),
            Some(
                "Couldn't change the hosts. Try again. (Not while a Task is using your computer.)"
            )
        );
    });
}

#[gpui::test]
fn a_read_only_or_invalid_file_takes_no_changes(cx: &mut TestAppContext) {
    let mut read_only = file();
    read_only["read_only"] = json!("It links into the Nix store, so home-manager owns it.");
    read_only["link"] = json!("/nix/store/abc-sandbox.json");
    let invalid = json!({
        "file": "/home/ada/.config/concierge/sandbox.json",
        "problem": "expected `,` or `}` at line 4 column 3",
        "claude_hosts": ["anthropic.com"],
    });

    for start in [read_only, invalid] {
        let fake = daemon(start.clone(), None);
        let (_app, model, _runtime) = loaded(&fake, cx);

        let added = model.update(cx, |model, cx| model.add(&HostList::Allow, "sentry.io", cx));
        cx.run_until_parked();

        assert!(!added);
        assert_eq!(fake.requests("set_network_settings").len(), 0);
        model.read_with(cx, |model, _| {
            let shown = model.shown().unwrap();
            assert_eq!(shown.read_only.as_deref(), start["read_only"].as_str());
            assert_eq!(shown.problem.as_deref(), start["problem"].as_str());
        });
    }
}

#[gpui::test]
fn the_hosts_a_notice_refused_are_offered_until_added(cx: &mut TestAppContext) {
    let fake = daemon(file(), None);
    let (app, model, _runtime) = loaded(&fake, cx);

    app.update(cx, |app, cx| {
        app.open_network_settings(
            ["mcp.linear.app", "sentry.io", "api.github.com", "Sentry.io"]
                .map(str::to_owned)
                .to_vec(),
            cx,
        );
    });
    let offered = model.read_with(cx, NetworkModel::suggestions);
    assert_eq!(offered, ["sentry.io"]);

    model.update(cx, |model, cx| model.add(&HostList::Allow, &offered[0], cx));
    saved(&model, cx);

    assert_eq!(
        fake.requests("set_network_settings")[0]["allow"],
        json!(["mcp.linear.app", "sentry.io"])
    );
    model.read_with(cx, |model, cx| assert_eq!(model.suggestions(cx).len(), 0));
}

#[gpui::test]
fn a_read_overtaken_by_a_save_keeps_the_saved_network(cx: &mut TestAppContext) {
    let (release, held) = std::sync::mpsc::channel();
    let held = Mutex::new(held);
    let reads = std::sync::atomic::AtomicUsize::new(0);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("network_settings") => {
            if reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0 {
                held.lock().unwrap().recv().unwrap();
            }
            answer(&file())
        }
        Some("set_network_settings") => {
            let mut settings = file();
            settings["allow"] = request["allow"].clone();
            answer(&settings)
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (_app, model, _runtime) = loaded(&fake, cx);
    model.update(cx, NetworkModel::load);
    wait_until(cx, |_| fake.requests("network_settings").len() == 2);
    model.update(cx, |model, cx| {
        assert!(model.add(&HostList::Allow, "sentry.io", cx));
    });
    saved(&model, cx);
    release.send(()).unwrap();
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.loading.is_none())
    });
    model.read_with(cx, |model, _| {
        assert!(
            model
                .shown()
                .unwrap()
                .allow
                .contains(&"sentry.io".to_owned())
        );
    });
}
