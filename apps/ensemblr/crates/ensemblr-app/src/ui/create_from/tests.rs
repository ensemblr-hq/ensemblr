//! Create from…'s layout in the dialog: the search field's ring shows
//! whole, and the list shows whole rows on its inset, at the smallest
//! window and a common one.

use ensemblr_client::integrations::TrackersEvent;
use ensemblr_client::{PullRequestInfo, PullRequestState, WorkspacesEvent};
use ensemblr_ui::dialog;
use ensemblr_ui::result_list::LIST_INSET;
use gpui::{AppContext as _, Bounds, Entity, Pixels, TestAppContext, VisualTestContext, px, size};

use super::{CreateFrom, LIST, ROW, RowKey, SEARCH, VISIBLE};
use crate::model::create_from::{IssueOrganization, IssueProject, Tab};
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};

/// Opens Create from… on Issues with a long Backlog in a `wide` by `high`
/// window in `cx`. Returns the painted window and dialog after two frames
/// so the tests can inspect layout or drive interaction.
fn issues_open(
    cx: &mut TestAppContext,
    wide: f32,
    high: f32,
) -> (&mut VisualTestContext, Entity<CreateFrom>) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.simulate_resize(size(px(wide), px(high)));
    window.run_until_parked();
    let dialog = window.update(|window, cx| {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.receive(
                Feed::Event(WorkspacesEvent::Resubscribed {
                    projects: vec![project(1, "concierge")],
                    workspaces: Vec::new(),
                    sessions: Vec::new(),
                    harnesses: Vec::new(),
                }),
                cx,
            );
            app.set_issues_fixture(super::testing::two_organizations(), cx);
            crate::state::trackers::receive(
                &mut app.trackers.backlog,
                TrackersEvent::Resubscribed {
                    issues: super::testing::multi_org_backlog(),
                    freshness: Vec::new(),
                },
            );
        });
        let dialog = super::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (Vec::new(), Vec::new()), 0, window, cx);
        });
        dialog
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, cx| window.draw(cx).clear(cx));
    (window, dialog)
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} was not drawn"))
}

/// The list's last whole row: row [`VISIBLE`] less one.
const LAST_ROW: &str = "create-from-row-6";
const _: () = assert!(VISIBLE == 7, "LAST_ROW names row VISIBLE - 1");

/// The two windows every check runs in: the smallest and a common one.
const WINDOWS: [(f32, f32); 2] = [(960., 600.), (1440., 900.)];

/// Picks the row `key` of `dialog` and presses its Create button, or New
/// branch when `new_branch`, in the window of `cx`.
fn press(dialog: &Entity<CreateFrom>, key: RowKey, new_branch: bool, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        dialog.update(cx, |dialog, _| {
            dialog.selected = Some(key);
            dialog.new_branch = new_branch;
        });
        dialog::submit(window, cx);
    });
}

#[gpui::test]
fn the_search_field_sits_on_the_dialogs_inset(cx: &mut TestAppContext) {
    for (wide, high) in WINDOWS {
        let (window, _) = issues_open(cx, wide, high);
        let field = bounds(window, SEARCH);
        let surface = bounds(window, "dialog-0");
        let inset = px(1. + ensemblr_ui::space::DIALOG);
        assert_eq!(field.top() - surface.top(), inset, "at {wide}x{high}");
        assert_eq!(field.left() - surface.left(), inset, "at {wide}x{high}");
        assert_eq!(surface.right() - field.right(), inset, "at {wide}x{high}");
    }
}

#[gpui::test]
fn the_issue_list_shows_whole_rows_on_its_inset(cx: &mut TestAppContext) {
    for (wide, high) in WINDOWS {
        let (window, _) = issues_open(cx, wide, high);
        let frame = bounds(window, LIST);
        let first = bounds(window, "create-from-row-0");
        let last = bounds(window, LAST_ROW);
        let surface = bounds(window, "dialog-0");
        assert_eq!(
            first.top() - frame.top(),
            px(LIST_INSET),
            "at {wide}x{high}"
        );
        assert_eq!(first.size.height, px(ROW));
        assert_eq!(last.bottom() - first.top(), px(ROW * 7.));
        assert_eq!(surface.bottom() - last.bottom(), px(LIST_INSET + 1.));
    }
}

