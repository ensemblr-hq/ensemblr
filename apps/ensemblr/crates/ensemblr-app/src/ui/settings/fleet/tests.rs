use std::sync::atomic::{AtomicU32, Ordering};

use ensemblr_client::{FleetList, FleetMember, FleetView, ListenSetting};
use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, Focusable, ScrollHandle, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::FleetSection;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, gate, subscribed, wait_until};

/// The Fleet section over an app connected to `fake`, its files in a
/// temporary folder named `name`, with the app and the runtime its client
/// runs on.
fn section_on<'a>(
    fake: &FakeDaemon,
    name: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<FleetSection>,
    Entity<AppState>,
    tokio::runtime::Runtime,
    &'a mut VisualTestContext,
) {
    let dir = std::env::temp_dir().join(name);
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    cx.update(ensemblr_ui::theme::init);
    app.update(cx, AppState::refresh_fleet);
    let shown = app.clone();
    let (section, cx) =
        cx.add_window_view(|window, cx| FleetSection::new(shown, ScrollHandle::new(), window, cx));
    (section, app, runtime, cx)
}

/// The answer to a Fleet request: this Machine, joined, set to listen on
/// every address at `port`.
fn joined_on(port: u16) -> Value {
    let me = FleetMember {
        key: MachineKey([1; 32]),
        environment: EnvironmentId::from_uuid(uuid::Uuid::from_u128(1)),
        name: "mac".to_owned(),
        added_by: MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port,
    };
    let view = FleetView {
        me: Some(me),
        list: FleetList::default(),
        listening: Vec::new(),
        setting: ListenSetting {
            port: Some(port),
            ..ListenSetting::default()
        },
        listen_problem: None,
    };
    let mut answer = serde_json::to_value(view).expect("it serialises");
    answer["type"] = json!("fleet");
    answer["answer"] = json!("view");
    json!({"ok": answer})
}

/// Focuses `field`, which leaves whichever had the focus: an active
/// window tells the fields as it draws.
fn focus<T: Focusable>(field: &Entity<T>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.activate_window();
        field.read(cx).focus_handle(cx).focus(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_port_typed_while_the_last_save_is_in_flight_stays(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let writes = AtomicU32::new(0);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("fleet") if request["op"] == "set_listen" => {
            if writes.fetch_add(1, Ordering::SeqCst) == 0 {
                hold();
            }
            let port = request["setting"]["port"].as_u64().expect("a port");
            joined_on(u16::try_from(port).expect("a port"))
        }
        Some("fleet") => joined_on(4000),
        _ => done(),
    });
    let (section, app, _runtime, cx) = section_on(&fake, "ensemblr-app-test-fleet-port", cx);
    let shows = |cx: &mut TestAppContext, port: u16| {
        app.read_with(cx, |app, _| {
            let fleet = app.fleet();
            fleet.busy.is_none()
                && fleet.view.as_ref().and_then(|view| view.setting.port) == Some(port)
        })
    };
    wait_until(cx, |cx| shows(cx, 4000));
    let (port, other) = section.update(cx, |section, cx| {
        section.reach_open = true;
        cx.notify();
        (section.port.clone(), section.hostname.clone())
    });
    let saved = || {
        let sent = fake.requests("fleet");
        sent.iter()
            .filter(|sent| sent["op"] == "set_listen")
            .count()
    };

    focus(&port, cx);
    cx.simulate_keystrokes("end backspace");
    cx.simulate_input("1");
    cx.simulate_keystrokes("enter");
    wait_until(cx, |_| saved() == 1);
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("2");
    focus(&other, cx);
    release.send(()).expect("the daemon holds the save");
    wait_until(cx, |cx| shows(cx, 4001));
    cx.run_until_parked();
    port.read_with(cx, |port, _| assert_eq!(port.value(), "4002"));

    focus(&port, cx);
    cx.simulate_keystrokes("enter");
    wait_until(cx, |cx| shows(cx, 4002));
    assert_eq!(saved(), 2);
    focus(&other, cx);
    app.update(cx, AppState::refresh_fleet);
    wait_until(cx, |cx| shows(cx, 4000));
    cx.run_until_parked();
    port.read_with(cx, |port, _| assert_eq!(port.value(), "4000"));
}

#[gpui::test]
fn a_refused_add_keeps_the_typed_hostname(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("fleet") => json!({"err": {"code": "unsupported"}}),
        _ => done(),
    });
    let (section, app, _runtime, cx) = section_on(&fake, "ensemblr-app-test-fleet-hostname", cx);

    section.update_in(cx, |section, window, cx| {
        section.hostname.update(cx, |input, cx| {
            input.set_value("box.example.com", window, cx);
        });
        section.add_hostname(window, cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.fleet().notice.is_some())
    });
    cx.run_until_parked();

    section.read_with(cx, |section, cx| {
        assert_eq!(section.hostname.read(cx).value(), "box.example.com");
    });
}
