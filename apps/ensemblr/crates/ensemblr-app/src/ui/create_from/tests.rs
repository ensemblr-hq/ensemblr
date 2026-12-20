//! Create from…'s layout in the dialog: the search field's ring shows
//! whole, and the list shows whole rows on its inset, at the smallest
//! window and a common one.

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::integrations::TrackersEvent;
use ensemblr_ui::dialog::{BODY_FOOT, BODY_TOP, LIST_INSET, RING_ROOM};
use gpui::{AppContext as _, Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

use super::{LIST, ROW, SEARCH, VISIBLE};
use crate::model::create_from::{LinearProject, Tab};
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};

/// Opens Create from… on Issues with a long Backlog in a `wide` by `high`
/// window in `cx`. Returns the painted window and dialog after two frames
/// so the tests can inspect layout or drive interaction.
fn issues_open(
    cx: &mut TestAppContext,
    wide: f32,
    high: f32,
) -> (&mut VisualTestContext, gpui::Entity<super::CreateFrom>) {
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

#[gpui::test]
fn the_search_fields_ring_lies_inside_the_dialogs_clip(cx: &mut TestAppContext) {
    for (wide, high) in WINDOWS {
        let (window, _) = issues_open(cx, wide, high);
        let field = bounds(window, SEARCH);
        let ring = field.dilate(px(RING_ROOM));
        let body_top = bounds(window, BODY_TOP).top();
        let surface = bounds(window, "dialog-0");
        assert!(
            ring.top() >= body_top,
            "the ring's top {:?} is above the body's clip {body_top:?} at {wide}x{high}",
            ring.top(),
        );
        assert!(ring.left() > surface.left() && ring.right() < surface.right());
        assert_eq!(
            field.top() - surface.top(),
            px(1. + ensemblr_ui::dialog::PADDING)
        );
    }
}

#[gpui::test]
fn the_issue_list_shows_whole_rows_on_its_inset(cx: &mut TestAppContext) {
    for (wide, high) in WINDOWS {
        let (window, _) = issues_open(cx, wide, high);
        let frame = bounds(window, LIST);
        let first = bounds(window, "create-from-row-0");
        let last = bounds(window, LAST_ROW);
        let foot = bounds(window, BODY_FOOT);
        let surface = bounds(window, "dialog-0");
        assert_eq!(
            first.top() - frame.top(),
            px(LIST_INSET),
            "at {wide}x{high}"
        );
        assert_eq!(first.size.height, px(ROW));
        assert_eq!(last.bottom() - first.top(), px(ROW * 7.));
        assert_eq!(foot.bottom() - last.bottom(), px(LIST_INSET));
        assert!(foot.bottom() <= surface.bottom(), "at {wide}x{high}");
    }
}

/// A daemon with Project 1, no Workspaces and the branch `feature/x`: it
/// makes each Workspace under the id asked for, unless `refuse`.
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
        Some("integrations") if request["integrations"] == "resolve_kaneo_link" => {
            json!({"ok":{"type":"integrations","integrations":"kaneo_issue_resolved","issue":"issue-30"}})
        }
        Some("create_workspace") if refuse => json!({"err": {"code": "unsupported"}}),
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
    gpui::Entity<AppState>,
    gpui::Entity<super::CreateFrom>,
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
    let dir = std::env::temp_dir().join("ensemblr-app-test-create-from");
    let places = ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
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
    let picked = window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.act(
                &super::RowKey::Source("branch-feature/x".into()),
                false,
                window,
                cx,
            );
            let (key, picked) = dialog.creating.clone().expect("the row is creating");
            assert_eq!(key, super::RowKey::Source("branch-feature/x".into()));
            dialog.act(
                &super::RowKey::Source("branch-feature/x".into()),
                false,
                window,
                cx,
            );
            picked
        })
    });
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
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.act(
                &super::RowKey::Source("branch-feature/x".into()),
                true,
                window,
                cx,
            );
        });
    });
    crate::ui::chat::view::tests::settle(window, |_| fake.requests("create_workspace").len() == 1);
    assert_eq!(
        fake.requests("create_workspace")[0]["source"],
        serde_json::json!({"kind": "branch", "name": "feature/x", "duplicate": true})
    );
}

