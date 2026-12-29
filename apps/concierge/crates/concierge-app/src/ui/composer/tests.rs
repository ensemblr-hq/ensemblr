//! The composer in a window of its own: its hold on the app's dictation,
//! what it started stops when it closes and only it gets its words, what
//! another app shares with its Task lands in it as a draft, which Enter
//! sends, as the send key says, and that the Ensemblr Bridge button shows
//! only where Ensemblr was run.

use std::path::PathBuf;

use concierge_client::{
    ConnectorsReport, EnsemblrBridge, EnsemblrProjectInfo, EnsemblrState, TaskListEvent,
};
use concierge_core::{Share, TaskId};
use gpui::{
    AppContext as _, Entity, TestAppContext, VisualContext as _, VisualTestContext, px, size,
};
use serde_json::json;
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::Composer;
use super::bridge::BridgeButton;
use crate::model::shortcuts::SendKey;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed, NOT_CONNECTED};
use crate::state::composer::SEARCH_DELAY;
use crate::state::dictation::{self, Dictated, DictationModel, Phase};
use crate::state::ensemblr_links::Listing;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::state::shortcuts;
use crate::state::task::TaskModel;
use crate::ui::main_window::{SIDEBAR_WIDTH, key_binding};
use crate::words::tr;

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

/// The app with dictation set up, its model directory and the runtime its
/// I/O runs on, both kept for as long as the test runs.
fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<DictationModel>, TempDir, Runtime) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let models = tempfile::tempdir().unwrap();
    let dictation = cx.update(|cx| dictation::install(models.path(), cx));
    (app, dictation, models, runtime)
}

