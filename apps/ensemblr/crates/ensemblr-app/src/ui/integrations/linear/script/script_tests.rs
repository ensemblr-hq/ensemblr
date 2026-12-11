//! The Work on issue from Linear row (phase 26): which button each state
//! offers, what pressing it asks of the daemon, and that another command is
//! only replaced after a confirmation.
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_client::integrations::{LinearScriptKind, LinearScriptState};
use ensemblr_core::paths::Places;
use gpui::base::Root;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, Subscription, TestAppContext, VisualTestContext, Window, px,
};
use gpui_component::v_flex;
use serde_json::{Value, json};

use super::script_row;
use crate::model::linear::LinearModel;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::linear_script::Asker;

/// A window holding only the row.
struct Harness {
    app: Entity<AppState>,
    _asks: Subscription,
}

impl Render for Harness {
    /// Draws the row alone, 720 px wide.
    ///
    /// The window and the context are the ones GPUI hands a view. Returns the
    /// row in a column.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex().w(px(720.)).child(script_row(&self.app, cx))
    }
}

/// The state of Linear's file at its usual path.
///
/// `kind` is what the file holds. Returns the state as the daemon reads it.
fn state(kind: LinearScriptKind) -> LinearScriptState {
    LinearScriptState {
        path: PathBuf::from("/home/me/.linear/coding-tools.json"),
        kind,
    }
}

/// An app with no daemon, its row holding `held`, in a window.
fn offline_row(
    held: Option<LinearScriptState>,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    app.update(cx, |app, cx| {
        let mut model = LinearModel::default();
        model.script.state = held;
        app.set_linear_fixture(model, cx);
    });
    let shown = app.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let harness = cx.new(|cx| Harness {
            _asks: super::ask_when_refused(&shown, window, cx),
            app: shown,
        });
        Root::new(harness, window, cx)
    });
    cx.run_until_parked();
    (app, cx)
}

#[gpui::test]
fn each_state_offers_its_button_but_an_installed_script_and_unavailable_states_offer_none(
    cx: &mut TestAppContext,
) {
    let cases = [
        (None, false),
        (Some(LinearScriptKind::Missing), true),
        (Some(LinearScriptKind::Ensemblr), false),
        (
            Some(LinearScriptKind::OtherEnsemblr {
                path: PathBuf::from("/opt/ensemblr"),
            }),
            true,
        ),
        (
            Some(LinearScriptKind::Other {
                path: PathBuf::from("/bin/other"),
            }),
            true,
        ),
        (Some(LinearScriptKind::Unreadable), false),
    ];
    for (kind, button) in cases {
        let (_, cx) = offline_row(kind.clone().map(state), cx);
        assert!(
            cx.debug_bounds("linear-script-row").is_some(),
            "{kind:?} draws the row"
        );
        assert_eq!(
            cx.debug_bounds("linear-script-set-up")
                .is_some_and(|bounds| bounds.size.width > px(0.)),
            button,
            "{kind:?}"
        );
    }
}

/// A connected app whose daemon answers `LinearScript` with `answer`,
/// holding `held` in its row, in a window; and the daemon. A write that
/// doesn't allow replacing gets `refuse` instead, when there is one.
fn connected_row(
    held: LinearScriptKind,
    answer: Value,
    refuse: Option<Value>,
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    FakeDaemon,
    Box<dyn std::any::Any>,
    &mut VisualTestContext,
) {
    FakeDaemon::allow(cx);
    let subscribed = json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": [serde_json::to_value(project(1, "ensemblr")).unwrap()],
        "workspaces": [serde_json::to_value(workspace(1, 1, "One")).unwrap()],
        "sessions": [],
        "harnesses": [],
    }});
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed.clone(),
        Some("integrations")
            if matches!(
                request["integrations"].as_str(),
                Some("linear_script" | "set_up_linear_script")
            ) =>
        {
            match &refuse {
                Some(refusal)
                    if request["integrations"] == "set_up_linear_script"
                        && request["replace"] != json!(true) =>
                {
                    refusal.clone()
                }
                _ => answer.clone(),
            }
        }
        _ => done(),
    });
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-linear-script-places");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store()
                .live()
                .any(|summary| summary.id == workspace_id(1))
        })
    });
    app.update(cx, |app, cx| {
        let mut model = LinearModel::default();
        model.script.state = Some(state(held));
        app.set_linear_fixture(model, cx);
    });
    let shown = app.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let harness = cx.new(|cx| Harness {
            _asks: super::ask_when_refused(&shown, window, cx),
            app: shown,
        });
        Root::new(harness, window, cx)
    });
    cx.run_until_parked();
    (app, fake, Box::new(runtime), cx)
}

/// The daemon's answer holding `kind` in Linear's file.
///
/// `kind` is the state's kind in its wire name. Returns the response frame.
fn answer(kind: &str) -> Value {
    json!({"ok": {
        "type": "integrations",
        "integrations": "linear_script",
        "state": {"path": "/home/me/.linear/coding-tools.json", "kind": {"kind": kind}},
    }})
}

/// Runs the window until `done` holds, as the fake answers in real time.
fn settle(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let started = std::time::Instant::now();
    while !done(cx) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the window never got there"
        );
        std::thread::sleep(Duration::from_millis(5));
        cx.run_until_parked();
    }
}