#[gpui::test]
fn a_refused_create_says_why_on_its_row_and_tries_again(cx: &mut TestAppContext) {
    let fake = creating_daemon(true);
    let (_app, dialog, window, _runtime) = on_branches(&fake, cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.act(
                &super::RowKey::Source("branch-feature/x".into()),
                false,
                window,
                cx,
            );
        });
    });
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| dialog.read(cx).failed.is_some())
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.debug_bounds("create-from-failed-0").is_some());
    let failed = window.update(|_, cx| dialog.read(cx).creating.is_none());
    assert!(failed, "the row takes a press again");
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.act(
                &super::RowKey::Source("branch-feature/x".into()),
                false,
                window,
                cx,
            );
        });
    });
    crate::ui::chat::view::tests::settle(window, |_| fake.requests("create_workspace").len() == 2);
}

#[gpui::test]
fn closing_create_from_remembers_the_issues_tab(cx: &mut TestAppContext) {
    use gpui_component::WindowExt as _;

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|window, cx| {
        let app = dialog.read(cx).app.clone();
        window.close_dialog(cx);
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
        let key = super::RowKey::Issue(first.key.clone());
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
            assert_eq!(dialog.selected_key(), Some(&key));
            assert_eq!(dialog.failed.as_ref().map(|(key, _)| key), Some(&key));
        });

        reload(vec![second.clone()], cx);
        dialog.update(cx, |dialog, cx| {
            dialog.refilter(false, cx);
            assert_eq!(
                dialog.selected_key(),
                Some(&super::RowKey::Issue(second.key.clone())),
                "the vanished row's selection moves to the first row"
            );
        });
    });
}

#[gpui::test]
fn the_organization_and_project_filters_scope_the_rows_and_survive_reopening(
    cx: &mut TestAppContext,
) {
    use gpui_component::WindowExt as _;

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|window, cx| {
        let app = dialog.read(cx).app.clone();
        let organization = ensemblr_core::integrations::LinearOrganizationId::new("org-acme");
        dialog.update(cx, |dialog, cx| {
            dialog.filter(
                super::filters::IssueFilter::Organization(Some(organization)),
                cx,
            );
            dialog.filter(
                super::filters::IssueFilter::Project(Some(linear_project("org-acme", "Helix"))),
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

        window.close_dialog(cx);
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
            app.create_from.linear_project = Some(linear_project("org-acme", "Elsewhere"));
        });
        dialog.update(cx, |dialog, cx| {
            dialog.refilter(false, cx);
            assert_eq!(dialog.linear_project(cx), None);
            assert_eq!(
                dialog.app.read(cx).create_from.linear_project,
                None,
                "the refreshed choices don't hold it, so it is forgotten"
            );
            assert_eq!(dialog.rows.len(), 15);

            let orbit = ensemblr_core::integrations::LinearOrganizationId::new("org-orbit");
            dialog.filter(super::filters::IssueFilter::Organization(Some(orbit)), cx);
            dialog.filter(
                super::filters::IssueFilter::Project(Some(linear_project("org-orbit", "CVRD"))),
                cx,
            );
            assert_eq!(dialog.linear_project(cx), None, "CVRD has no Orbit issue");
            assert_eq!(dialog.rows.len(), 1);
        });
    });
}

/// The Linear project `name` of `organization`.
fn linear_project(organization: &str, name: &str) -> LinearProject {
    LinearProject {
        organization: ensemblr_core::integrations::LinearOrganizationId::new(organization),
        name: name.to_owned(),
    }
}

