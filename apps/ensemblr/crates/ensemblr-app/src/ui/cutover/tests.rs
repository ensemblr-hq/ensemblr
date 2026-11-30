//! The cutover overlay stays inside the body below the title band.

use ensemblr_ui::theme::{self, Look};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AppContext as _, TestAppContext, WindowControls};

use crate::model::cutover::CutoverModel;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

#[gpui::test]
fn the_footer_and_its_actions_stay_inside_the_overlay(cx: &mut TestAppContext) {
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let app = cx.new(|_| AppState::offline());
    let mut model = CutoverModel::default();
    model.begin_scan("/home/p/Ensemblr".into());
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    let chrome = Chrome::Linux {
        controls: WindowControls {
            fullscreen: true,
            maximize: true,
            minimize: true,
            window_menu: true,
        },
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let (_, cx) = cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx));
    cx.run_until_parked();

    let root = cx.debug_bounds("cutover-root").expect("the overlay");
    let footer = cx.debug_bounds("cutover-footer").expect("the footer");
    let actions = cx.debug_bounds("cutover-actions").expect("the actions");
    assert!(cx.debug_bounds("cutover-close").is_some());
    let bottom = |bounds: gpui::Bounds<gpui::Pixels>| bounds.origin.y + bounds.size.height;

    assert!(
        bottom(footer) <= bottom(root),
        "the footer stays in the body"
    );
    assert!(
        bottom(actions) <= bottom(footer),
        "the actions stay in the footer"
    );
}

/// Both region shortcuts stay in the review and Escape restores the Main window.
#[gpui::test]
fn region_shortcuts_keep_review_keys_working(cx: &mut TestAppContext) {
    use crate::model::View;

    cx.update(crate::command::keys::bind);
    let app = cx.new(|_| AppState::offline());
    let mut model = CutoverModel::default();
    model.choose_root("/fixtures/old".into(), false, None);
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let window = open_window(app.clone(), cx);
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    let review_focus = window.update(|window, cx| window.focused(cx));
    for shortcut in ["f6", "shift-f6"] {
        window.simulate_keystrokes(shortcut);
        assert_eq!(window.update(|window, cx| window.focused(cx)), review_focus);
    }
    window.update(gpui::Window::focus_prev);
    assert_ne!(window.update(|window, cx| window.focused(cx)), review_focus);
    let mut scanning = CutoverModel::default();
    scanning.begin_scan("/fixtures/old".into());
    app.update(window, |app, cx| app.set_cutover_fixture(scanning, cx));
    window.run_until_parked();
    assert_eq!(window.update(|window, cx| window.focused(cx)), review_focus);
    window.simulate_keystrokes("end");
    window.simulate_keystrokes("escape");
    assert_ne!(app.read_with(window, |app, _| app.view()), View::Cutover);
    let main_focus = window.update(|window, cx| window.focused(cx));
    assert!(main_focus.is_some());
    assert_ne!(main_focus, review_focus);
}

/// A review with `model` in a Main window.
fn opened(model: CutoverModel, cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    let chrome = Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let (_, cx) = cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx));
    cx.run_until_parked();
    cx
}

/// A review whose plan, of nothing to move, is on screen and may run.
fn reviewed_nothing() -> CutoverModel {
    use ensemblr_core::cutover::{
        ConfigDigest, CutoverFacts, CutoverPath, CutoverPlaces, CutoverPlan,
    };
    let path = |path: &str| CutoverPath::from_path(std::path::Path::new(path)).unwrap();
    let plan = CutoverPlan::from_facts(CutoverFacts {
        places: CutoverPlaces {
            source_root: path("/home/p/Ensemblr"),
            source_config: path("/home/p/.config/ensemblr"),
            destination_root: path("/home/p/Ensemblr"),
            destination_config: path("/home/p/.config/ensemblr"),
            destination_data: path("/home/p/.local/share/ensemblr"),
        },
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"nothing to move"),
        config: ensemblr_core::cutover::CutoverConfig::default(),
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        skips: Vec::new(),
        not_migrated: Vec::new(),
    })
    .unwrap();
    let mut model = CutoverModel::default();
    let request = model.begin_scan("/home/p/Ensemblr".into());
    assert!(model.finish_scan(request, Ok(plan)));
    model
}

