//! Settings over the window (phase 15 §5 C10): Escape closes a popover
//! inside it first, then leaves it; the title band stays over it.

use ensemblr_ui::theme::{self, Look};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

use std::sync::{Arc, Mutex};

use ensemblr_client::integrations::{IssueLinksInfo, LinkReach, LinkSource};
use ensemblr_client::settings::RepoFile;
use ensemblr_client::{Client, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_core::integrations::LinkKind;
use serde_json::json;

use crate::model::environment::Reach;
use crate::model::onboarding::testing::snapshot;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::project_id;
use crate::model::{Connection, View};
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::state::app::Feed;
use crate::state::environments::{EnvironmentConn, Slot};
use crate::state::fake_daemon::{FakeDaemon, overview, wait_until_window};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;
use crate::ui::settings::header::{ElsewhereFixture, StartEditing};
use crate::ui::snapshots::issue_links::{row, tracker};

/// The Main window on Settings → General, offline, its keys bound.
fn settings(cx: &mut TestAppContext) -> (Entity<AppState>, &mut VisualTestContext) {
    settings_over(AppState::offline(), cx)
}

/// Another Environment's id.
fn studio_id() -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(2))
}

/// The app with a second Environment, `studio`, answering.
fn with_studio() -> AppState {
    let mut studio = EnvironmentConn::saved(
        studio_id(),
        "studio".to_owned(),
        Reach::Ssh(
            ensemblr_client::SshTarget {
                host: "studio.local".to_owned(),
                user: None,
                port: None,
                identity: None,
            },
            None,
        ),
    );
    studio.connection = Connection::Ready;
    AppState::offline().with_environments(None, vec![studio])
}

/// [`settings`] over `app`.
fn settings_over(
    app: AppState,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, &mut VisualTestContext) {
    cx.update(|cx| {
        theme::init_with(Look::Ensemblr, cx);
        crate::command::keys::bind(cx);
    });
    let app = cx.new(|_| app);
    cx.update(|cx| Prefs::offline(&app, cx));
    let config = cx.read(|cx| Prefs::get(cx).map(|prefs| prefs.config.clone()));
    if let Some(config) = config {
        config.update(cx, |config, cx| {
            config.receive(snapshot(Some("2026-10-01T09:00:00Z")), cx);
        });
    }
    let chrome = crate::ui::testing::linux();
    let layout = cx.new(|_| Layout::in_memory());
    let shown = app.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let main = cx.new(|cx| MainWindow::new(shown, layout, chrome, window, cx));
        gpui::base::Root::new(main, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::General)), cx);
    });
    cx.run_until_parked();
    (app, cx)
}

#[gpui::test]
fn the_title_band_stays_over_settings(cx: &mut TestAppContext) {
    let (_, cx) = settings(cx);

    assert!(cx.debug_bounds("title-first").is_some(), "the band shows");
    assert!(
        cx.debug_bounds("settings-unparseable").is_none(),
        "a file that parses has no block error"
    );
}

#[gpui::test]
fn the_app_mark_stays_over_welcome_onboarding_and_settings(cx: &mut TestAppContext) {
    let (app, cx) = settings(cx);
    for view in [
        View::Workspace,
        View::Onboarding,
        View::Settings(Route::default()),
    ] {
        app.update(cx, |app, cx| app.show(view, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("title-app-mark").is_some(), "{view:?}");
    }
}

#[gpui::test]
fn about_opens_settings_without_a_dialog_and_copies_version_info(cx: &mut TestAppContext) {
    let (app, cx) = settings(cx);
    cx.update(|_, cx| crate::command::settings::app_actions(&app, cx));
    cx.update(|window, cx| window.dispatch_action(Box::new(crate::command::About), cx));
    cx.run_until_parked();

    let view = app.read_with(cx, |app, _| app.view());
    assert!(matches!(view, View::Settings(route) if route.pane == Pane::About));
    cx.update(|window, cx| assert!(!gpui_component::WindowExt::has_active_dialog(window, cx)));
    let copy = cx
        .debug_bounds("about-copy-version")
        .expect("About has Copy version info");
    cx.simulate_click(copy.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    let copied = cx.update(|_, cx| {
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap()
    });
    assert!(copied.contains(env!("CARGO_PKG_VERSION")));
    assert!(copied.contains(crate::app::window::APP_ID));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}

#[gpui::test]
fn escape_leaves_settings_after_closing_a_popover_first(cx: &mut TestAppContext) {
    let (app, cx) = settings(cx);
    let picker = cx
        .debug_bounds("control-app.general.sendShortcut")
        .expect("General shows the Send with picker");
    cx.simulate_click(picker.center(), gpui::Modifiers::none());
    cx.run_until_parked();

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        matches!(app.read_with(cx, |app, _| app.view()), View::Settings(_)),
        "the first Escape closes the picker's menu only"
    );

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}

#[gpui::test]
fn one_environment_shows_no_picker_beside_the_title(cx: &mut TestAppContext) {
    let (_, cx) = settings(cx);

    assert!(cx.debug_bounds("environment-settings-switcher").is_none());
}

#[gpui::test]
fn the_picker_sits_beside_the_title_of_a_pane_with_an_environments_settings(
    cx: &mut TestAppContext,
) {
    let (app, cx) = settings_over(with_studio(), cx);
    assert!(
        cx.debug_bounds("environment-settings-switcher").is_some(),
        "General"
    );

    for pane in [Pane::Appearance, Pane::Shortcuts, Pane::Environments] {
        app.update(cx, |app, cx| app.show(View::Settings(Route::to(pane)), cx));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("environment-settings-switcher").is_none(),
            "{pane:?} is this app's"
        );
    }
}