/// A composer of its own Task, held by nothing but the handle returned.
fn composer(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Entity<Composer> {
    let id = TASK.parse::<TaskId>().unwrap();
    let task = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    cx.new_window_entity(|window, cx| Composer::of_task(task, window, cx))
}

#[gpui::test]
fn a_problem_wraps_inside_a_narrow_composer_in_every_language(cx: &mut TestAppContext) {
    let _language = ensemblr_lang::serial();
    let (app, _dictation, _models, _runtime) = app(cx);
    let id = TASK.parse::<TaskId>().unwrap();
    let task = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    let width = px(crate::app::MIN_SIZE.0 - SIDEBAR_WIDTH);
    let window = cx.open_window(size(width, px(600.)), |window, cx| {
        Composer::of_task(task, window, cx)
    });
    let composer = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();

    for language in ensemblr_lang::Language::ALL {
        ensemblr_lang::set(language);
        composer.update(cx, |composer, cx| {
            let problem = tr("composer-attachments-no-folders");
            composer
                .state
                .update(cx, |state, cx| state.take_in(Err(problem.into()), cx));
        });
        redraw(cx);

        let problem = cx.debug_bounds("composer-problem").unwrap();
        assert!(problem.right() <= width, "{language:?}: {problem:?}");
    }
}

/// Draws the window of `cx` once what is pending has run.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// What the composer's text field holds.
fn text(composer: &Entity<Composer>, cx: &mut VisualTestContext) -> String {
    composer.read_with(cx, |composer, cx| {
        composer.input.read(cx).value().to_string()
    })
}

#[gpui::test]
fn closing_a_composer_stops_the_microphone_it_was_starting(cx: &mut TestAppContext) {
    let (app, dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    let owner = composer.entity_id();
    dictation.update(cx, |dictation, cx| {
        dictation.stage(Phase::Starting, owner, cx);
    });
    assert!(dictation.read_with(cx, |dictation, _| dictation.is_listening_for(owner)));

    drop(composer);
    // A dropped entity is released when the app next finishes an update.
    cx.update(|_, _| {});
    cx.run_until_parked();

    dictation.read_with(cx, |dictation, _| {
        assert!(matches!(dictation.phase(), Phase::Idle));
        assert!(!dictation.is_owned_by(owner));
    });
}

#[gpui::test]
fn the_ensemblr_bridge_button_shows_only_where_ensemblr_was_run(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    let shown_in = |state: EnsemblrState, cx: &mut VisualTestContext| {
        let bridge = composer.read_with(cx, |composer, _| composer.bridge().clone());
        let defaults = bridge.read_with(cx, |bridge, cx| bridge.links().read(cx).bridge().clone());
        defaults.update(cx, |model, cx| {
            model.loaded_report(
                ConnectorsReport {
                    connectors: Vec::new(),
                    named: Vec::new(),
                    others: None,
                    ensemblr: Some(EnsemblrBridge {
                        state,
                        task: None,
                        task_off: false,
                        confirming_tasks: Vec::new(),
                    }),
                },
                cx,
            );
        });
        bridge.read_with(cx, BridgeButton::is_shown)
    };

    assert!(!composer.read_with(cx, |composer, cx| composer.bridge().read(cx).is_shown(cx)));
    assert!(!shown_in(EnsemblrState::NotInstalled, cx));
    assert!(shown_in(EnsemblrState::NotRunning, cx));
    assert!(shown_in(EnsemblrState::Running, cx));
}

/// Verifies the bridge menu searches only while there is a project to link.
#[gpui::test]
fn the_bridge_menu_searches_only_while_there_is_a_project_to_link(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    let bridge = composer.read_with(cx, |composer, _| composer.bridge().clone());
    let links = bridge.read_with(cx, |bridge, _| bridge.links().clone());
    let defaults = links.read_with(cx, |links, _| links.bridge().clone());
    let report = |state| ConnectorsReport {
        connectors: Vec::new(),
        named: Vec::new(),
        others: None,
        ensemblr: Some(EnsemblrBridge {
            state,
            task: None,
            task_off: false,
            confirming_tasks: Vec::new(),
        }),
    };

    defaults.update(cx, |model, cx| {
        model.loaded_report(report(EnsemblrState::NotRunning), cx);
    });
    assert!(!bridge.read_with(cx, BridgeButton::has_search));

    defaults.update(cx, |model, cx| {
        model.loaded_report(report(EnsemblrState::Running), cx);
    });
    let website = EnsemblrProjectInfo {
        origin: None,
        id: "0190f0e2-6c1e-7b1a-9f00-00000000e001".to_owned(),
        name: "Website".to_owned(),
    };
    links.update(cx, |links, cx| links.listed_loaded(vec![website], cx));
    assert!(bridge.read_with(cx, BridgeButton::has_search));
}

#[gpui::test]
fn only_the_composer_that_started_a_dictation_gets_its_words(cx: &mut TestAppContext) {
    let (app, dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let (asked, other) = (composer(&app, cx), composer(&app, cx));
    let owner = asked.entity_id();

    dictation.update(cx, |_, cx| {
        cx.emit(Dictated {
            owner,
            text: "Book the train".to_owned(),
        });
    });
    cx.run_until_parked();

    assert_eq!(text(&asked, cx), "Book the train");
    assert_eq!(text(&other, cx), "");
}

/// A composer drawn as its window's view, with "Book the train" typed and
/// the cursor in it, and its Task.
fn shown_composer<'a>(
    app: &Entity<AppState>,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Composer>,
    Entity<TaskModel>,
    &'a mut VisualTestContext,
) {
    let id = TASK.parse::<TaskId>().unwrap();
    let task = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    let shown = task.clone();
    let (composer, cx) = cx.add_window_view(|window, cx| Composer::of_task(shown, window, cx));
    composer.update_in(cx, |composer, window, cx| {
        composer.type_text("Book the train", window, cx);
        composer.focus(window, cx);
    });
    cx.run_until_parked();
    (composer, task, cx)
}

/// The composer tried to send: the message shows in the Task's history,
/// and with no daemon it says why it didn't go.
fn tried_to_send(task: &Entity<TaskModel>, cx: &mut VisualTestContext) -> bool {
    task.read_with(cx, |task, _| {
        task.timeline()
            .pending()
            .iter()
            .any(|pending| pending.failed.as_deref() == Some(NOT_CONNECTED.get()))
    })
}

#[gpui::test]
fn by_default_enter_sends_and_shift_enter_adds_a_line(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let (composer, task, cx) = shown_composer(&app, cx);

    cx.simulate_keystrokes("shift-enter");
    assert_eq!(text(&composer, cx), "Book the train\n");
    assert!(!tried_to_send(&task, cx));

    cx.simulate_keystrokes("enter");
    assert!(tried_to_send(&task, cx));
    // It left the field for the history, which shows it as typed.
    assert_eq!(text(&composer, cx), "");
}

#[gpui::test]
fn enter_sends_nothing_while_the_files_of_a_mention_are_on_their_way(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let (composer, task, cx) = shown_composer(&app, cx);
    composer.update_in(cx, |composer, window, cx| {
        composer.type_text("Book the train @tick", window, cx);
    });
    cx.run_until_parked();
    let searching = composer.read_with(cx, |composer, cx| {
        composer
            .state
            .read(cx)
            .popup()
            .is_some_and(|popup| popup.is_searching() && !popup.has_items())
    });
    assert!(searching);

    cx.simulate_keystrokes("enter");
    assert!(!tried_to_send(&task, cx));
    assert_eq!(text(&composer, cx), "Book the train @tick");

    // With no daemon the search ends listing nothing, and Enter sends.
    cx.executor().advance_clock(SEARCH_DELAY);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    assert!(tried_to_send(&task, cx));
}

#[gpui::test]
fn with_the_secondary_enter_to_send_enter_adds_a_line_and_it_sends(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let model = cx.update(|cx| shortcuts::start(None, key_binding, cx));
    model.update(cx, |model, cx| model.set_send_key(SendKey::CtrlEnter, cx));
    let (composer, task, cx) = shown_composer(&app, cx);

    cx.simulate_keystrokes("enter");
    assert_eq!(text(&composer, cx), "Book the train\n");
    assert!(!tried_to_send(&task, cx));

    // Ctrl+Enter on Linux, ⌘Enter on a Mac.
    cx.simulate_keystrokes("secondary-enter");
    assert!(tried_to_send(&task, cx));
    assert_eq!(text(&composer, cx), "");
}

/// What the composer holds as Attachments.
fn attachments(composer: &Entity<Composer>, cx: &mut VisualTestContext) -> Vec<PathBuf> {
    composer.read_with(cx, |composer, cx| {
        composer.state.read(cx).attachments().to_vec()
    })
}

#[gpui::test]
fn a_share_waiting_for_its_task_lands_in_the_composer_unsent(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let id = TASK.parse::<TaskId>().unwrap();
    app.update(cx, |app, cx| {
        let shared = Share::new()
            .with_file("/tmp/report.pdf")
            .with_title("Example")
            .with_link("https://example.com");
        app.share_to_task(id, shared, cx);
    });

    let composer = composer(&app, cx);
    cx.run_until_parked();

    assert_eq!(text(&composer, cx), "Example\nhttps://example.com");
    assert_eq!(
        attachments(&composer, cx),
        [PathBuf::from("/tmp/report.pdf")]
    );
    composer.read_with(cx, |composer, cx| {
        assert!(!composer.task.read(cx).is_sending());
    });
    app.update(cx, |app, _| assert_eq!(app.take_draft(id), None));
}

#[gpui::test]
fn a_share_for_an_open_composer_goes_after_what_it_holds(cx: &mut TestAppContext) {
    let (app, _dictation, _models, _runtime) = app(cx);
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    composer.update_in(cx, |composer, window, cx| {
        composer.type_text("Look at this:", window, cx);
    });

    app.update(cx, |app, cx| {
        let id = TASK.parse::<TaskId>().unwrap();
        app.share_to_task(id, Share::new().with_text("shared words"), cx);
    });
    cx.run_until_parked();

    assert_eq!(text(&composer, cx), "Look at this:\n\nshared words");
}

#[gpui::test]
fn opening_the_bridge_menu_reads_ensemblrs_projects_again(cx: &mut TestAppContext) {
    let (app, _dictation, _models, runtime) = app(cx);
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": {
            "connectors": [],
            "named": [],
            "ensemblr": {"state": {"kind": "running"}},
        }}}),
        Some("list_ensemblr_projects") => {
            json!({"ok": {"type": "ensemblr_projects", "projects": []}})
        }
        _ => refused("unsupported", "not in this test"),
    });
    fake.connect(&app, &runtime, cx);
    let mut app_cx = cx.clone();
    let cx = cx.add_empty_window();
    let composer = composer(&app, cx);
    let bridge = composer.read_with(cx, |composer, _| composer.bridge().clone());
    let links = bridge.read_with(cx, |bridge, _| bridge.links().clone());
    wait_until(&mut app_cx, |app_cx| {
        links.read_with(app_cx, |links, _| *links.listing() == Listing::Read)
    });

    bridge.update_in(cx, |bridge, window, cx| bridge.set_open(true, window, cx));

    wait_until(&mut app_cx, |_| {
        fake.requests("list_ensemblr_projects").len() == 2
    });
}

