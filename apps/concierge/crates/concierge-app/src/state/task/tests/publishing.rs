//! A Task's Published copies on the model: the panel reads them, publishing
//! puts a new one on top, unpublishing drops one, a refusal is kept, and a
//! Machine that isn't signed in can't publish (ADR 0095).

use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};

use super::connected;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::state::task::TaskModel;

fn copy(id: &str, published: u64) -> Value {
    json!({"id": id, "url": format!("https://sync.example.com/p/{id}"), "published": published})
}

fn copies(list: &[Value]) -> Value {
    json!({"ok": {"type": "published_copies", "copies": list}})
}

fn account(signed_in: bool) -> Value {
    let status = if signed_in {
        json!({"accounts": [{
            "account": "0190f0e2-6c1e-7b1a-9f00-0000000000a1",
            "server": "https://sync.example.com",
            "email": "ada@example.com",
            "machines": [],
        }]})
    } else {
        json!({"accounts": []})
    };
    json!({"ok": {"type": "accounts", "status": status}})
}

/// A daemon with one copy, `old`, that publishes `new` on top of it.
fn daemon(signed_in: bool) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("accounts") => account(signed_in),
        Some("published_copies") => copies(&[copy("old", 1)]),
        Some("publish") => {
            if signed_in {
                copies(&[copy("new", 2), copy("old", 1)])
            } else {
                refused("sync_server", "Sign in to a Sync server first.")
            }
        }
        Some("unpublish") => copies(&[]),
        _ => refused("unsupported", "not in this test"),
    })
}

fn ids(model: &Entity<TaskModel>, cx: &mut TestAppContext) -> Vec<String> {
    model.read_with(cx, |model, _| {
        model
            .published_copies()
            .iter()
            .map(|c| c.id.clone())
            .collect()
    })
}

fn settle(model: &Entity<TaskModel>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| model.read_with(cx, |m, _| !m.is_publishing()));
}

#[gpui::test]
fn the_panel_reads_the_copies_of_a_signed_in_machine(cx: &mut TestAppContext) {
    let fake = daemon(true);
    let (model, _runtime) = connected(&fake, cx);
    model.update(cx, TaskModel::refresh_publishing);
    wait_until(cx, |cx| {
        model.read_with(cx, |m, _| !m.published_copies().is_empty())
    });

    assert_eq!(ids(&model, cx), ["old"]);
    model.read_with(cx, |m, _| assert!(!m.publishing_needs_sign_in()));
}

#[gpui::test]
fn publishing_puts_the_new_copy_on_top_and_unpublishing_drops_one(cx: &mut TestAppContext) {
    let fake = daemon(true);
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, TaskModel::publish);
    model.read_with(cx, |m, _| assert!(m.is_publishing()));
    settle(&model, cx);
    assert_eq!(ids(&model, cx), ["new", "old"]);

    model.update(cx, |m, cx| m.unpublish("new".to_owned(), cx));
    settle(&model, cx);
    assert_eq!(ids(&model, cx), Vec::<String>::new());
    assert_eq!(fake.requests("unpublish")[0]["id"], json!("new"));
}

#[gpui::test]
fn a_refusal_is_kept_for_the_panel_and_cleared_by_the_next_request(cx: &mut TestAppContext) {
    let fake = daemon(false);
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, TaskModel::publish);
    settle(&model, cx);
    model.read_with(cx, |m, _| {
        assert_eq!(
            m.publishing_error(),
            Some("Sign in to a Sync server first.")
        );
    });

    model.update(cx, |m, cx| m.unpublish("old".to_owned(), cx));
    model.read_with(cx, |m, _| assert_eq!(m.publishing_error(), None));
}

#[gpui::test]
fn a_machine_that_is_not_signed_in_cant_publish(cx: &mut TestAppContext) {
    let fake = daemon(false);
    let (model, _runtime) = connected(&fake, cx);
    model.update(cx, TaskModel::refresh_publishing);
    wait_until(cx, |cx| {
        model.read_with(cx, |m, _| m.publishing_needs_sign_in())
    });

    assert_eq!(ids(&model, cx), Vec::<String>::new());
    assert_eq!(fake.requests("published_copies"), Vec::<Value>::new());
}

#[gpui::test]
fn a_request_while_another_runs_says_so_instead_of_vanishing(cx: &mut TestAppContext) {
    let fake = daemon(true);
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, TaskModel::publish);
    model.update(cx, |m, cx| m.unpublish("old".to_owned(), cx));
    model.read_with(cx, |m, _| {
        assert_eq!(
            m.publishing_error(),
            Some(crate::model::publishing::STILL_RUNNING.get())
        );
    });
    settle(&model, cx);
    assert_eq!(fake.requests("unpublish"), Vec::<Value>::new());
    // The first request went through, so the message about the second goes.
    model.read_with(cx, |m, _| assert_eq!(m.publishing_error(), None));
}

#[gpui::test]
fn a_good_read_clears_an_error_an_earlier_request_left(cx: &mut TestAppContext) {
    let fake = daemon(false);
    let (model, _runtime) = connected(&fake, cx);
    model.update(cx, TaskModel::publish);
    settle(&model, cx);
    model.read_with(cx, |m, _| assert!(m.publishing_error().is_some()));

    model.update(cx, TaskModel::refresh_publishing);
    wait_until(cx, |cx| {
        model.read_with(cx, |m, _| m.publishing_error().is_none())
    });
}

#[gpui::test]
fn a_read_begun_before_a_publish_doesnt_undo_it(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start_concurrent(|request| match request["type"].as_str() {
        Some("accounts") => account(true),
        Some("published_copies") => {
            // Answers after the publish has.
            std::thread::sleep(std::time::Duration::from_millis(300));
            copies(&[copy("old", 1)])
        }
        Some("publish") => copies(&[copy("new", 2), copy("old", 1)]),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    model.update(cx, TaskModel::refresh_publishing);
    model.update(cx, TaskModel::publish);
    settle(&model, cx);
    assert_eq!(ids(&model, cx), ["new", "old"]);

    let published = std::time::Instant::now();
    wait_until(cx, |_| {
        published.elapsed() > std::time::Duration::from_millis(600)
    });
    assert_eq!(ids(&model, cx), ["new", "old"]);
}

#[gpui::test]
fn a_read_begun_during_a_publish_doesnt_undo_it(cx: &mut TestAppContext) {
    // The read's answer waits until the test lets it go.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("accounts") => account(true),
        Some("published_copies") => {
            let _waited = held
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .recv_timeout(std::time::Duration::from_secs(10));
            copies(&[copy("old", 1)])
        }
        Some("publish") => copies(&[copy("new", 2), copy("old", 1)]),
        _ => refused("unsupported", "not in this test"),
    });
    let (model, _runtime) = connected(&fake, cx);
    model.update(cx, TaskModel::publish);
    model.update(cx, TaskModel::refresh_publishing);
    settle(&model, cx);
    assert_eq!(ids(&model, cx), ["new", "old"]);

    // Read before the publish landed, answered after it has.
    wait_until(cx, |_| fake.requests("published_copies").len() == 1);
    release.send(()).unwrap();
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.publishing.signed_in.is_some())
    });
    assert_eq!(ids(&model, cx), ["new", "old"]);
}