/// [`settings_over`] two Environments that share a repository, on the
/// Scripts pane of this computer's Project `project`.
fn on_repository(
    project: u128,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, &mut VisualTestContext) {
    let (app, cx) = settings_over(AppState::two_environments(), cx);
    let route = Route {
        pane: Pane::RepoScripts,
        project: Some(project_id(project)),
        env: None,
    };
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
    cx.run_until_parked();
    (app, cx)
}

#[gpui::test]
fn a_repository_pane_names_the_computer_only_when_several_have_it(cx: &mut TestAppContext) {
    let (app, cx) = on_repository(1, cx);
    assert!(
        cx.debug_bounds("settings-repository-environment").is_some(),
        "both computers hold it"
    );

    let route = Route {
        pane: Pane::RepoScripts,
        project: Some(project_id(102)),
        env: None,
    };
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
    cx.run_until_parked();

    assert!(cx.debug_bounds("settings-repository-environment").is_none());

    app.update(cx, |app, cx| {
        app.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        cx.notify();
    });
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("settings-repository-environment").is_none(),
        "the pane fell back to another repository, which no computer picker names"
    );
}

#[gpui::test]
fn the_computer_picker_names_the_standing_in_computer_when_the_picked_one_drops_out(
    cx: &mut TestAppContext,
) {
    let (app, cx) = on_repository(101, cx);
    assert!(cx.debug_bounds("settings-repository-environment").is_some());

    app.update(cx, |app, cx| {
        app.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        cx.notify();
    });
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("settings-repository-environment").is_some(),
        "the one computer left is named, as the picked one isn't"
    );
}

#[gpui::test]
fn picking_a_computer_shows_its_copy(cx: &mut TestAppContext) {
    let (app, cx) = on_repository(1, cx);
    let button = cx
        .debug_bounds("settings-repository-environment")
        .expect("the computer picker shows");
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();

    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();

    assert_eq!(
        app.read_with(cx, |app, _| app.view()),
        View::Settings(Route {
            pane: Pane::RepoScripts,
            project: Some(project_id(101)),
            env: None,
        })
    );
}

#[gpui::test]
fn another_environments_pane_waits_for_its_config_then_shows(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(StartEditing(studio_id())));
    let (_, cx) = settings_over(with_studio(), cx);
    assert!(
        cx.debug_bounds("environment-settings-waiting").is_some(),
        "nothing follows studio's config offline"
    );
}

#[gpui::test]
fn another_environments_pane_shows_its_rows_once_its_config_is_there(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(StartEditing(studio_id()));
        cx.set_global(ElsewhereFixture(snapshot(None)));
    });
    let (_, cx) = settings_over(with_studio(), cx);

    assert!(cx.debug_bounds("environment-settings-waiting").is_none());
    assert!(
        cx.debug_bounds("control-app.models.defaultModel").is_some()
            || cx
                .debug_bounds("control-app.general.sendShortcut")
                .is_some(),
        "studio's General shows its controls"
    );
}

#[gpui::test]
fn the_broken_file_banner_is_the_shown_environments(cx: &mut TestAppContext) {
    let broken = ensemblr_client::settings::ConfigSnapshot {
        file: ensemblr_client::settings::FileState::Unparseable { line: 3, column: 7 },
        ..snapshot(None)
    };
    cx.update(|cx| {
        cx.set_global(StartEditing(studio_id()));
        cx.set_global(ElsewhereFixture(broken));
    });
    let (app, cx) = settings_over(with_studio(), cx);
    assert!(
        cx.debug_bounds("settings-unparseable").is_some(),
        "studio's file is broken"
    );

    // Appearance is this computer's, whose file parses.
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::Appearance)), cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("settings-unparseable").is_none());
}

