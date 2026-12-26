//! Tests of the parent module.

/// Returns the Secrets pane of a Project that has no Workspace, in a new
/// window of `cx`, after the fake daemon and the I/O runtime behind it,
/// which the caller keeps alive, and before the window's context.
fn open_pane(
    cx: &mut gpui::TestAppContext,
) -> (
    (
        crate::state::fake_daemon::FakeDaemon,
        tokio::runtime::Runtime,
    ),
    gpui::Entity<super::SecretsPane>,
    &mut gpui::VisualTestContext,
) {
    open_pane_on(|_| None, cx)
}

/// [`open_pane`] on a daemon that answers with `respond` first, and with done
/// where that has no answer.
fn open_pane_on(
    respond: impl Fn(&serde_json::Value) -> Option<serde_json::Value> + Send + Sync + 'static,
    cx: &mut gpui::TestAppContext,
) -> (
    (
        crate::state::fake_daemon::FakeDaemon,
        tokio::runtime::Runtime,
    ),
    gpui::Entity<super::SecretsPane>,
    &mut gpui::VisualTestContext,
) {
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
    use gpui::AppContext as _;
    use serde_json::json;
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(move |request| {
        if request["type"] == "subscribe_workspaces" {
            subscribed(
                &json!([crate::model::workspaces::testing::project(1, "repo")]),
                &json!([]),
            )
        } else {
            respond(request).unwrap_or_else(done)
        }
    });
    let runtime = crate::runtime::start().expect("runtime");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let app = cx.new(|cx| {
        crate::state::app::AppState::connect(
            &io,
            crate::state::app::tests::places(fake.socket()),
            cx,
        )
    });
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    cx.update(ensemblr_ui::theme::init);
    let mut pane = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let context = super::PaneContext {
            app: app.clone(),
            project: Some(crate::model::workspaces::testing::project_id(1)),
            scroll: gpui::ScrollHandle::new(),
            config: None,
        };
        let view = cx.new(|cx| super::SecretsPane::new(&context, window, cx));
        pane = Some(view.clone());
        gpui_component::Root::new(view, window, cx)
    });
    ((fake, runtime), pane.expect("pane"), window)
}

#[gpui::test]
fn add_keeps_a_secret_the_shown_scope_cannot_take(cx: &mut gpui::TestAppContext) {
    let (_daemon, pane, window) = open_pane(cx);
    let kept = window.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.state.update(cx, |state, cx| {
                state.set_scope(super::RowScope::Workspace, cx);
            });
            pane.name
                .update(cx, |field, cx| field.set_value("TOKEN", window, cx));
            pane.value
                .update(cx, |field, cx| field.set_value("hunter2", window, cx));
            pane.add_row(cx);
            (pane.name.read(cx).value(), pane.value.read(cx).value())
        })
    });
    assert_eq!(kept, ("TOKEN".into(), "hunter2".into()));
}

#[gpui::test]
fn a_secret_stays_typed_until_the_daemon_wrote_it(cx: &mut gpui::TestAppContext) {
    use crate::state::fake_daemon::wait_until;
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, Ordering};
    let refused = AtomicBool::new(false);
    let ((fake, _runtime), pane, window) = open_pane_on(
        move |request| {
            (request["integrations"] == "set_secret_row").then(|| {
                if refused.swap(true, Ordering::SeqCst) {
                    json!({"ok": {"type": "integrations", "integrations": "secret_rows", "rows": []}})
                } else {
                    json!({"err": {"code": "unsupported"}})
                }
            })
        },
        cx,
    );
    let sent = || {
        let requests = fake.requests("integrations").into_iter();
        requests
            .filter(|request| request["integrations"] == "set_secret_row")
            .count()
    };
    window.update(|window, cx| {
        pane.update(cx, |pane, cx| {
            pane.name
                .update(cx, |field, cx| field.set_value("TOKEN", window, cx));
            pane.value
                .update(cx, |field, cx| field.set_value("hunter2", window, cx));
        });
    });
    let add = |window: &mut gpui::VisualTestContext| {
        window.update(|_, cx| pane.update(cx, super::SecretsPane::add_row));
    };
    let typed = |cx: &gpui::TestAppContext| pane.read_with(cx, super::SecretsPane::typed);
    let kept = ("TOKEN".to_owned(), "hunter2".to_owned());

    add(window);
    wait_until(window, |cx| {
        sent() == 1 && pane.read_with(cx, |pane, cx| pane.state.read(cx).failure.is_some())
    });
    assert_eq!(typed(window), kept, "refused");

    add(window);
    wait_until(window, |cx| typed(cx) != kept);
    assert_eq!(typed(window), (String::new(), String::new()));
    assert_eq!(sent(), 2);
}