/// The head of the pull request [`creating_daemon`] asks about.
const STRANGERS_HEAD: &str = "f1dd9c3cd555bf8bee4e9ad8fe33f6b9738b6505";

/// A daemon with Project 1, no Workspaces and the branch `feature/x`: it
/// makes each Workspace under the id asked for, unless `refuse`, and asks
/// before making one from a pull request whose commit isn't agreed to.
fn creating_daemon(refuse: bool) -> crate::state::fake_daemon::FakeDaemon {
    use crate::model::workspaces::testing::workspace;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};
    use serde_json::json;
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([serde_json::to_value(project(1, "concierge")).unwrap()]),
            &json!([]),
        ),
        Some("list_branches") => json!({"ok": {"type": "branches", "branches": [{
            "name": "feature/x", "local": true, "remote": false, "default": false,
            "checked_out": false, "updated": 0,
        }]}}),
        Some("integrations") if request["integrations"] == "overview" => {
            crate::state::fake_daemon::overview(&[], &[(30, "org-acme")])
        }
        Some("integrations") if request["integrations"] == "resolve_kaneo_link" => {
            json!({"ok":{"type":"integrations","integrations":"kaneo_issue_resolved","issue":"issue-30"}})
        }
        Some("create_workspace") if refuse => json!({"err": {"code": "unsupported"}}),
        Some("create_workspace")
            if request["source"]["kind"] == "pull_request"
                && request["source"]["accepted"].is_null() =>
        {
            json!({"err": {"code": "fork_asks", "number": 4, "repository": "bob/kaneo",
                "author": "bob", "commit": STRANGERS_HEAD}})
        }
        Some("create_workspace") => {
            let mut summary = serde_json::to_value(workspace(7, 1, "feature-x")).unwrap();
            summary["id"] = request["id"].clone();
            json!({"ok": {"type": "workspace", "summary": summary, "notices": []}})
        }
        _ => done(),
    })
}

/// Create from… on `fake`'s Project 1, on the Branches tab once its
/// branch came; the app, the dialog, its window and the client's runtime.
fn on_branches<'a>(
    fake: &crate::state::fake_daemon::FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<CreateFrom>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let app = cx.new(|cx| {
        AppState::connect(
            &io,
            crate::state::app::tests::places_in("ensemblr-app-test-create-from", fake.socket()),
            cx,
        )
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.simulate_resize(size(px(1440.), px(900.)));
    let dialog = window.update(|window, cx| {
        let dialog = super::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| dialog.show_tab(Tab::Branches, window, cx));
        dialog
    });
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| dialog.read(cx).rows.len() == 1)
    });
    (app, dialog, window, runtime)
}

#[gpui::test]
fn create_says_creating_on_its_row_at_once_and_closes_on_the_new_workspace(
    cx: &mut TestAppContext,
) {
    let fake = creating_daemon(false);
    let (app, dialog, window, _runtime) = on_branches(&fake, cx);
    let branch = RowKey::Source("branch-feature/x".into());
    press(&dialog, branch.clone(), false, window);
    let (key, picked) = window
        .update(|_, cx| dialog.read(cx).creating.clone())
        .expect("the row is creating");
    assert_eq!(key, branch);
    press(&dialog, branch, false, window);
    crate::ui::chat::view::tests::settle(window, |cx| {
        !cx.update(gpui_component::WindowExt::has_active_dialog)
    });
    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["id"], serde_json::to_value(picked).unwrap());
    assert_eq!(
        asked[0]["source"],
        serde_json::json!({"kind": "branch", "name": "feature/x", "duplicate": false})
    );
    let selected = window.update(|_, cx| app.read(cx).selected());
    assert_eq!(selected, Some(picked));
}