#[gpui::test]
fn close_stays_once_nothing_is_left_to_run(cx: &mut TestAppContext) {
    let cx = opened(reviewed_nothing(), cx);
    assert!(
        cx.debug_bounds("cutover-close").is_some(),
        "Close shows in every state"
    );
}

/// Shows the same mutation after visiting any other main view.
#[gpui::test]
fn reopening_while_an_apply_runs_keeps_that_apply(cx: &mut TestAppContext) {
    use crate::model::{View, cutover::CutoverStage};
    let mut model = reviewed_nothing();
    let (request, _, _) = model.begin_apply().unwrap();
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    for view in [
        View::Settings(crate::model::settings::Route::default()),
        View::Board,
        View::History,
    ] {
        app.update(cx, |app, cx| app.show(view, cx));
        cx.update(|cx| crate::state::cutover::open(&app, cx));
        app.read_with(cx, |app, _| {
            assert_eq!(app.view(), View::Cutover);
            assert_eq!(app.cutover().stage(), CutoverStage::Applying);
            assert!(app.cutover().current(request));
        });
    }
}

/// Keeps a pending decline when the review is reopened from History.
#[gpui::test]
fn reopening_while_a_decline_runs_keeps_that_decline(cx: &mut TestAppContext) {
    use crate::model::View;
    let mut model = reviewed_nothing();
    model.confirm_decline(true);
    let request = model.begin_decline().unwrap();
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.set_cutover_fixture(model, cx);
        app.show(View::History, cx);
    });
    cx.update(|cx| crate::state::cutover::open(&app, cx));
    app.read_with(cx, |app, _| {
        assert_eq!(app.view(), View::Cutover);
        assert!(app.cutover().declining());
        assert!(app.cutover().current(request));
    });
}

#[gpui::test]
fn a_failed_apply_offers_check_again_beside_its_plan(cx: &mut TestAppContext) {
    use crate::model::cutover::CutoverProblem;
    let mut model = reviewed_nothing();
    let (request, _, _) = model.begin_apply().unwrap();
    let stale = CutoverProblem::Message("The plan changed.".to_owned());
    assert!(model.finish_apply(request, Err(stale)));
    assert!(model.plan().is_some());
    let cx = opened(model, cx);
    assert!(cx.debug_bounds("cutover-check-again").is_some());
}

/// The root always needs confirmation. Only an unfixed root offers another folder.
#[gpui::test]
fn a_suggested_root_requires_confirmation(cx: &mut TestAppContext) {
    for fixed in [false, true] {
        let mut model = CutoverModel::default();
        model.choose_root("/fixtures/Legacy Workspaces".into(), fixed, None);
        assert!(model.begin_apply().is_none());
        let window = opened(model, cx);
        assert!(window.debug_bounds("cutover-confirm-root").is_some());
        assert_eq!(window.debug_bounds("cutover-change-root").is_some(), !fixed);
        assert!(window.debug_bounds("cutover-run").is_none());
    }
}

/// The desktop claims only once a window exists and acknowledges the shown root step.
/// Apply sends the confirmed root and fingerprint even when the plan is empty.
#[gpui::test]
fn first_launch_opens_before_acknowledging_and_can_apply_an_empty_plan(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::wait_until;
    let (_runtime, fake, app) = connected_cutover(true, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.cutover_connection().is_some())
    });
    assert_eq!(fake.requests("cutover"), [] as [serde_json::Value; 0]);
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    assert_eq!(
        fake.requests("cutover").len(),
        1,
        "no acknowledgement before the first review frame"
    );
    settle(window, |_| fake.requests("cutover").len() == 2);
    assert_eq!(fake.requests("cutover")[0]["action"], "claim");
    assert_eq!(fake.requests("cutover")[1]["action"], "acknowledge");
    assert_eq!(fake.requests("cutover")[1]["token"], "fixture-token");
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    click(window, "cutover-run");
    settle(window, |_| fake.requests("cutover").len() == 4);
    let requests = fake.requests("cutover");
    assert_eq!(requests[2]["action"], "review");
    assert_eq!(requests[2]["confirmed_root"], "/home/p/Ensemblr");
    assert_eq!(requests[3]["action"], "apply_review");
    assert_eq!(requests[3]["confirmed_root"], "/home/p/Ensemblr");
    assert_eq!(
        requests[3]["fingerprint"],
        reviewed_nothing()
            .reviewed_fingerprint()
            .unwrap()
            .to_string()
    );
    settle(window, |window| {
        app.read_with(window, |app, _| app.cutover().ran())
    });
}

