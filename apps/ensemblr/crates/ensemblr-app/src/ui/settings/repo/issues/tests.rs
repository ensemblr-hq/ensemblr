use std::sync::{Arc, Mutex};

use ensemblr_client::settings::RepoSettingsView;
use ensemblr_core::integrations::{IssueLink, file_links};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::*;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{
    FakeDaemon, done, overview, subscribed, wait_closed, wait_until, wait_until_window,
};

/// Returns `value` as the daemon writes it.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// A daemon with one repository whose file names the team `OPS`, one Linear
/// account with the project Next and the team Engineering, and `held`, the
/// repository's Linear pick, which a request changes.
fn daemon(held: Arc<Mutex<Option<Vec<IssueLink>>>>) -> FakeDaemon {
    FakeDaemon::start(move |request| {
        let mut held = held.lock().expect("no test thread panicked holding it");
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (Some("read_repo_settings"), _) => json!({"ok": {
                "type": "repo_settings",
                "view": to_json(RepoSettingsView {
                    project: project_id(1),
                    workspace: None,
                    path: "/code/web/.ensemblr/settings.toml".into(),
                    file: RepoFile::Parsed,
                    keys: Vec::new(),
                    scripts: ensemblr_core::settings::Scripts::default(),
                    infisical: None,
                    issue_links: IssueLinksView {
                        linear: TrackerLinks {
                            picked: held.clone(),
                            file: file_links(&["OPS".to_owned()]),
                        },
                        kaneo: TrackerLinks::default(),
                    },
                    diagnostics: Vec::new(),
                    stranded: false,
                }),
            }}),
            (_, Some("overview" | "subscribe")) => overview(&[(1, "acme")], &[]),
            (_, Some("linear_metadata")) => json!({"ok": {
                "type": "integrations", "integrations": "linear_metadata", "metadata": {
                    "account": request["account"],
                    "viewer": {"id": "me", "name": "Me"},
                    "teams": [{"id": "team", "key": "ENG", "name": "Engineering", "states": []}],
                    "users": [],
                    "projects": [{"id": "next", "name": "Next"}],
                    "labels": [],
                },
            }}),
            (_, Some("set_issue_links")) => {
                *held = serde_json::from_value(request["links"].clone()).expect("links");
                done()
            }
            _ => done(),
        }
    })
}

/// The lists `fake` was sent, in order.
fn sent(fake: &FakeDaemon) -> Vec<Option<Vec<String>>> {
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "set_issue_links")
        .map(|request| {
            let links: Option<Vec<IssueLink>> =
                serde_json::from_value(request["links"].clone()).expect("links");
            Some(links?.into_iter().map(|link| link.id).collect())
        })
        .collect()
}

/// The pane for the repository of `fake`, in a window whose root shows dialogs,
/// once both the links and the account's list are there.
fn on_issues<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<IssuesPane>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let state = cx.new(|cx| RepoSettings::new(app.clone(), Some(project_id(1)), cx));
    let pane = cx.new(|cx| IssuesPane::new(state, cx));
    let body = pane.clone();
    let (_, window) = cx.add_window_view(|window, cx| gpui::base::Root::new(body, window, cx));
    wait_until_window(window, |cx| {
        pane.read_with(cx, |pane, cx| {
            !pane.state.read(cx).pending()
                && pane.state.read(cx).view().is_some()
                && pane
                    .lists
                    .read(cx)
                    .offers(LinkTracker::Linear)
                    .choices()
                    .len()
                    == 2
        })
    });
    (pane, window, runtime)
}

/// Waits until `count` changes reached `fake` and `pane` shows the last.
fn landed(
    fake: &FakeDaemon,
    pane: &Entity<IssuesPane>,
    count: usize,
    window: &mut VisualTestContext,
) {
    wait_until_window(window, |cx| {
        sent(fake).len() == count && !pane.read_with(cx, |pane, cx| pane.state.read(cx).pending())
    });
}

#[gpui::test]
fn enter_in_the_dialog_adds_to_the_files_list_once_and_closes(cx: &mut TestAppContext) {
    let fake = daemon(Arc::default());
    let (pane, window, _runtime) = on_issues(&fake, cx);

    window.update(|window, cx| {
        let (state, lists) = {
            let pane = pane.read(cx);
            (pane.state.clone(), pane.lists.clone())
        };
        dialog::open(&state, &lists, LinkTracker::Linear, window, cx);
    });
    window.run_until_parked();
    window.simulate_input("nex");
    window.run_until_parked();
    window.simulate_keystrokes("enter");

    wait_closed(window);
    landed(&fake, &pane, 1, window);
    assert_eq!(
        sent(&fake),
        [Some(vec!["OPS".to_owned(), "next".to_owned()])]
    );
}

#[gpui::test]
fn picking_what_is_linked_already_only_closes_the_dialog(cx: &mut TestAppContext) {
    let next = IssueLink {
        kind: ensemblr_core::integrations::LinkKind::Project,
        id: "next".to_owned(),
        name: "Next".to_owned(),
    };
    let fake = daemon(Arc::new(Mutex::new(Some(vec![next]))));
    let (pane, window, _runtime) = on_issues(&fake, cx);

    window.update(|window, cx| {
        let (state, lists) = {
            let pane = pane.read(cx);
            (pane.state.clone(), pane.lists.clone())
        };
        dialog::open(&state, &lists, LinkTracker::Linear, window, cx);
    });
    window.run_until_parked();
    window.simulate_keystrokes("enter");

    wait_closed(window);
    assert_eq!(sent(&fake), [] as [Option<Vec<String>>; 0]);
}

#[gpui::test]
fn removing_the_last_link_sends_an_empty_list_and_the_file_comes_back_on_request(
    cx: &mut TestAppContext,
) {
    let fake = daemon(Arc::default());
    let (pane, window, _runtime) = on_issues(&fake, cx);
    let linear = |cx: &VisualTestContext| {
        pane.read_with(cx, |pane, cx| {
            pane.state
                .read(cx)
                .view()
                .map(|view| view.issue_links.linear.clone())
        })
        .expect("the links are read")
    };

    pane.update(window, |pane, cx| pane.remove(LinkTracker::Linear, 0, cx));
    landed(&fake, &pane, 1, window);
    assert_eq!(sent(&fake), [Some(Vec::new())]);
    wait_until_window(window, |cx| linear(cx).picked == Some(Vec::new()));

    pane.update(window, |pane, cx| {
        pane.state.update(cx, |state, cx| {
            state.set_issue_links(LinkTracker::Linear, None, cx);
        });
    });
    landed(&fake, &pane, 2, window);
    wait_until_window(window, |cx| linear(cx).picked.is_none());
}

#[gpui::test]
fn a_change_of_another_machine_shows_in_the_open_pane(cx: &mut TestAppContext) {
    let held: Arc<Mutex<Option<Vec<IssueLink>>>> = Arc::default();
    let fake = daemon(Arc::clone(&held));
    let (pane, window, _runtime) = on_issues(&fake, cx);

    *held.lock().expect("no test thread panicked holding it") = Some(Vec::new());
    let info = overview(&[(1, "acme")], &[])["ok"]["info"].clone();
    wait_until_window(window, |cx| {
        fake.integrations_changed(&info);
        pane.read_with(cx, |pane, cx| {
            pane.state
                .read(cx)
                .view()
                .is_some_and(|view| view.issue_links.linear.picked == Some(Vec::new()))
        })
    });
}