/// A daemon whose every repository takes issues from the Linear project `linked`
/// names at the time, alone, or from none.
fn linking(linked: &Arc<Mutex<Option<&'static str>>>) -> FakeDaemon {
    let linked = Arc::clone(linked);
    FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("issue_links") => {
            let name = *linked.lock().expect("no test thread panicked holding it");
            json!({"ok": {"type": "integrations", "integrations": "issue_links",
                "info": links_to(name)}})
        }
        _ => overview(&[], &[]),
    })
}

/// How many times `fake` was asked for the links of the Project numbered
/// `project`.
fn links_asked(fake: &FakeDaemon, project: u128) -> usize {
    let id = json!(project_id(project));
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "issue_links" && request["project"] == id)
        .count()
}

/// Whether the integrations subscription `nth` opened on `fake`, counted from
/// the oldest, has been ended.
fn stopped_listening(fake: &FakeDaemon, nth: usize) -> bool {
    let frames = fake.frames();
    let opened = frames
        .iter()
        .filter(|frame| frame["request"]["integrations"] == "subscribe")
        .nth(nth);
    opened.is_some_and(|opened| {
        frames.iter().any(|frame| {
            frame["request"]["type"] == "unsubscribe"
                && frame["request"]["subscription"] == opened["id"]
        })
    })
}

/// The two repositories of Studio, whose links are what `linked` names for
/// both, asked for by the Issues pane as Settings moves between them.
#[gpui::test]
fn the_issues_pane_asks_only_while_it_shows_and_afresh_each_time(cx: &mut TestAppContext) {
    let linked = Arc::new(Mutex::new(None));
    let fake = linking(&linked);
    let runtime = crate::runtime::start().expect("the runtime starts");
    let client = runtime
        .block_on(Client::connect(fake.socket(), "settings tests"))
        .expect("the fake answers");
    let app = AppState::two_environments()
        .with_io(&Io::new(runtime.handle().clone()))
        .with_environment_client(studio_id(), client);
    FakeDaemon::allow(cx);
    let (app, cx) = settings_over(app, cx);
    let show = |project: u128, cx: &mut VisualTestContext| {
        let route = Route {
            pane: Pane::RepoIssues,
            project: Some(project_id(project)),
            env: None,
        };
        app.update(cx, |app, cx| app.show(View::Settings(route), cx));
    };
    let asked = |project| links_asked(&fake, project);
    show(101, cx);
    wait_until_window(cx, |_| asked(101) == 1);
    show(102, cx);
    wait_until_window(cx, |_| asked(102) == 1);
    wait_until_window(cx, |_| stopped_listening(&fake, 0));

    fake.trackers_changed();
    wait_until_window(cx, |_| asked(102) == 2);
    *linked.lock().expect("no test thread panicked holding it") = Some("Next");
    show(101, cx);

    wait_until_window(cx, |_| {
        ensemblr_ui::probe::bounds("issue-links-remove-linear-0").is_some()
    });
    assert_eq!(asked(101), 2, "the pane out of sight asked nothing");
}

/// The links of a repository that takes issues from the Linear project `name`
/// alone, or from none.
fn links_to(name: Option<&str>) -> IssueLinksInfo {
    let rows = name
        .map(|name| row(LinkKind::Project, name, "", name, "Acme"))
        .into_iter()
        .collect();
    IssueLinksInfo {
        file: RepoFile::Missing,
        reach: LinkReach::OutsideFleet,
        linear: tracker(LinkSource::Picked, rows, Vec::new(), Vec::new()),
        kaneo: tracker(LinkSource::Nowhere, Vec::new(), Vec::new(), Vec::new()),
    }
}

#[gpui::test]
fn the_speech_model_picker_chooses_from_the_keyboard(cx: &mut TestAppContext) {
    use ensemblr_core::config::spec::SettingId;

    let (app, cx) = settings(cx);
    cx.update(|_, cx| ensemblr_ui::focus::bind_keys(cx));
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::Integrations)), cx);
    });
    cx.run_until_parked();
    let chosen = |cx: &mut VisualTestContext| {
        cx.read(|cx| {
            let config = Prefs::get(cx).expect("the prefs").config.clone();
            config
                .read(cx)
                .pending(SettingId::DictationSpeechModel)
                .and_then(|pending| pending.value)
        })
    };

    let reached = (0..60).find(|_| {
        cx.simulate_keystrokes("tab");
        let in_the_list = cx.debug_bounds(ensemblr_ui::focus::RING).is_some();
        if !in_the_list {
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            cx.simulate_keystrokes("down down enter");
            cx.run_until_parked();
        }
        chosen(cx) == Some(json!("whisper-base-en"))
    });

    assert!(
        reached.is_some(),
        "Tab, Enter and the arrows pick the other model"
    );
}