/// The wizard waits for the visible review and starts after Not now.
#[gpui::test]
fn first_launch_reviews_before_offering_the_wizard(cx: &mut TestAppContext) {
    use crate::model::View;
    use crate::state::{fake_daemon::wait_until, prefs::Prefs};

    let (runtime, fake, app) = connected_cutover(true, cx);
    let io = crate::runtime::Io::new(runtime.handle().clone());
    cx.update(|cx| Prefs::start(&app, &io, cx));
    wait_until(cx, |cx| {
        cx.read(|cx| Prefs::get(cx).unwrap().config.read(cx).snapshot().is_some())
    });
    assert_ne!(app.read_with(cx, |app, _| app.view()), View::Onboarding);

    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-close").is_some()
    });
    click(window, "cutover-close");
    settle(window, |window| {
        app.read_with(window, |app, _| app.view() == View::Onboarding)
    });
    assert_eq!(fake.requests("cutover")[1]["action"], "acknowledge");
}

/// A refused or failed claim lets automatic setup proceed.
#[gpui::test]
fn setup_follows_an_unavailable_claim(cx: &mut TestAppContext) {
    use crate::model::View;
    use serde_json::json;

    for fail in [false, true] {
        let (runtime, fake, app) = connected_with(
            false,
            move |request, _| {
                (fail && request["action"] == "claim").then(|| json!({"err": {"code": "internal"}}))
            },
            cx,
        );
        start_setup(&runtime, &app, cx);
        let window = open_window(app.clone(), cx);
        settle(window, |window| {
            app.read_with(window, |app, _| app.view() == View::Onboarding)
        });
        assert_eq!(fake.requests("cutover").len(), 1);
    }
}