#[gpui::test]
fn save_link_needs_a_workspace_to_write_to(cx: &mut gpui::TestAppContext) {
    use ensemblr_client::integrations::{
        InfisicalAccountInfo, InfisicalEnvironment, InfisicalProject,
    };
    let (_daemon, pane, window) = open_pane(cx);
    let account =
        ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(5));
    let can_save = window.update(|_, cx| {
        pane.update(cx, |pane, cx| {
            pane.state.update(cx, |state, _| {
                state.accounts = vec![InfisicalAccountInfo {
                    id: account,
                    label: "Production".to_owned(),
                    site_url: "https://app.infisical.com".to_owned(),
                    client_id: "identity".to_owned(),
                    checked_at: None,
                    problem: None,
                }];
                state.projects = vec![InfisicalProject {
                    account,
                    id: "project-web".to_owned(),
                    name: "Web".to_owned(),
                    environments: vec![InfisicalEnvironment {
                        slug: "prod".to_owned(),
                        name: "Production".to_owned(),
                    }],
                }];
            });
            (pane.project, pane.environment) = (Some(0), Some(0));
            let without = pane.can_save(cx);
            pane.state.update(cx, |state, _| {
                state.workspace = Some(crate::model::workspaces::testing::workspace_id(2));
            });
            (without, pane.can_save(cx))
        })
    });
    assert_eq!(can_save, (false, true));
}

#[gpui::test]
fn overwriting_a_fleet_secret_requires_the_guarded_button(cx: &mut gpui::TestAppContext) {
    use crate::state::fake_daemon::wait_until;
    let ((fake, _runtime), pane, window) = open_pane(cx);
    for explicit in [false, true] {
        window.update(|window, cx| {
            super::confirm_share(pane.downgrade(), "TOKEN".into(), window, cx);
        });
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
        if explicit {
            window.simulate_keystrokes("tab");
        }
        let keystroke = gpui::Keystroke::parse("enter").expect("Enter");
        window.simulate_event(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        window.simulate_event(gpui::KeyUpEvent { keystroke });
        window.run_until_parked();
        if explicit {
            wait_until(window, |_| {
                fake.requests("integrations")
                    .iter()
                    .any(|r| r["integrations"] == "share_secret_row")
            });
        } else {
            assert!(
                !fake
                    .requests("integrations")
                    .iter()
                    .any(|r| r["integrations"] == "share_secret_row")
            );
            assert!(!window.update(gpui_component::WindowExt::has_active_dialog));
        }
    }
}

#[test]
fn a_row_with_nothing_to_share_with_shows_no_switch() {
    assert_eq!(super::only_here_switch(super::SecretRowReach::Alone), None);
}

#[test]
fn sharing_a_marked_row_asks_when_the_fleet_has_that_name() {
    let asks = |covers_shared| {
        super::only_here_switch(super::SecretRowReach::OnlyHere { covers_shared })
            .map(|switch| (switch.on, switch.asks))
    };
    assert_eq!(asks(true), Some((true, true)));
    assert_eq!(asks(false), Some((true, false)));
}

use super::untouched;

#[test]
fn a_path_field_is_untouched_only_as_the_pane_filled_it() {
    assert!(untouched("", None), "blank before the answer");
    assert!(!untouched("/payments", None), "typed before the answer");
    assert!(untouched("/payments", Some("/payments")));
    assert!(!untouched("/support", Some("/payments")));
}