/// The daemon's refusal to replace the command at `/bin/other` without being
/// told to.
fn other_command_refusal() -> Value {
    json!({"err": {
        "code": "integrations",
        "problem": "linear_script_other_command",
        "path": "/bin/other",
    }})
}

/// How many writes of the entry the daemon has been asked for.
///
/// `fake` is the daemon. Returns the count.
fn written(fake: &FakeDaemon) -> usize {
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "set_up_linear_script")
        .count()
}

/// How many of the writes the daemon has been asked for allowed replacing
/// another program's command.
///
/// `fake` is the daemon. Returns the count.
fn replacing(fake: &FakeDaemon) -> usize {
    fake.requests("integrations")
        .iter()
        .filter(|request| {
            request["integrations"] == "set_up_linear_script" && request["replace"] == json!(true)
        })
        .count()
}

/// How many times the daemon has been asked to read the file.
///
/// `fake` is the daemon. Returns the count.
fn reads(fake: &FakeDaemon) -> usize {
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "linear_script")
        .count()
}

/// Whether the window shows a question.
///
/// `cx` is the window holding the row. Returns true while a dialog is open.
fn asking(cx: &mut VisualTestContext) -> bool {
    cx.update(gpui_component::WindowExt::has_active_dialog)
}

/// Presses the row's button.
///
/// `cx` is the window holding the row.
fn click(cx: &mut VisualTestContext) {
    let button = cx.debug_bounds("linear-script-set-up").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
}

#[gpui::test]
fn set_up_writes_the_entry_and_the_row_shows_the_answer(cx: &mut TestAppContext) {
    let (app, fake, _runtime, cx) =
        connected_row(LinearScriptKind::Missing, answer("ensemblr"), None, cx);
    click(cx);
    settle(cx, |_| written(&fake) == 1);
    settle(cx, |cx| {
        cx.update(|_, cx| {
            app.read(cx)
                .linear()
                .script
                .state
                .as_ref()
                .is_some_and(|state| state.kind == LinearScriptKind::Ensemblr)
        })
    });
    cx.update(|_, cx| assert!(!app.read(cx).linear().script.busy()));
}

#[gpui::test]
fn replacing_another_command_asks_first_and_only_then_allows_it(cx: &mut TestAppContext) {
    let held = LinearScriptKind::Other {
        path: PathBuf::from("/bin/other"),
    };
    let (_, fake, _runtime, cx) = connected_row(held, answer("ensemblr"), None, cx);
    click(cx);
    cx.run_until_parked();
    assert_eq!(written(&fake), 0, "nothing is written before the answer");
    cx.simulate_keystrokes("enter");
    settle(cx, |_| written(&fake) == 1);
    assert_eq!(
        replacing(&fake),
        1,
        "the accepted question allows replacing"
    );
}

#[gpui::test]
fn declining_the_question_writes_nothing(cx: &mut TestAppContext) {
    let held = LinearScriptKind::Other {
        path: PathBuf::from("/bin/other"),
    };
    let (_, fake, _runtime, cx) = connected_row(held, answer("ensemblr"), None, cx);
    click(cx);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(written(&fake), 0);
}

#[gpui::test]
fn a_file_that_changed_under_the_row_is_read_again_and_asked_about(cx: &mut TestAppContext) {
    let (_, fake, _runtime, cx) = connected_row(
        LinearScriptKind::Missing,
        answer("ensemblr"),
        Some(other_command_refusal()),
        cx,
    );
    click(cx);
    settle(cx, |_| written(&fake) == 1 && reads(&fake) == 1);
    assert_eq!(
        replacing(&fake),
        0,
        "the first write never allows replacing"
    );
    settle(cx, asking);
    cx.simulate_keystrokes("enter");
    settle(cx, |_| written(&fake) == 2);
    assert_eq!(replacing(&fake), 1, "only the accepted question does");
}

#[gpui::test]
fn the_command_asks_the_same_question_and_sends_replace_only_when_accepted(
    cx: &mut TestAppContext,
) {
    let (app, fake, _runtime, cx) = connected_row(
        LinearScriptKind::Missing,
        answer("ensemblr"),
        Some(other_command_refusal()),
        cx,
    );
    let window = cx.update(|window, _| window.window_handle());
    app.update(cx, |app, cx| {
        app.set_up_linear_script(Asker::Command(window), false, cx);
    });
    settle(cx, |_| written(&fake) == 1);
    cx.run_until_parked();
    assert_eq!(
        replacing(&fake),
        0,
        "the command's own write never allows it"
    );
    assert_eq!(written(&fake), 1, "and nothing more is written unasked");
    settle(cx, asking);
    cx.simulate_keystrokes("enter");
    settle(cx, |_| written(&fake) == 2);
    assert_eq!(replacing(&fake), 1);
}

#[gpui::test]
fn the_command_declined_leaves_the_file_alone(cx: &mut TestAppContext) {
    let (app, fake, _runtime, cx) = connected_row(
        LinearScriptKind::Missing,
        answer("ensemblr"),
        Some(other_command_refusal()),
        cx,
    );
    let window = cx.update(|window, _| window.window_handle());
    app.update(cx, |app, cx| {
        app.set_up_linear_script(Asker::Command(window), false, cx);
    });
    settle(cx, |_| written(&fake) == 1);
    settle(cx, asking);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(written(&fake), 1);
}