/// Reads Settings again on Done, even when the config subscription still has the old snapshot.
#[gpui::test]
fn an_imported_completion_keeps_setup_closed(cx: &mut TestAppContext) {
    use crate::model::View;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    let imported = Arc::new(AtomicBool::new(false));
    let (runtime, fake, app) = connected_with(
        true,
        move |request, _| {
            if request["action"] == "apply_review" {
                imported.store(true, Ordering::Relaxed);
            }
            (request["type"] == "subscribe_config" && imported.load(Ordering::Relaxed))
                .then(|| config_snapshot(Some("2026-11-30T00:00:00Z")))
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    settle(window, |_| fake.requests("cutover").len() == 2);
    start_setup(&runtime, &app, window);
    settle(window, |window| {
        window.read(|cx| {
            crate::state::prefs::Prefs::get(cx)
                .unwrap()
                .config
                .read(cx)
                .snapshot()
                .is_some()
        })
    });
    assert_eq!(app.read_with(window, |app, _| app.view()), View::Cutover);
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    click(window, "cutover-run");
    settle(window, |window| {
        app.read_with(window, |app, _| app.cutover().ran())
    });
    window.update(gpui::Window::simulate_next_frame);
    let config_reads = fake.requests("subscribe_config").len();
    click(window, "cutover-close");
    settle(window, |_| {
        fake.requests("subscribe_config").len() > config_reads
    });
    assert_eq!(app.read_with(window, |app, _| app.view()), View::Workspace);
}

/// The fixture and the two signals controlling its first Claim reply.
struct DelayedClaim {
    runtime: tokio::runtime::Runtime,
    fake: crate::state::fake_daemon::FakeDaemon,
    app: gpui::Entity<AppState>,
    entered: std::sync::mpsc::Receiver<()>,
    release: std::sync::mpsc::Sender<()>,
}

/// Holds the first Claim reply until the test releases it. Later claims get no offer.
fn delayed_claim(cx: &mut TestAppContext) -> DelayedClaim {
    use std::sync::{Mutex, mpsc};

    let (started, entered) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(Some(wait));
    let (runtime, fake, app) = connected_with(
        false,
        move |request, plan| {
            if request["action"] == "claim"
                && let Some(wait) = wait.lock().unwrap().take()
            {
                started.send(()).unwrap();
                wait.recv_timeout(std::time::Duration::from_secs(8))
                    .unwrap();
                return Some(cutover_answer(request, true, plan));
            }
            None
        },
        cx,
    );
    DelayedClaim {
        runtime,
        fake,
        app,
        entered,
        release,
    }
}

/// A slow offer cannot hold setup indefinitely and stays queued behind an open wizard.
#[gpui::test]
fn late_offer_waits_for_the_wizard_to_close(cx: &mut TestAppContext) {
    use crate::model::View;
    use crate::state::prefs::Prefs;
    let DelayedClaim {
        runtime,
        fake,
        app,
        entered,
        release,
    } = delayed_claim(cx);
    start_setup(&runtime, &app, cx);
    crate::state::fake_daemon::wait_until(cx, |cx| {
        cx.read(|cx| Prefs::get(cx).unwrap().config.read(cx).snapshot().is_some())
    });
    let window = open_window(app.clone(), cx);
    settle(window, |_| entered.try_recv().is_ok());
    assert_ne!(app.read_with(window, |app, _| app.view()), View::Onboarding);
    window
        .executor()
        .advance_clock(crate::state::cutover::OFFER_WAIT + std::time::Duration::from_millis(1));
    settle(window, |window| {
        app.read_with(window, |app, _| app.view() == View::Onboarding)
    });
    window.update(|_, cx| {
        let wizard = Prefs::get(cx).unwrap().onboarding.clone();
        wizard.update(cx, crate::state::onboarding::Onboarding::rerun);
    });
    let reads = fake.requests("subscribe_config").len();
    release.send(()).unwrap();
    settle(window, |_| fake.requests("subscribe_config").len() > reads);
    assert_eq!(app.read_with(window, |app, _| app.view()), View::Onboarding);
    window.update(|_, cx| {
        let wizard = Prefs::get(cx).unwrap().onboarding.clone();
        wizard.update(cx, |wizard, cx| wizard.finish(false, cx));
    });
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
}

/// A claim already on the redialed socket survives a later Resubscribed and a closed window.
#[gpui::test]
fn replacement_window_presents_an_in_flight_claim(cx: &mut TestAppContext) {
    use crate::state::app::Feed;
    use ensemblr_client::WorkspacesEvent;

    let DelayedClaim {
        runtime: _runtime,
        fake,
        app,
        entered,
        release,
    } = delayed_claim(cx);
    let window = open_window(app.clone(), cx);
    settle(window, |_| entered.try_recv().is_ok());
    window.update(|window, _| window.remove_window());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![],
                workspaces: vec![],
                sessions: vec![],
                harnesses: vec![],
            }),
            cx,
        );
    });
    release.send(()).unwrap();
    crate::state::fake_daemon::wait_until(cx, |_| fake.requests("subscribe_config").len() == 1);
    let window = open_window(app, cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|request| request["action"] == "acknowledge")
    });
    assert!(
        fake.requests("cutover")
            .iter()
            .any(|request| request["token"] == "fixture-token")
    );
}

/// A decline sends no request until the second, permanent-decline action.
#[gpui::test]
fn permanently_declining_requires_its_own_confirmation(cx: &mut TestAppContext) {
    let (_runtime, fake, app) = connected_cutover(true, cx);
    let window = open_window(app, cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-decline");
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-decline").is_some()
    });
    assert_eq!(fake.requests("cutover").len(), 2);
    click(window, "cutover-confirm-decline");
    settle(window, |_| fake.requests("cutover").len() == 3);
    assert_eq!(fake.requests("cutover")[2]["action"], "decline");
    settle(window, |window| {
        window.debug_bounds("cutover-root").is_none()
    });
}

