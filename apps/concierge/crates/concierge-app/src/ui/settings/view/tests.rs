//! Settings' keyboard: Esc goes back to what was open, unless the shortcut
//! recorder is waiting for a key.

use ensemblr_ui::test_support::draw;
use std::path::PathBuf;

use concierge_client::{
    ClaudeCheck, ClaudeStatus, Diagnostics, Fixes, LogSink, Support, TaskListEvent,
};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use tokio::runtime::Runtime;

use super::SettingsView;
use crate::model::selection::SettingsSection;
use crate::model::shortcuts::Command;
use crate::runtime::{self, Io};
use crate::state::app::tests::{untitled_task as task, untitled_task_id as task_id};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::FakeDaemon;
use crate::state::shortcuts;
use crate::ui::main_window::key_binding;

/// Settings open on `section` in a window of its own, connected to `fake`
/// through `cx`: its app, its view, the window and the runtime. The caller
/// waits for what its section reads.
pub(crate) fn open_connected<'a>(
    fake: &FakeDaemon,
    section: SettingsSection,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<SettingsView>,
    &'a mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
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
        app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        app.open_settings(cx);
        app.show_settings_section(section, cx);
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let settings = cx.new(|cx| SettingsView::new(app.clone(), cx));
        view = Some(settings.clone());
        gpui::base::Root::new(settings, window, cx)
    });
    draw(cx);
    (app, view.unwrap(), cx, runtime)
}

/// Settings open over the Task, in a window of its own, with the keyboard.
fn settings(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<SettingsView>,
    &mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
    cx.update(|cx| shortcuts::start(None, key_binding, cx));
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Event(TaskListEvent::Resubscribed(vec![task()])),
            cx,
        );
        app.select(Some(task_id()), cx);
        app.open_settings(cx);
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let settings = cx.new(|cx| SettingsView::new(app.clone(), cx));
        view = Some(settings.clone());
        gpui::base::Root::new(settings, window, cx)
    });
    let view = view.unwrap();
    draw(cx);
    cx.update(|window, cx| view.update(cx, |view, cx| view.focus(window, cx)));
    draw(cx);
    (app, view, cx, runtime)
}

/// Shows `section`, as a click in the list would, and draws it.
fn show(app: &Entity<AppState>, section: SettingsSection, cx: &mut VisualTestContext) {
    app.update(cx, |app, cx| app.show_settings_section(section, cx));
    draw(cx);
}

#[gpui::test]
fn settings_opens_on_general(cx: &mut TestAppContext) {
    let (app, view, cx, _runtime) = settings(cx);

    app.read_with(cx, |app, _| {
        assert_eq!(app.settings_section(), SettingsSection::General);
    });
    view.read_with(cx, |view, _| assert!(view.general.is_some()));
}

#[gpui::test]
fn escape_cancels_the_recorder_before_it_leaves_settings(cx: &mut TestAppContext) {
    let (app, view, cx, _runtime) = settings(cx);
    show(&app, SettingsSection::Hotkeys, cx);
    let pane = view.read_with(cx, |view, _| view.hotkeys.clone().unwrap());
    cx.update(|window, cx| {
        pane.update(cx, |pane, cx| pane.record(Command::NextTask, window, cx));
    });
    draw(cx);

    cx.simulate_keystrokes("escape");
    pane.read_with(cx, |pane, _| assert_eq!(pane.recording(), None));
    app.read_with(cx, |app, _| assert!(app.settings_open()));

    cx.simulate_keystrokes("escape");
    app.read_with(cx, |app, _| assert!(!app.settings_open()));
}

#[gpui::test]
fn each_section_builds_its_pane_once(cx: &mut TestAppContext) {
    let (app, view, cx, _runtime) = settings(cx);

    for section in [
        SettingsSection::Defaults,
        SettingsSection::Diagnostics,
        SettingsSection::Storage,
        SettingsSection::Defaults,
    ] {
        app.update(cx, |app, cx| app.show_settings_section(section, cx));
        draw(cx);
    }

    view.read_with(cx, |view, _| {
        assert!(view.defaults_model().is_some());
        assert!(view.diagnostics_model().is_some());
        assert!(view.storage_model().is_some());
    });
    let first = view.read_with(cx, |view, _| view.defaults_model().cloned().unwrap());
    app.update(cx, |app, cx| {
        app.show_settings_section(SettingsSection::About, cx);
    });
    draw(cx);
    app.update(cx, |app, cx| {
        app.show_settings_section(SettingsSection::Defaults, cx);
    });
    draw(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.defaults_model(), Some(&first));
    });
}

#[gpui::test]
fn the_recorder_stops_when_settings_shows_another_section_or_closes(cx: &mut TestAppContext) {
    let (app, view, cx, _runtime) = settings(cx);
    show(&app, SettingsSection::Hotkeys, cx);
    let pane = view.read_with(cx, |view, _| view.hotkeys_pane().cloned().unwrap());
    let record = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| pane.record(Command::NextTask, window, cx));
        });
        draw(cx);
    };
    let recording = |cx: &mut VisualTestContext| pane.read_with(cx, |pane, _| pane.recording());

    record(cx);
    app.update(cx, |app, cx| {
        app.show_settings_section(SettingsSection::Defaults, cx);
    });
    draw(cx);
    assert_eq!(recording(cx), None);

    app.update(cx, |app, cx| {
        app.show_settings_section(SettingsSection::Hotkeys, cx);
    });
    draw(cx);
    record(cx);
    view.update(cx, SettingsView::close);
    assert_eq!(recording(cx), None);
    app.read_with(cx, |app, _| assert!(!app.settings_open()));
}

#[gpui::test]
fn defaults_reads_the_sandbox_status_even_before_diagnostics(cx: &mut TestAppContext) {
    let (app, view, cx, _runtime) = settings(cx);

    show(&app, SettingsSection::Defaults, cx);
    let (defaults, diagnostics) = view.read_with(cx, |view, _| {
        (
            view.defaults_model().cloned().unwrap(),
            view.diagnostics_model().cloned().unwrap(),
        )
    });

    diagnostics.update(cx, |model, cx| model.loaded(unsandboxed(), cx));
    cx.run_until_parked();

    defaults.read_with(cx, |model, _| {
        assert_eq!(model.no_sandbox(), Some("bubblewrap is missing"));
    });
}

/// Diagnostics from a machine that can't sandbox a Task.
fn unsandboxed() -> Diagnostics {
    Diagnostics {
        version: "0.1.0".to_owned(),
        pid: 1,
        started: 0,
        socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
        log: LogSink::Journal {
            identifier: "concierge-daemon".to_owned(),
        },
        claude: ClaudeCheck {
            status: ClaudeStatus::Ready,
            program: None,
            version: None,
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: None,
            sign_in: None,
            fixes: Fixes::default(),
            restarting: false,
        },
        harnesses: Vec::new(),
        path: None,
        sandbox: Support::Unavailable {
            reason: "bubblewrap is missing".to_owned(),
        },
        grants: Vec::new(),
        storage: Vec::new(),
    }
}