#[gpui::test]
fn new_branch_on_a_free_branch_cuts_one_from_its_tip(cx: &mut TestAppContext) {
    let fake = creating_daemon(false);
    let (_app, dialog, window, _runtime) = on_branches(&fake, cx);
    press(
        &dialog,
        RowKey::Source("branch-feature/x".into()),
        true,
        window,
    );
    crate::ui::chat::view::tests::settle(window, |_| fake.requests("create_workspace").len() == 1);
    assert_eq!(
        fake.requests("create_workspace")[0]["source"],
        serde_json::json!({"kind": "branch", "name": "feature/x", "duplicate": true})
    );
}

#[gpui::test]
fn a_refused_create_says_why_and_tries_again(cx: &mut TestAppContext) {
    let fake = creating_daemon(true);
    let (_app, dialog, window, _runtime) = on_branches(&fake, cx);
    press(
        &dialog,
        RowKey::Source("branch-feature/x".into()),
        false,
        window,
    );
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| dialog.read(cx).failed.is_some())
    });
    for _ in 0..2 {
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert!(window.debug_bounds("create-from-failed-below").is_some());
    let failed = window.update(|_, cx| dialog.read(cx).creating.is_none());
    assert!(failed, "the row takes a press again");
    press(
        &dialog,
        RowKey::Source("branch-feature/x".into()),
        false,
        window,
    );
    crate::ui::chat::view::tests::settle(window, |_| fake.requests("create_workspace").len() == 2);
}

/// Lists another user's pull request 4 in `dialog` and presses its Create
/// button, until the daemon's question is over the dialog.
fn ask_about_a_strangers(dialog: &Entity<CreateFrom>, cx: &mut VisualTestContext) {
    let pull = PullRequestInfo {
        number: 4,
        title: "Sync".to_owned(),
        author: "bob".to_owned(),
        head: "main".to_owned(),
        base: "main".to_owned(),
        url: "https://github.com/you/kaneo/pull/4".to_owned(),
        draft: false,
        state: PullRequestState::Open,
        cross_repository: true,
        head_repository: Some("bob/kaneo".to_owned()),
        updated_at: "2026-10-28T12:00:00Z".to_owned(),
        forge: None,
    };
    cx.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::PullRequests, (Vec::new(), vec![pull]), 0, window, cx);
        });
    });
    press(dialog, RowKey::Source("pull-4".into()), false, cx);
    crate::ui::chat::view::tests::settle(cx, |cx| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.debug_bounds("dialog-ok").is_some()
    });
}

#[gpui::test]
fn enter_doesnt_agree_to_run_another_users_code(cx: &mut TestAppContext) {
    let fake = creating_daemon(false);
    let (_app, dialog, window, _runtime) = on_branches(&fake, cx);
    ask_about_a_strangers(&dialog, window);

    window.simulate_keystrokes("enter");
    window.run_until_parked();

    assert_eq!(fake.requests("create_workspace").len(), 1);
}

#[gpui::test]
fn agreeing_makes_the_workspace_at_the_commit_asked_about(cx: &mut TestAppContext) {
    let fake = creating_daemon(false);
    let (app, dialog, window, _runtime) = on_branches(&fake, cx);
    ask_about_a_strangers(&dialog, window);
    let ok = bounds(window, "dialog-ok").center();

    window.simulate_click(ok, gpui::Modifiers::default());
    crate::ui::chat::view::tests::settle(window, |cx| {
        !cx.update(gpui_component::WindowExt::has_active_dialog)
    });

    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 2);
    assert_eq!(
        asked[1]["source"],
        serde_json::json!({"kind": "pull_request", "number": 4, "accepted": STRANGERS_HEAD})
    );
    let selected = window.update(|_, cx| app.read(cx).selected());
    assert_eq!(serde_json::to_value(selected).unwrap(), asked[1]["id"]);
}