/// Connects an app to a fixture daemon which may deny the advertised claim.
fn connected_cutover(
    claimable: bool,
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    crate::state::fake_daemon::FakeDaemon,
    gpui::Entity<AppState>,
) {
    connected_with(claimable, |_, _| None, cx)
}

/// Connects a fixture daemon and lets `answer` override individual request outcomes.
fn connected_with(
    claimable: bool,
    answer: impl Fn(
        &serde_json::Value,
        &ensemblr_core::cutover::CutoverPlan,
    ) -> Option<serde_json::Value>
    + Send
    + Sync
    + 'static,
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    crate::state::fake_daemon::FakeDaemon,
    gpui::Entity<AppState>,
) {
    use crate::runtime::{self, Io};
    use crate::state::app::tests::places;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};
    use serde_json::json;

    FakeDaemon::allow(cx);
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let empty = reviewed_nothing();
    let plan = empty.plan().unwrap().clone();
    let fake = FakeDaemon::start_with_offer(true, move |request| {
        answer(request, &plan).unwrap_or_else(|| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
            Some("subscribe_config") => config_snapshot(None),
            Some("cutover") => cutover_answer(request, claimable, &plan),
            _ => done(),
        })
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    (runtime, fake, app)
}

/// A Settings reply with the fixture root and optional setup timestamp.
fn config_snapshot(completed: Option<&str>) -> serde_json::Value {
    serde_json::json!({"ok": {"type": "config_subscribed", "snapshot":
        crate::model::onboarding::testing::snapshot(completed)
    }})
}

/// Starts the connected app's test Settings and wizard subscriptions.
fn start_setup(
    runtime: &tokio::runtime::Runtime,
    app: &gpui::Entity<AppState>,
    cx: &mut TestAppContext,
) {
    let io = crate::runtime::Io::new(runtime.handle().clone());
    cx.update(|cx| crate::state::prefs::Prefs::start(app, &io, cx));
}

/// Answers only the wire operations used by the Main window test.
fn cutover_answer(
    request: &serde_json::Value,
    claimable: bool,
    plan: &ensemblr_core::cutover::CutoverPlan,
) -> serde_json::Value {
    use crate::state::fake_daemon::done;
    use serde_json::json;

    match request["action"].as_str() {
        Some("claim") => json!({"ok": {"type": "cutover", "result": "offer",
            "claim": claimable.then(|| json!({
                "token": "fixture-token", "offer": {"suggested_root": "/home/p/Ensemblr"}
            })),
        }}),
        Some("review") => json!({"ok": {"type": "cutover", "result": "plan", "plan": plan}}),
        Some("apply_review") => json!({"ok": {"type": "cutover", "result": "applied",
            "plan": plan, "adopted_projects": 0, "adopted_workspaces": 0, "adopted_sessions": 0
        }}),
        _ => done(),
    }
}

/// Opens a test Main window for the given app.
pub(crate) fn open_window(
    app: gpui::Entity<AppState>,
    cx: &mut TestAppContext,
) -> &mut gpui::VisualTestContext {
    let chrome = Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx))
        .1
}

/// Draws frames until the daemon or the view reaches the specified condition.
#[track_caller]
pub(crate) fn settle(
    cx: &mut gpui::VisualTestContext,
    mut done: impl FnMut(&mut gpui::VisualTestContext) -> bool,
) {
    let start = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        cx.update(gpui::Window::simulate_next_frame);
        assert!(
            start.elapsed() < std::time::Duration::from_secs(10),
            "cutover did not settle"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Clicks the center of the visible control with the given debug selector.
fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .expect("the cutover action is visible");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
}

/// Check again sends the same folder when its first scan failed.
#[gpui::test]
fn retry_rescans_the_confirmed_folder(cx: &mut TestAppContext) {
    let (_runtime, fake, app) = connected_cutover(false, cx);
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 1);
    let mut model = CutoverModel::default();
    let request = model.begin_scan("/fixtures/chosen".into());
    model.finish_scan(
        request,
        Err(crate::model::cutover::CutoverProblem::Message(
            "Read failed.".into(),
        )),
    );
    app.update(window, |app, cx| app.set_cutover_fixture(model, cx));
    settle(window, |window| {
        window.debug_bounds("cutover-check-again").is_some()
    });
    assert!(window.debug_bounds("cutover-change-root").is_some());
    click(window, "cutover-check-again");
    settle(window, |_| fake.requests("cutover").len() == 2);
    assert_eq!(
        fake.requests("cutover")[1]["confirmed_root"],
        "/fixtures/chosen"
    );
}

