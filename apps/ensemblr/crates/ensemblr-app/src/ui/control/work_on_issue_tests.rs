//! Linear's Work on issue in the window (phase 26): an `Opened` for a
//! Workspace that is live and for one that isn't yet, with and without its
//! draft, and a `Refused`.
use std::time::Duration;

use ensemblr_client::integrations::IntegrationsFailure;
use ensemblr_client::{ControlEvent, Failure, WorkOnIssue, WorkspacesEvent};
use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::json;

use super::tests::crowded_main;
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::control::Confirmations;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::layout::Layout;

/// The daemon tells the app: Linear's script opened or refused something.
fn tell(cx: &mut VisualTestContext, update: WorkOnIssue) {
    cx.update(|_, cx| {
        Confirmations::of(cx).update(cx, |confirmations, cx| {
            confirmations.receive(ControlEvent::WorkOnIssue(update), cx);
        });
    });
    cx.run_until_parked();
}

/// What the daemon sends when it opened `workspace` for an issue.
///
/// `workspace` is the Workspace opened, `seed` whether its draft holds the
/// issue. Returns the update.
fn opened(workspace: WorkspaceId, seed: bool) -> WorkOnIssue {
    WorkOnIssue::Opened { workspace, seed }
}

#[gpui::test]
fn an_opened_workspace_that_is_live_is_selected(cx: &mut TestAppContext) {
    let (app, _, _, cx) = crowded_main(cx);
    cx.update(|_, cx| assert_eq!(app.read(cx).selected(), Some(workspace_id(1))));
    tell(cx, opened(workspace_id(2), false));
    cx.update(|_, cx| {
        assert_eq!(app.read(cx).selected(), Some(workspace_id(2)));
    });
}

#[gpui::test]
fn an_opened_workspace_that_is_not_live_yet_is_selected_once_it_is(cx: &mut TestAppContext) {
    let (app, _, _, cx) = crowded_main(cx);
    tell(cx, opened(workspace_id(99), false));
    cx.update(|_, cx| {
        assert_eq!(
            app.read(cx).selected(),
            Some(workspace_id(1)),
            "nothing to select yet"
        );
    });
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(
                99,
                1,
                "Ninety-nine",
            ))),
            cx,
        );
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(app.read(cx).selected(), Some(workspace_id(99))));
}

#[gpui::test]
fn a_refusal_is_said_in_a_toast(cx: &mut TestAppContext) {
    let (app, _, _, cx) = crowded_main(cx);
    let before = cx.update(|window, cx| window.notifications(cx).len());
    tell(
        cx,
        WorkOnIssue::Refused {
            identifier: "ENG-9".to_owned(),
            failure: Failure::Integrations(IntegrationsFailure::NoProjectForIssue {
                identifier: "ENG-9".to_owned(),
            }),
        },
    );
    let after = cx.update(|window, cx| window.notifications(cx).len());
    assert_eq!(after, before + 1);
    cx.update(|_, cx| {
        assert_eq!(
            app.read(cx).selected(),
            Some(workspace_id(1)),
            "a refusal selects nothing"
        );
    });
}

#[gpui::test]
fn an_opened_new_workspace_puts_its_issue_in_a_draft(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let subscribed = json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": [serde_json::to_value(project(1, "ensemblr")).unwrap()],
        "workspaces": [serde_json::to_value(workspace(1, 1, "One")).unwrap()],
        "sessions": [],
        "harnesses": [],
    }});
    let seed = json!({"ok": {
        "type": "integrations",
        "integrations": "seed",
        "prompt": "Work on ENG-1: Fix it.",
        "attachments": [],
    }});
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed.clone(),
            (Some("integrations"), Some("issue_seed")) => seed.clone(),
            _ => done(),
        }
    });
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-work-on-issue-places");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store()
                .live()
                .any(|summary| summary.id == workspace_id(1))
        })
    });
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| super::start(&app, &layout, cx));
    cx.update(|cx| {
        Confirmations::of(cx).update(cx, |confirmations, cx| {
            confirmations.receive(ControlEvent::WorkOnIssue(opened(workspace_id(1), true)), cx);
        });
    });
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        let drafted = app.read_with(cx, |app, _| {
            let tabs = app.chat().workspaces.get(&workspace_id(1));
            tabs.and_then(|tabs| match tabs.active {
                Some(TabKey::Draft(number)) => app.chat().drafts.get(&TabKey::Draft(number)),
                _ => None,
            })
            .is_some_and(|draft| !draft.message.is_blank())
        });
        if drafted {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the issue never reached a draft"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        app.read_with(cx, |app, _| app.selected()),
        Some(workspace_id(1))
    );
}