/// Canceling a GitLab request's code confirmation leaves neutral row words and makes nothing.
#[gpui::test]
fn canceling_a_gitlab_fork_confirmation_keeps_neutral_row_words(cx: &mut TestAppContext) {
    use ensemblr_client::ForgeInfo;
    use ensemblr_core::forge::{Forge, ForgeCapabilities};

    let fake = creating_daemon(false);
    let (app, dialog, window, _runtime) = on_branches(&fake, cx);
    window.update(|_, cx| {
        let mut project = project(1, "concierge");
        project.forge = Some(ForgeInfo {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            path: "you/kaneo".to_owned(),
            web_url: "https://gitlab.com/you/kaneo".to_owned(),
            capabilities: ForgeCapabilities::default(),
        });
        app.update(cx, |app, cx| {
            app.receive(Feed::Event(WorkspacesEvent::ProjectChanged(project)), cx);
        });
    });
    ask_about_a_strangers(&dialog, window);
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    window.update(|_, cx| {
        assert_eq!(super::forge_of(&app, project_id(1), cx), Some(Forge::Gitlab));
        let (_, words) = dialog.read(cx).failed.as_ref().unwrap();
        assert_eq!(words, "This request comes from a repository that isn't yours. Ensemblr asks before running its code.");
    });
    assert_eq!(fake.requests("create_workspace").len(), 1);
}

#[gpui::test]
fn closing_create_from_remembers_the_issues_tab(cx: &mut TestAppContext) {
    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(dialog::dismiss);
    window.update(|window, cx| {
        let app = dialog.read(cx).app.clone();
        let reopened = super::open(&app, project_id(1), window, cx);
        assert_eq!(reopened.read(cx).tab, Tab::Issues);
    });
}

#[gpui::test]
fn refreshed_issues_keep_selection_and_feedback_by_tracker_key(cx: &mut TestAppContext) {
    use ensemblr_core::integrations::{LinearIssueId, LinearOrganizationId, TrackerKey};

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|window, cx| {
        let app = dialog.read(cx).app.clone();
        let mut first = super::testing::long_backlog().remove(0);
        first.priority = 1;
        let mut second = first.clone();
        second.key = TrackerKey::Linear {
            organization: LinearOrganizationId::new("other-org"),
            issue: LinearIssueId::new("same-display-id"),
        };
        second.priority = 2;
        let key = RowKey::Issue(first.key.clone());
        let reload = |issues, cx: &mut gpui::App| {
            app.update(cx, |app, _| {
                crate::state::trackers::receive(
                    &mut app.trackers.backlog,
                    TrackersEvent::Resubscribed {
                        issues,
                        freshness: Vec::new(),
                    },
                );
            });
        };
        reload(vec![first.clone(), second.clone()], cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (Vec::new(), Vec::new()), 0, window, cx);
            dialog.show_made(None, cx);
            assert_eq!(dialog.creating.as_ref().map(|(key, _)| key), Some(&key));
            dialog.creating = None;
            dialog.show_made(Some("refused"), cx);
        });

        second.priority = 1;
        first.priority = 2;
        reload(vec![first, second.clone()], cx);
        dialog.update(cx, |dialog, cx| {
            dialog.refilter(false, cx);
            assert_ne!(dialog.rows[0].key, key);
            assert_eq!(dialog.selected.as_ref(), Some(&key));
            assert_eq!(dialog.failed.as_ref().map(|(key, _)| key), Some(&key));
        });

        reload(vec![second.clone()], cx);
        dialog.update(cx, |dialog, cx| {
            dialog.refilter(false, cx);
            assert_eq!(
                dialog.selected.as_ref(),
                Some(&key),
                "no other row is picked in the vanished one's place"
            );
        });
    });
}

