//! The connect form against the daemon wire and a later account update.
use super::*;
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use ensemblr_client::integrations::{IntegrationsInfo, KaneoAccountState, KeyringState};
use ensemblr_core::integrations::{IssueCapabilities, KaneoAccountId, Person};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::json;

/// Returns public fixture account data in `state`; no credential is retained.
fn account(state: KaneoAccountState) -> KaneoAccountInfo {
    KaneoAccountInfo {
        id: KaneoAccountId::from_uuid(uuid::Uuid::from_u128(30)),
        address: "https://cloud.kaneo.app".into(),
        api_address: "https://cloud.kaneo.app/api".into(),
        user: Person {
            id: "u30".into(),
            name: "Alex".into(),
        },
        organizations: vec![],
        state,
        expires_at: None,
        capabilities: IssueCapabilities::default(),
    }
}

/// Returns an empty public integrations feed for the connect test.
fn info() -> IntegrationsInfo {
    IntegrationsInfo {
        kaneo: vec![],
        linear: vec![],
        infisical: vec![],
        keyring: KeyringState::Memory,
        linear_client_id: true,
    }
}

/// Creates retained fields for `app` in `cx`; returns a form that the test submits.
fn form(app: Entity<AppState>, cx: &mut VisualTestContext) -> Entity<Connect> {
    cx.update(|window, cx| cx.new(|cx| Connect::new(app, None, window, cx)))
}

/// Verifies key connect then feed reconnect required.
/// Test context inputs drive the view; returns nothing.
#[gpui::test]
fn key_connect_then_feed_reconnect_required(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(|request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("integrations"), Some("subscribe")) => {
                json!({"ok":{"type":"integrations","integrations":"info","info":info()}})
            }
            (Some("integrations"), Some("kaneo_connect")) => {
                json!({"ok":{"type":"integrations","integrations":"kaneo_signed_in","account":account(KaneoAccountState::Connected)}})
            }
            _ => done(),
        }
    });
    let runtime = runtime::start().expect("runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.issues().info.is_some())
    });
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let window = crate::ui::cutover::tests::open_window(app.clone(), cx);
    let form = form(app.clone(), window);
    form.update_in(window, |form, window, cx| {
        form.key
            .update(cx, |input, cx| input.set_value("fake-test-key", window, cx));
        form.submit(false, window, cx);
    });
    crate::ui::cutover::tests::settle(window, |cx| {
        app.read_with(cx, |app, _| {
            app.issues()
                .info
                .as_ref()
                .is_some_and(|info| info.kaneo.len() == 1)
        })
    });
    assert_eq!(
        app.read_with(window, |app, _| super::super::state(
            &app.issues().info.as_ref().expect("feed").kaneo[0]
        )),
        words::CONNECTED.get()
    );
    let changed = IntegrationsInfo {
        kaneo: vec![account(KaneoAccountState::ReconnectRequired)],
        ..info()
    };
    fake.integrations_changed(&serde_json::to_value(changed).expect("public info serializes"));
    crate::ui::cutover::tests::settle(window, |cx| {
        app.read_with(cx, |app, _| {
            app.issues().info.as_ref().is_some_and(|info| {
                info.kaneo
                    .first()
                    .is_some_and(|a| a.state == KaneoAccountState::ReconnectRequired)
            })
        })
    });
    assert_eq!(
        app.read_with(window, |app, _| super::super::state(
            &app.issues().info.as_ref().expect("feed").kaneo[0]
        )),
        words::RECONNECT_REQUIRED.get()
    );
    form.update(window, |form, cx| {
        form.attempt = Some(ensemblr_core::integrations::SignInId::from_uuid(
            uuid::Uuid::from_u128(31),
        ));
        form.cancel(cx);
    });
    crate::ui::cutover::tests::settle(window, |_| {
        fake.requests("integrations")
            .iter()
            .any(|request| request["integrations"] == "cancel_kaneo_sign_in")
    });
}