/// A Composer for [`TASK`], drawn, connected to a daemon whose Ensemblr
/// runs, once its Bridge links have read Ensemblr's Projects.
///
/// Returns the Composer and its window.
fn connected_composer<'a>(
    app: &Entity<AppState>,
    runtime: &Runtime,
    cx: &'a mut TestAppContext,
) -> (Entity<Composer>, &'a mut VisualTestContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": {
            "connectors": [],
            "named": [],
            "ensemblr": {"state": {"kind": "running"}},
        }}}),
        Some("list_ensemblr_projects") => {
            json!({"ok": {"type": "ensemblr_projects", "projects": []}})
        }
        _ => refused("unsupported", "not in this test"),
    });
    fake.connect(app, runtime, cx);
    let id = TASK.parse::<TaskId>().unwrap();
    let task = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    let mut app_cx = cx.clone();
    let (composer, cx) = cx.add_window_view(|window, cx| Composer::of_task(task, window, cx));
    let links = composer.read_with(cx, |composer, cx| {
        composer.bridge().read(cx).links().clone()
    });
    wait_until(&mut app_cx, |app_cx| {
        links.read_with(app_cx, |links, _| *links.listing() == Listing::Read)
    });
    (composer, cx)
}

/// Gives `composer` a defaults' report that names `asking` as waiting for
/// confirmation, then draws the window of `cx`.
///
/// Returns whether the line above the Composer shows.
fn hint_with(composer: &Entity<Composer>, asking: &[&str], cx: &mut VisualTestContext) -> bool {
    let defaults = composer.read_with(cx, |composer, cx| {
        composer.bridge().read(cx).links().read(cx).bridge().clone()
    });
    defaults.update(cx, |model, cx| {
        model.loaded_report(
            ConnectorsReport {
                connectors: Vec::new(),
                named: Vec::new(),
                others: None,
                ensemblr: Some(EnsemblrBridge {
                    state: EnsemblrState::Running,
                    task: None,
                    task_off: false,
                    confirming_tasks: asking.iter().map(|id| id.parse().unwrap()).collect(),
                }),
            },
            cx,
        );
    });
    redraw(cx);
    cx.debug_bounds("ensemblr-confirming").is_some()
}

#[gpui::test]
fn only_asking_task_shows_hint_until_last_resolution(cx: &mut TestAppContext) {
    let (app, _dictation, _models, runtime) = app(cx);
    let (composer, cx) = connected_composer(&app, &runtime, cx);
    let other = "0190f0e2-6c1e-7b1a-9f00-000000000009";

    assert!(!hint_with(&composer, &[], cx));
    assert!(!hint_with(&composer, &[other], cx));
    assert!(hint_with(&composer, &[TASK, other], cx));
    assert!(hint_with(&composer, &[TASK], cx));
    assert!(!hint_with(&composer, &[], cx));
}

#[gpui::test]
fn disconnect_clears_hint(cx: &mut TestAppContext) {
    let (app, _dictation, _models, runtime) = app(cx);
    let (composer, cx) = connected_composer(&app, &runtime, cx);
    assert!(hint_with(&composer, &[TASK], cx));

    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx);
    });
    redraw(cx);

    assert!(cx.debug_bounds("ensemblr-confirming").is_none());
}