#[gpui::test]
fn the_organization_and_project_filters_scope_the_rows_and_survive_reopening(
    cx: &mut TestAppContext,
) {
    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        let organization = IssueOrganization::linear("org-acme");
        dialog.update(cx, |dialog, cx| {
            dialog.filter(
                super::filters::IssueFilter::Organization(Some(organization)),
                cx,
            );
            dialog.filter(
                super::filters::IssueFilter::Project(Some(IssueProject::linear(
                    "org-acme", "Helix",
                ))),
                cx,
            );
            assert_eq!(dialog.rows.len(), 2);
            assert!(
                dialog
                    .rows
                    .iter()
                    .all(|row| row.tag.as_deref() == Some("Acme · Helix"))
            );
        });
    });

    window.update(dialog::dismiss);
    window.update(|window, cx| {
        let app = dialog.read(cx).app.clone();
        let reopened = super::open(&app, project_id(1), window, cx);
        reopened.update(cx, |dialog, cx| {
            assert_eq!(dialog.rows.len(), 2);
            dialog.filter(super::filters::IssueFilter::Organization(None), cx);
            assert_eq!(
                dialog.rows.len(),
                2,
                "Acme's Helix no longer takes Orbit's Helix issue with it"
            );
            dialog.filter(super::filters::IssueFilter::Project(None), cx);
            assert_eq!(dialog.rows.len(), 15);
        });
    });
}

#[gpui::test]
fn a_remembered_project_outside_the_choices_counts_as_none(cx: &mut TestAppContext) {
    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        let app = dialog.read(cx).app.clone();
        app.update(cx, |app, _| {
            app.create_from.project = Some(IssueProject::linear("org-acme", "Elsewhere"));
        });
        dialog.update(cx, |dialog, cx| {
            dialog.refilter(false, cx);
            assert_eq!(dialog.issue_project(cx), None);
            assert_eq!(
                dialog.app.read(cx).create_from.project,
                None,
                "the refreshed choices don't hold it, so it is forgotten"
            );
            assert_eq!(dialog.rows.len(), 15);

            let orbit = IssueOrganization::linear("org-orbit");
            dialog.filter(super::filters::IssueFilter::Organization(Some(orbit)), cx);
            dialog.filter(
                super::filters::IssueFilter::Project(Some(IssueProject::linear(
                    "org-orbit",
                    "CVRD",
                ))),
                cx,
            );
            assert_eq!(dialog.issue_project(cx), None, "CVRD has no Orbit issue");
            assert_eq!(dialog.rows.len(), 1);
        });
    });
}

#[gpui::test]
fn the_project_menu_keys_projects_by_organization_and_follows_the_chosen_one(
    cx: &mut TestAppContext,
) {
    use super::filters::IssueFilter;

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            let helix = |dialog: &CreateFrom, cx: &gpui::App| {
                dialog
                    .project_choices(cx)
                    .into_iter()
                    .filter(|(project, _)| project.id == "Helix")
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                helix(dialog, cx),
                [
                    (
                        IssueProject::linear("org-acme", "Helix"),
                        "Acme · Helix".to_owned()
                    ),
                    (
                        IssueProject::linear("org-orbit", "Helix"),
                        "Orbit · Helix".to_owned()
                    ),
                ],
                "two organizations' Helix stay two choices, each with its organization"
            );

            dialog.filter(
                IssueFilter::Organization(Some(IssueOrganization::linear("org-orbit"))),
                cx,
            );
            let choices = dialog.project_choices(cx);
            assert_eq!(
                choices,
                [(
                    IssueProject::linear("org-orbit", "Helix"),
                    "Helix".to_owned()
                )]
            );

            dialog.filter(
                IssueFilter::Project(Some(IssueProject::linear("org-orbit", "Helix"))),
                cx,
            );
            assert_eq!(dialog.rows.len(), 1);

            dialog.filter(
                IssueFilter::Organization(Some(IssueOrganization::linear("org-acme"))),
                cx,
            );
            assert!(
                dialog.app.read(cx).create_from.project.is_none(),
                "a project of another organization is cleared"
            );
            assert_eq!(dialog.rows.len(), 14);
        });
    });
}