/// A daemon restart, before or after acknowledgement, claims again without closing the review.
#[gpui::test]
fn reconnect_keeps_the_visible_review(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    for acknowledged in [false, true] {
        let claims = AtomicUsize::new(0);
        let (_runtime, fake, app) = connected_with(
            true,
            move |request, plan| {
                if request["action"] != "claim" {
                    return None;
                }
                let mut answer = cutover_answer(request, true, plan);
                answer["ok"]["claim"]["token"] =
                    format!("restart-{}", claims.fetch_add(1, Ordering::Relaxed)).into();
                Some(answer)
            },
            cx,
        );
        let window = open_window(app.clone(), cx);
        settle(window, |window| {
            window.debug_bounds("cutover-confirm-root").is_some()
        });
        if acknowledged {
            settle(window, |_| fake.requests("cutover").len() == 2);
        } else {
            assert_eq!(fake.requests("cutover").len(), 1);
        }
        fake.drop_connections();
        settle(window, |_| {
            fake.requests("cutover").iter().any(|request| {
                request["action"] == "acknowledge" && request["token"] == "restart-1"
            })
        });
        assert!(window.debug_bounds("cutover-confirm-root").is_some());
    }
}

/// A stale acknowledgement causes exactly one new claim and preserves the open review.
#[gpui::test]
fn refused_acknowledgement_reclaims_without_resetting_the_review(cx: &mut TestAppContext) {
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let claims = AtomicUsize::new(0);
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, _| match request["action"].as_str() {
            Some("claim") => Some(json!({"ok": {"type": "cutover", "result": "offer",
                "claim": {"token": format!("token-{}", claims.fetch_add(1, Ordering::Relaxed)),
                          "offer": {"suggested_root": "/fixtures/legacy"}},
            }})),
            Some("acknowledge") if request["token"] == "token-0" => {
                Some(json!({"err": {"code": "cutover", "problem": "claim_refused"}}))
            }
            _ => None,
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|req| req["token"] == "token-1")
    });
    assert!(window.debug_bounds("cutover-run").is_some());
    let requests = fake.requests("cutover");
    assert_eq!(
        requests
            .iter()
            .filter(|request| request["action"] == "claim")
            .count(),
        2
    );
    click(window, "cutover-close");
    window.update(|window, _| window.remove_window());
    let window = open_window(app, cx);
    for _ in 0..3 {
        window.update(gpui::Window::simulate_next_frame);
        window.run_until_parked();
    }
    assert_eq!(fake.requests("cutover").len(), requests.len());
    assert!(window.debug_bounds("cutover-root").is_none());
}

/// `RootChanged` after Apply warns that some changes may already have landed.
#[gpui::test]
fn changed_root_after_apply_keeps_the_partial_progress_warning(cx: &mut TestAppContext) {
    let (_runtime, fake, app) = connected_with(
        true,
        |request, _| {
            (request["action"] == "apply_review")
                .then(|| serde_json::json!({"err": {"code": "cutover", "problem": "root_changed"}}))
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    click(window, "cutover-run");
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    app.read_with(window, |app, _| {
        assert!(app.cutover().interrupted());
        assert!(app.cutover().reviewed_fingerprint().is_none());
    });
}

/// Cancelling a failed decline restores the original review message.
#[gpui::test]
fn decline_failure_does_not_replace_the_review_error(_cx: &mut TestAppContext) {
    let mut model = CutoverModel::default();
    model.root_failed("Review error".into());
    model.confirm_decline(true);
    assert_eq!(model.decline_failure(), None);
    let request = model.begin_decline().unwrap();
    assert!(model.finish_decline(request, Some("Decline error".into())));
    assert_eq!(model.decline_failure(), Some("Decline error"));
    model.confirm_decline(false);
    assert_eq!(model.decline_failure(), None);
    assert_eq!(model.failure(), Some("Review error"));
}
