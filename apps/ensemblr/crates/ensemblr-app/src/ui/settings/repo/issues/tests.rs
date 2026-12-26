use std::sync::{Arc, Mutex};

use ensemblr_client::Client;
use ensemblr_client::settings::{IssueLinksView, RepoSettingsView};
use ensemblr_core::EnvironmentId;
use ensemblr_core::integrations::{IssueLink, LinearAccountId, LinkKind, file_links};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::*;
use crate::model::settings::issue_links::{AccountList, IssueChoice};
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
/// repository's Linear pick, which a request made from it changes.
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
                        origin: None,
                        linear: TrackerLinks {
                            picked: held.clone(),
                            file: file_links(&["OPS".to_owned()]),
                            unreadable: false,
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
            (_, Some("set_issue_links"))
                if request["seen"]["links"]["picked"] != to_json(&*held) =>
            {
                json!({"err": {"code": "integrations", "problem": "issue_links_changed"}})
            }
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
    let (pane, window) = pane_over(&app, project_id(1), cx);
    (pane, window, runtime)
}

/// The pane for `project` of `app`, in a window whose root shows dialogs, once
/// both the links and an account's list are there.
fn pane_over<'a>(
    app: &Entity<AppState>,
    project: ensemblr_core::ProjectId,
    cx: &'a mut TestAppContext,
) -> (Entity<IssuesPane>, &'a mut VisualTestContext) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let state = cx.new(|cx| RepoSettings::new(app.clone(), Some(project), cx));
    let pane = cx.new(|cx| IssuesPane::new(state, cx));
    let body = pane.clone();
    let (_, window) = cx.add_window_view(|window, cx| gpui::base::Root::new(body, window, cx));
    wait_until_window(window, |cx| {
        pane.read_with(cx, |pane, cx| {
            let offers = pane.lists.read(cx).offers(LinkTracker::Linear);
            !pane.state.read(cx).pending()
                && pane.state.read(cx).view().is_some()
                && offers.choices().len() == 2
        })
    });
    (pane, window)
}

/// The ids of the Linear pick `pane` shows; `None` for no pick.
fn shown(pane: &Entity<IssuesPane>, cx: &VisualTestContext) -> Option<Vec<String>> {
    pane.read_with(cx, |pane, cx| {
        let picked = pane
            .state
            .read(cx)
            .view()?
            .issue_links
            .linear
            .picked
            .as_ref()?;
        Some(picked.iter().map(|link| link.id.clone()).collect())
    })
}

/// The Linear project `id`, as a pick keeps it.
fn next(id: &str) -> IssueLink {
    IssueLink {
        kind: LinkKind::Project,
        id: id.to_owned(),
        name: id.to_owned(),
    }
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
        kind: LinkKind::Project,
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

#[gpui::test]
fn a_change_made_from_a_list_that_changed_meanwhile_says_so_and_shows_the_new_one(
    cx: &mut TestAppContext,
) {
    let held = Arc::new(Mutex::new(Some(vec![next("x"), next("y")])));
    let fake = daemon(Arc::clone(&held));
    let (pane, window, _runtime) = on_issues(&fake, cx);
    let failure = |cx: &VisualTestContext| {
        pane.read_with(cx, |pane, cx| {
            pane.state.read(cx).failure().map(str::to_owned)
        })
    };

    *held.lock().expect("no test thread panicked holding it") = Some(vec![next("x")]);
    pane.update(window, |pane, cx| pane.remove(LinkTracker::Linear, 1, cx));

    let new = Some(vec!["x".to_owned()]);
    wait_until_window(window, |cx| shown(&pane, cx) == new);
    let said = failure(window).expect("the refusal is said");
    assert!(said.contains("wasn't saved"), "{said}");
    let reads = fake.requests("read_repo_settings").len();
    fake.integrations_changed(&overview(&[(1, "acme")], &[])["ok"]["info"]);
    wait_until_window(window, |cx| {
        fake.requests("read_repo_settings").len() > reads
            && !pane.read_with(cx, |pane, cx| pane.state.read(cx).pending())
    });
    assert_eq!(failure(window), Some(said), "the feed doesn't wipe it");
}

#[gpui::test]
fn the_pane_of_another_machines_repository_follows_that_machine(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let client = |fake: &FakeDaemon| {
        runtime
            .block_on(Client::connect(fake.socket(), "issues pane tests"))
            .expect("the fake answers")
    };
    let studio = EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let held = Arc::new(Mutex::new(Some(vec![next("x")])));
    let fake = daemon(Arc::clone(&held));
    let first = client(&fake);
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_io(&io)
            .with_environment_client(studio, first)
    });
    let (pane, window) = pane_over(&app, project_id(101), cx);

    *held.lock().expect("no test thread panicked holding it") = Some(Vec::new());
    fake.integrations_changed(&overview(&[(1, "acme")], &[])["ok"]["info"]);
    wait_until_window(window, |cx| shown(&pane, cx) == Some(Vec::new()));

    let restarted = daemon(Arc::new(Mutex::new(Some(vec![next("y")]))));
    for client in [None, Some(client(&restarted))] {
        app.update(window, |app, cx| {
            app.set_environment_client(studio, client);
            cx.notify();
        });
        window.run_until_parked();
    }
    wait_until_window(window, |cx| shown(&pane, cx) == Some(vec!["y".to_owned()]));
}