#[gpui::test]
fn typing_an_issue_id_selects_its_row_so_enter_has_a_target(cx: &mut TestAppContext) {
    use ensemblr_core::integrations::{LinearIssueId, LinearOrganizationId, TrackerKey};

    let key = |number: u32| {
        RowKey::Issue(TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-acme"),
            issue: LinearIssueId::new(format!("issue-{number}")),
        })
    };
    let (window, dialog) = issues_open(cx, 960., 600.);
    let first = window.update(|_, cx| dialog.read(cx).selected.clone());
    let typed = if first == Some(key(205)) { 206 } else { 205 };
    window.simulate_input(&format!("AA-{typed}"));
    window.run_until_parked();
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        assert_eq!(dialog.rows.len(), 1);
        assert_eq!(dialog.rows[0].key, key(typed));
        assert_eq!(dialog.selected.as_ref(), Some(&key(typed)));
    });
}

#[gpui::test]
fn a_filter_and_a_search_that_hide_every_issue_say_nothing_matches(cx: &mut TestAppContext) {
    use super::filters::IssueFilter;

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.filter(
                IssueFilter::Organization(Some(IssueOrganization::linear("org-orbit"))),
                cx,
            );
            "zzz".clone_into(&mut dialog.text);
            dialog.refilter(false, cx);
            assert!(dialog.rows.is_empty(), "no issue is titled zzz");
            assert_eq!(
                dialog.status(cx).text,
                crate::strings::create_from::nothing(Tab::Issues, true, None)
            );
        });
    });
}

#[gpui::test]
fn a_remote_alone_does_not_make_a_project_github(cx: &mut TestAppContext) {
    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        let app = dialog.read(cx).app.clone();
        assert!(
            app.read(cx)
                .store()
                .project(project_id(1))
                .is_some_and(|p| p.remote.is_some())
        );
        assert_eq!(super::forge_of(&app, project_id(1), cx), None);
    });
}

/// Creates a Workspace from a Kaneo row after resolving its scoped URL.
#[gpui::test]
fn kaneo_row_creates_a_workspace(cx: &mut TestAppContext) {
    let fake = creating_daemon(false);
    let (app, dialog, window, _runtime) = on_branches(&fake, cx);
    let model = crate::ui::snapshots::issues_view::kaneo_fixture(false);
    let issue = model.issues[0].clone();
    app.update(window, |app, cx| {
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: vec![ensemblr_core::integrations::TrackerIssue {
                    takers: vec![project_id(1)],
                    ..issue
                }],
                freshness: vec![],
            },
        );
        cx.notify();
    });
    let key = window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (vec![], vec![]), 0, window, cx);
            dialog.rows[0].key.clone()
        })
    });
    press(&dialog, key, false, window);
    crate::ui::chat::view::tests::settle(window, |cx| {
        !cx.update(gpui_component::WindowExt::has_active_dialog)
    });
    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["source"]["kind"], "kaneo_issue");
    assert_eq!(asked[0]["source"]["issue"], "issue-30");
    let resolved = fake.requests("integrations");
    assert!(resolved.iter().any(|request| {
        request["integrations"] == "resolve_kaneo_link"
            && request["link"]
                .as_str()
                .is_some_and(|url| url.contains("organization/org-acme/project/app/task/issue-30"))
    }));
}