#[gpui::test]
fn the_project_menu_keys_projects_by_organization_and_follows_the_chosen_one(
    cx: &mut TestAppContext,
) {
    use super::filters::IssueFilter;
    use ensemblr_core::integrations::LinearOrganizationId;

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            let helix = |dialog: &super::CreateFrom, cx: &gpui::App| {
                dialog
                    .linear_project_choices(cx)
                    .into_iter()
                    .filter(|(project, _)| project.name == "Helix")
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                helix(dialog, cx),
                [
                    (
                        linear_project("org-acme", "Helix"),
                        "Acme · Helix".to_owned()
                    ),
                    (
                        linear_project("org-orbit", "Helix"),
                        "Orbit · Helix".to_owned()
                    ),
                ],
                "two organizations' Helix stay two choices, each with its organization"
            );

            dialog.filter(
                IssueFilter::Organization(Some(LinearOrganizationId::new("org-orbit"))),
                cx,
            );
            let choices = dialog.linear_project_choices(cx);
            assert_eq!(
                choices,
                [(linear_project("org-orbit", "Helix"), "Helix".to_owned())]
            );

            dialog.filter(
                IssueFilter::Project(Some(linear_project("org-orbit", "Helix"))),
                cx,
            );
            assert_eq!(dialog.rows.len(), 1);

            dialog.filter(
                IssueFilter::Organization(Some(LinearOrganizationId::new("org-acme"))),
                cx,
            );
            assert!(
                dialog.app.read(cx).create_from.linear_project.is_none(),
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
        super::RowKey::Issue(TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-acme"),
            issue: LinearIssueId::new(format!("issue-{number}")),
        })
    };
    let (window, dialog) = issues_open(cx, 960., 600.);
    let first = window.update(|_, cx| dialog.read(cx).selected_key().cloned());
    let typed = if first == Some(key(205)) { 206 } else { 205 };
    window.simulate_input(&format!("AA-{typed}"));
    window.run_until_parked();
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        assert_eq!(dialog.rows.len(), 1);
        assert_eq!(dialog.rows[0].key, key(typed));
        assert_eq!(dialog.selected_key(), Some(&key(typed)));
    });
}

#[gpui::test]
fn a_filter_that_hides_every_issue_is_named_while_the_search_is_empty(cx: &mut TestAppContext) {
    use super::filters::IssueFilter;
    use ensemblr_core::integrations::LinearOrganizationId;

    let (window, dialog) = issues_open(cx, 960., 600.);
    window.update(|_, cx| {
        let app = dialog.read(cx).app.clone();
        app.update(cx, |app, _| {
            crate::state::trackers::receive(
                &mut app.trackers.backlog,
                TrackersEvent::Resubscribed {
                    issues: super::testing::long_backlog(),
                    freshness: Vec::new(),
                },
            );
        });
        dialog.update(cx, |dialog, cx| {
            dialog.filter(
                IssueFilter::Organization(Some(LinearOrganizationId::new("org-orbit"))),
                cx,
            );
            assert!(dialog.rows.is_empty());
            assert_eq!(
                dialog.status(cx),
                crate::strings::create_from::NOTHING_FILTERED.get()
            );

            "AA".clone_into(&mut dialog.text);
            assert_eq!(
                dialog.status(cx),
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
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (vec![], vec![]), 0, window, cx);
            let key = dialog.rows[0].key.clone();
            dialog.act(&key, false, window, cx);
        });
    });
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
    window.update(gpui_component::WindowExt::close_dialog);
    window.run_until_parked();
    window.update(|window, cx| {
        crate::ui::integrations::trackers::choose_issue(&app, &issue, window, cx);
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

/// Selects Kaneo on the Board, confirms its card, and creates through the issue picker.
#[gpui::test]
fn kaneo_board_facet_and_card_confirmation_create_the_selected_issue(cx: &mut TestAppContext) {
    use crate::model::trackers::{Filters, SourceFacet};
    use gpui_component::WindowExt as _;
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
    window.update(|window, cx| {
        window.close_dialog(cx);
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