/// A Linear account that lists the projects `names`.
fn account(names: &[&str]) -> Vec<AccountList> {
    let choices = names.iter().map(|name| IssueChoice {
        kind: LinkKind::Project,
        id: (*name).to_owned(),
        key: String::new(),
        name: (*name).to_owned(),
        organization: "Acme".to_owned(),
    });
    vec![AccountList {
        account: LinearAccountId::from_uuid(uuid::Uuid::from_u128(1)).into(),
        name: "Acme".to_owned(),
        listed: Listed::Ready {
            choices: choices.collect(),
            more_projects: false,
            more_teams: false,
        },
    }]
}

#[gpui::test]
fn the_selected_row_stays_in_view_and_enter_never_links_another_in_its_place(
    cx: &mut TestAppContext,
) {
    const EARLIER: [&str; 11] = [
        "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9", "pear",
    ];
    let fake = daemon(Arc::new(Mutex::new(Some(Vec::new()))));
    let (pane, window, _runtime) = on_issues(&fake, cx);
    let (state, lists) = pane.read_with(window, |pane, _| (pane.state.clone(), pane.lists.clone()));
    let show = |names: &[&str], window: &mut VisualTestContext| {
        let accounts = account(names);
        lists.update(window, |lists, cx| {
            lists.show(accounts);
            cx.notify();
        });
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
    };
    window.update(|window, cx| {
        dialog::open(&state, &lists, LinkTracker::Linear, window, cx);
    });
    show(&["pear"], window);
    window.simulate_keystrokes("down");
    assert!(window.debug_bounds("issue-links-row-0").is_some());

    show(&EARLIER, window);
    assert!(
        window.debug_bounds("issue-links-row-10").is_some(),
        "the selected row is scrolled into view"
    );

    show(&EARLIER[..10], window);
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert_eq!(sent(&fake), [] as [Option<Vec<String>>; 0]);

    window.simulate_keystrokes("down enter");
    wait_closed(window);
    landed(&fake, &pane, 1, window);
    assert_eq!(sent(&fake), [Some(vec!["a0".to_owned()])]);
}

#[test]
fn controls_that_look_alike_have_names_of_their_own() {
    let row = |name: &str, organization: &str| LinkRow {
        kind: LinkKind::Container,
        name: Some(name.to_owned()),
        key: "WEB".to_owned(),
        organizations: vec![organization.to_owned()],
        missing: false,
        ambiguous: false,
    };
    let named: std::collections::HashSet<String> = [
        words::remove(&row("Website", "Acme"), LinkTracker::Kaneo),
        words::remove(&row("Website", "Globex"), LinkTracker::Kaneo),
        words::remove(&row("Website", "Acme"), LinkTracker::Linear),
        words::add_to(LinkTracker::Linear).to_owned(),
        words::add_to(LinkTracker::Kaneo).to_owned(),
        words::use_file(LinkTracker::Linear).to_owned(),
        words::use_file(LinkTracker::Kaneo).to_owned(),
    ]
    .into();
    assert_eq!(named.len(), 7);
    let AccountList { listed, .. } = account(&["Next"]).remove(0);
    let Listed::Ready { choices, .. } = listed else {
        unreachable!("the account has answered");
    };
    let choice = |linked| words::choice(&choices[0], LinkTracker::Linear, linked);
    assert_ne!(choice(true), choice(false));
    assert!(choice(false).contains("Next") && choice(false).contains("Acme"));
}