/// Confirms the exact Issues-view issue even when no Backlog row exists.
#[gpui::test]
fn kaneo_detail_without_backlog_keeps_the_selected_issue(cx: &mut TestAppContext) {
    let fake = creating_daemon(false);
    let (app, _dialog, window, _runtime) = on_branches(&fake, cx);
    let issue = crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0].clone();
    window.update(dialog::dismiss);
    window.run_until_parked();
    window.update(|window, cx| {
        crate::ui::integrations::trackers::choose_issue(&app, &issue, None, window, cx);
    });
    let row = format!("choose-repository-{}", project_id(1));
    let row: &'static str = Box::leak(row.into_boxed_str());
    crate::ui::chat::view::tests::settle(window, |cx| cx.debug_bounds(row).is_some());
    let bounds = window.debug_bounds(row).unwrap();
    window.simulate_click(bounds.center(), gpui::Modifiers::none());
    window.run_until_parked();
    window.simulate_keystrokes("enter");
    window.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    crate::ui::chat::view::tests::settle(window, |_| !fake.requests("create_workspace").is_empty());
    assert_eq!(
        fake.requests("create_workspace")[0]["source"]["issue"],
        "issue-30"
    );
    assert_eq!(
        fake.requests("integrations")
            .iter()
            .find(|r| r["integrations"] == "resolve_kaneo_link")
            .unwrap()["link"],
        issue.url
    );
}

/// Offers only the repositories an Issues-view issue's detail names, and none when it names none.
#[gpui::test]
fn kaneo_detail_offers_only_the_repositories_that_take_the_issue(cx: &mut TestAppContext) {
    use gpui_component::WindowExt as _;

    let fake = creating_daemon(false);
    let (app, _dialog, window, _runtime) = on_branches(&fake, cx);
    let issue = crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0].clone();
    window.update(dialog::dismiss);
    window.run_until_parked();
    let row = format!("choose-repository-{}", project_id(1));
    let row: &'static str = Box::leak(row.into_boxed_str());

    let toasts =
        |window: &mut VisualTestContext| window.update(|window, cx| window.notifications(cx).len());
    let before = toasts(window);

    window.update(|window, cx| {
        crate::ui::integrations::trackers::choose_issue(&app, &issue, Some(&[]), window, cx);
    });
    window.run_until_parked();
    assert!(!window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(toasts(window), before + 1, "it says that none takes it");

    let takers = [project_id(1)];
    window.update(|window, cx| {
        crate::ui::integrations::trackers::choose_issue(&app, &issue, Some(&takers), window, cx);
    });
    crate::ui::chat::view::tests::settle(window, |cx| cx.debug_bounds(row).is_some());
}

/// Selects Kaneo on the Board, confirms its card, and creates through the issue picker.
#[gpui::test]
fn kaneo_board_facet_and_card_confirmation_create_the_selected_issue(cx: &mut TestAppContext) {
    use crate::model::trackers::{Filters, SourceFacet};

    let fake = creating_daemon(false);
    let (app, _dialog, window, _runtime) = on_branches(&fake, cx);
    let mut issue = crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0].clone();
    issue.takers = vec![project_id(1)];
    app.update(window, |app, cx| {
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: vec![issue.clone()],
                freshness: vec![],
            },
        );
        app.trackers.backlog.selected = Some(issue.key.clone());
        cx.notify();
    });
    window.update(dialog::dismiss);
    window.update(|window, cx| {
        let board = cx.new(|cx| crate::ui::board::BoardView::new(app.clone(), cx));
        board.update(cx, |board, cx| {
            board.set_issue_filters(Filters::default().with_source(SourceFacet::Kaneo), cx);
        });
        crate::ui::integrations::trackers::run(
            crate::command::integrations::IntegrationsCommand::CreateWorkspaceFromIssue,
            &app,
            window,
            cx,
        );
    });
    window.run_until_parked();
    window.simulate_keystrokes("enter");
    crate::ui::chat::view::tests::settle(window, |_| !fake.requests("create_workspace").is_empty());
    assert_eq!(
        fake.requests("create_workspace")[0]["source"]["kind"],
        "kaneo_issue"
    );
    assert_eq!(
        fake.requests("create_workspace")[0]["source"]["issue"],
        "issue-30"
    );
}

mod cloning;
mod elsewhere;
mod waiting;
