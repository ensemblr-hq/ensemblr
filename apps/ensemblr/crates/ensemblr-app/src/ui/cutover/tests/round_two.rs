//! Regressions for replacing an offer, leaving the review, and dialog focus.

use super::*;
use crate::model::{View, settings::Route};
use crate::state::{cutover, prefs::Prefs};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Checks dismissal, acknowledgement, and mutation protection with a matching or different root.
#[gpui::test]
fn replacement_claim_belongs_to_its_own_root(cx: &mut TestAppContext) {
    for (dismissed, applying) in [(false, false), (true, false), (false, true)] {
        for same in [false, true] {
            replacement_claim(dismissed, applying, same, cx);
        }
    }
}

/// Checks one replacement offer after a restart, with the first review in the specified state.
fn replacement_claim(dismissed: bool, applying: bool, same: bool, cx: &mut TestAppContext) {
    let claims = AtomicUsize::new(0);
    let a = "/home/p/Ensemblr";
    let b = if same { a } else { "/fixtures/other" };
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, _| {
            (request["action"] == "claim").then(|| {
            let first = claims.fetch_add(1, Ordering::Relaxed) == 0;
            json!({"ok": {"type": "cutover", "result": "offer", "claim": {
                "token": if first {"A"} else {"B"}, "offer": {"suggested_root": if first {a} else {b}}
            }}})
        })
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    if dismissed {
        click(window, "cutover-close");
    }
    if applying {
        let mut model = scanned(Ok(empty_plan()));
        model.begin_apply().unwrap();
        app.update(window, |app, cx| app.set_cutover_fixture(model, cx));
    }
    fake.drop_connections();
    settle(window, |_| fake.requests("subscribe_config").len() == 2);
    if applying && !same {
        for _ in 0..4 {
            window.update(gpui::Window::simulate_next_frame);
            window.run_until_parked();
        }
        assert!(app.read_with(window, |app, _| app.cutover().mutating()));
        assert!(
            !fake
                .requests("cutover")
                .iter()
                .any(|req| req["token"] == "B")
        );
        return;
    }
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|req| req["token"] == "B")
    });
    app.read_with(window, |app, _| {
        if dismissed && same {
            assert_ne!(app.view(), View::Cutover);
        } else {
            assert_eq!(app.view(), View::Cutover);
            assert_eq!(app.cutover().root().unwrap().0, std::path::Path::new(b));
            assert_eq!(app.cutover().mutating(), applying);
        }
    });
}

/// A claim that already succeeded still owns launch while the Settings request is slow.
#[gpui::test]
fn successful_claim_keeps_setup_waiting_for_settings(cx: &mut TestAppContext) {
    use std::sync::{Mutex, mpsc};

    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let reads = AtomicUsize::new(0);
    let (runtime, _fake, app) = connected_with(
        true,
        move |request, _| {
            if request["type"] == "subscribe_config" && reads.fetch_add(1, Ordering::Relaxed) == 1 {
                entered.send(()).unwrap();
                let _ = waiting
                    .lock()
                    .unwrap()
                    .recv_timeout(crate::state::fake_daemon::PATIENCE);
            }
            None
        },
        cx,
    );
    start_setup(&runtime, &app, cx);
    crate::state::fake_daemon::wait_until(cx, |cx| {
        cx.read(|cx| Prefs::get(cx).unwrap().config.read(cx).snapshot().is_some())
    });
    let window = open_window(app.clone(), cx);
    settle(window, |_| started.try_recv().is_ok());
    window
        .executor()
        .advance_clock(cutover::OFFER_WAIT + std::time::Duration::from_millis(1));
    window.run_until_parked();
    assert_eq!(app.read_with(window, |app, _| app.view()), View::Workspace);
    release.send(()).unwrap();
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
}

/// Settings returns to the review, while Board ends a visit and allows setup.
#[gpui::test]
fn settings_covers_review_and_board_dismisses_it(cx: &mut TestAppContext) {
    let (runtime, fake, app) = connected_cutover(true, cx);
    start_setup(&runtime, &app, cx);
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    app.update(window, |app, cx| {
        app.show(View::Settings(Route::default()), cx);
    });
    app.update(window, AppState::back);
    assert_eq!(app.read_with(window, |app, _| app.view()), View::Cutover);
    app.update(window, |app, cx| app.show(View::Board, cx));
    settle(window, |window| {
        app.read_with(window, |app, _| app.view() == View::Onboarding)
    });
    window.update(|_, cx| cutover::open(&app, cx));
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|req| req["action"] == "review")
    });
}

/// Board can open during Apply, and its reply remains available until the user leaves it.
#[gpui::test]
fn board_keeps_a_hidden_apply_result_until_the_review_is_seen(cx: &mut TestAppContext) {
    use std::sync::{Mutex, mpsc};

    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let (runtime, fake, app) = connected_with(
        true,
        move |request, _| {
            if request["action"] == "apply_review" {
                entered.send(()).unwrap();
                waiting
                    .lock()
                    .unwrap()
                    .recv_timeout(crate::state::fake_daemon::PATIENCE)
                    .unwrap();
            }
            None
        },
        cx,
    );
    start_setup(&runtime, &app, cx);
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    click(window, "cutover-run");
    settle(window, |_| started.try_recv().is_ok());
    app.update(window, |app, cx| app.show(View::Board, cx));
    window.update(|_, cx| cutover::open(&app, cx));
    assert!(app.read_with(window, |app, _| app.cutover().mutating()));
    app.update(window, |app, cx| {
        app.show(View::Settings(Route::default()), cx);
    });
    release.send(()).unwrap();
    settle(window, |window| {
        app.read_with(window, |app, _| app.cutover().ran())
    });
    app.update(window, |app, cx| app.show(View::Board, cx));
    assert!(app.read_with(window, |app, _| app.cutover().ran()));
    window.update(|_, cx| cutover::open(&app, cx));
    assert!(app.read_with(window, |app, _| app.cutover().ran()));
    app.update(window, |app, cx| {
        app.show(View::Board, cx);
        app.show(View::Settings(Route::default()), cx);
    });
    window.run_until_parked();
    assert!(matches!(
        app.read_with(window, |app, _| app.view()),
        View::Settings(_)
    ));
    app.update(window, AppState::back);
    settle(window, |window| {
        app.read_with(window, |app, _| app.view() == View::Onboarding)
    });
    window.update(|_, cx| cutover::open(&app, cx));
    assert!(!app.read_with(window, |app, _| app.cutover().ran()));
}

/// Scan replies coming in under the palette leave its keyboard focus and Escape intact.
#[gpui::test]
fn scan_reply_keeps_palette_keyboard_focus(cx: &mut TestAppContext) {
    cx.update(|cx| {
        theme::init_with(Look::Ensemblr, cx);
        crate::command::keys::bind(cx);
    });
    let app = cx.new(|_| AppState::offline());
    let layout = cx.new(|_| Layout::in_memory());
    let mut scanning = CutoverModel::default();
    scanning.begin_scan("/fixtures/old".into());
    app.update(cx, |app, cx| app.set_cutover_fixture(scanning, cx));
    let window = open_dialog_window(&app, &layout, cx);
    window.update(|window, cx| {
        window.activate_window();
        Prefs::offline(&app, cx);
        crate::ui::palette::open(&app, &layout, window, cx);
    });
    window.run_until_parked();
    let field = window.update(|window, cx| window.focused(cx));
    app.update(window, |app, cx| {
        app.set_cutover_fixture(scanned(Ok(empty_plan())), cx);
    });
    window.run_until_parked();
    window.simulate_input("rename");
    assert_eq!(window.update(|window, cx| window.focused(cx)), field);
    window.simulate_keystrokes("escape");
    assert!(!window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(app.read_with(window, |app, _| app.view()), View::Cutover);
}

/// A different root waits behind the palette, then gets its own confirmation.
#[gpui::test]
fn replacement_offer_waits_for_the_dialog_to_close(cx: &mut TestAppContext) {
    let claims = AtomicUsize::new(0);
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, plan| {
            if request["action"] == "claim" && claims.fetch_add(1, Ordering::Relaxed) == 1 {
                let mut response = cutover_answer(request, true, plan);
                response["ok"]["claim"]["token"] = json!("second-root");
                response["ok"]["claim"]["offer"]["suggested_root"] = json!("/fixtures/second");
                return Some(response);
            }
            None
        },
        cx,
    );
    let layout = cx.new(|_| Layout::in_memory());
    let window = open_dialog_window(&app, &layout, cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    window.update(|window, cx| {
        window.activate_window();
        Prefs::offline(&app, cx);
        crate::ui::palette::open(&app, &layout, window, cx);
    });
    fake.drop_connections();
    settle(window, |_| fake.requests("subscribe_config").len() == 2);
    for _ in 0..4 {
        window.update(gpui::Window::simulate_next_frame);
        window.run_until_parked();
    }
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(
        fake.requests("cutover").len(),
        3,
        "only the two claims and the first acknowledgement"
    );
    window.update(gpui_component::WindowExt::close_dialog);
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|req| req["token"] == "second-root")
    });
    assert!(app.read_with(window, |app, _| {
        app.cutover()
            .root()
            .is_some_and(|(path, _)| path == std::path::Path::new("/fixtures/second"))
    }));
}

/// Opens a Main window with the component Root required by dialogs.
fn open_dialog_window<'a>(
    app: &gpui::Entity<AppState>,
    layout: &gpui::Entity<Layout>,
    cx: &'a mut TestAppContext,
) -> &'a mut gpui::VisualTestContext {
    let shown = app.clone();
    let sizing = layout.clone();
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|cx| MainWindow::new(shown, sizing, Chrome::of(window), window, cx));
        gpui::base::Root::new(body, window, cx)
    });
    window
}

/// A different environment root is loaded and needs confirmation after a refusal.
#[gpui::test]
fn environment_root_change_reloads_the_configured_folder(cx: &mut TestAppContext) {
    let refused = std::sync::atomic::AtomicBool::new(false);
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, _| {
            if request["action"] == "review" {
                refused.store(true, Ordering::Relaxed);
                return Some(json!({"err": {"code":"root_from_environment"}}));
            }
            if request["type"] == "subscribe_config" && refused.load(Ordering::Relaxed) {
                let mut snapshot = config_snapshot(None);
                snapshot["ok"]["snapshot"]["root"]["source"] = json!("environment");
                return Some(snapshot);
            }
            None
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        app.read_with(window, |app, _| {
            app.cutover().root().is_some_and(|(path, fixed)| {
                fixed && path == std::path::Path::new("/home/sam/Ensemblr")
            })
        })
    });
}

/// Both region shortcuts stay in the review and Escape restores the Main window.
#[gpui::test]
fn region_shortcuts_keep_review_keys_working(cx: &mut TestAppContext) {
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
    let review = review_focus.clone().unwrap();
    let mut inside = false;
    for _ in 0..12 {
        window.update(gpui::Window::focus_next);
        window.run_until_parked();
        inside = window
            .update(|window, cx| review.contains_focused(window, cx) && !review.is_focused(window));
        if inside {
            break;
        }
    }
    assert!(inside, "a review control has the keyboard");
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

/// A replacement offer stays visible with a retry when its Settings request times out.
///
/// The replacement's Settings read is held until the replacement shows, which
/// it does only once that read has timed out.
#[gpui::test]
fn replacement_offer_displays_its_folder_after_settings_timeout(cx: &mut TestAppContext) {
    let reads = AtomicUsize::new(0);
    let (release, hold) = crate::state::fake_daemon::gate();
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, plan| {
            if request["type"] == "subscribe_config" && reads.fetch_add(1, Ordering::Relaxed) == 1 {
                hold();
            }
            if request["action"] == "claim" && reads.load(Ordering::Relaxed) > 0 {
                let mut answer = cutover_answer(request, true, plan);
                answer["ok"]["claim"]["token"] = json!("second-root");
                answer["ok"]["claim"]["offer"]["suggested_root"] = json!("/fixtures/second");
                return Some(answer);
            }
            if request["action"] == "review" && request["confirmed_root"].is_null() {
                return Some(json!({"ok": {"type":"cutover", "result":"choose_root",
                    "suggested_root":"/fixtures/second"}}));
            }
            None
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    fake.drop_connections();
    settle(window, |window| {
        window.debug_bounds("cutover-check-again").is_some()
    });
    assert!(window.debug_bounds("cutover-root-path").is_some());
    assert!(app.read_with(window, |app, _| app.cutover().failure().is_some()));
    assert!(
        !fake
            .requests("cutover")
            .iter()
            .any(|req| req["token"] == "second-root")
    );
    settle(window, |window| {
        app.read_with(window, |app, _| {
            app.cutover()
                .root()
                .is_some_and(|(root, _)| root.ends_with("second"))
        })
    });
    drop(release);
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|req| req["token"] == "second-root")
    });
    click(window, "cutover-check-again");
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
}

/// A restart that fixes the displayed folder invalidates the already-reviewed plan.
#[gpui::test]
fn matching_offer_reconfirms_when_the_environment_fixes_the_folder(cx: &mut TestAppContext) {
    let claims = AtomicUsize::new(0);
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, plan| {
            if request["action"] == "claim" && claims.fetch_add(1, Ordering::Relaxed) > 0 {
                let mut answer = cutover_answer(request, true, plan);
                answer["ok"]["claim"]["token"] = json!("fixed");
                return Some(answer);
            }
            if request["type"] == "subscribe_config" && claims.load(Ordering::Relaxed) > 1 {
                let mut snapshot = config_snapshot(None);
                snapshot["ok"]["snapshot"]["root"]["source"] = json!("environment");
                snapshot["ok"]["snapshot"]["root"]["path"] = json!("/home/p/Ensemblr");
                return Some(snapshot);
            }
            None
        },
        cx,
    );
    let window = open_window(app, cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    fake.drop_connections();
    settle(window, |_| {
        fake.requests("cutover")
            .iter()
            .any(|req| req["token"] == "fixed")
    });
    assert!(window.debug_bounds("cutover-confirm-root").is_some());
    assert!(window.debug_bounds("cutover-change-root").is_none());
}

/// The original offer still matches after picking another folder or dismissing that visit.
#[gpui::test]
fn a_picked_folder_does_not_forget_the_original_offer(cx: &mut TestAppContext) {
    for dismissed in [false, true] {
        let claims = AtomicUsize::new(0);
        let (_runtime, fake, app) = connected_with(
            true,
            move |request, plan| {
                if request["action"] == "claim" && claims.fetch_add(1, Ordering::Relaxed) > 0 {
                    let mut answer = cutover_answer(request, true, plan);
                    answer["ok"]["claim"]["token"] = json!("original");
                    return Some(answer);
                }
                None
            },
            cx,
        );
        let window = open_window(app.clone(), cx);
        settle(window, |_| fake.requests("cutover").len() == 2);
        click(window, "cutover-change-root");
        window.simulate_path_prompt_response(|_| Some(vec!["/fixtures/picked".into()]));
        window.run_until_parked();
        assert!(app.read_with(window, |app, _| {
            app.cutover().root().unwrap().0.ends_with("picked")
        }));
        if dismissed {
            click(window, "cutover-close");
        }
        fake.drop_connections();
        settle(window, |_| {
            fake.requests("cutover")
                .iter()
                .any(|req| req["token"] == "original")
        });
        app.read_with(window, |app, _| {
            assert_eq!(app.view() == View::Cutover, !dismissed);
            if !dismissed {
                assert!(app.cutover().root().unwrap().0.ends_with("picked"));
            }
        });
    }
}

/// Permanent decline drops a replacement waiting behind a failed Apply and ignores later offers.
#[gpui::test]
fn permanent_decline_ends_automatic_offers_for_this_run(cx: &mut TestAppContext) {
    let claims = AtomicUsize::new(0);
    let (_runtime, fake, app) = connected_with(
        true,
        move |request, plan| match request["action"].as_str() {
            Some("claim") if claims.fetch_add(1, Ordering::Relaxed) > 0 => {
                let mut answer = cutover_answer(request, true, plan);
                answer["ok"]["claim"]["token"] = json!("second-root");
                answer["ok"]["claim"]["offer"]["suggested_root"] = json!("/fixtures/second");
                Some(answer)
            }
            Some("apply_review") => Some(json!({"err":{"code":"internal"}})),
            Some("review") if request["confirmed_root"].is_null() => {
                Some(json!({"ok": {"type":"cutover", "result":"choose_root",
                    "suggested_root":"/fixtures/manual"}}))
            }
            _ => None,
        },
        cx,
    );
    let window = open_window(app.clone(), cx);
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    click(window, "cutover-run");
    settle(window, |window| {
        window.debug_bounds("cutover-check-again").is_some()
    });
    fake.drop_connections();
    settle(window, |_| fake.requests("subscribe_config").len() == 2);
    click(window, "cutover-decline");
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-decline").is_some()
    });
    click(window, "cutover-confirm-decline");
    settle(window, |window| {
        app.read_with(window, |app, _| app.view() != View::Cutover)
    });
    let connection = app.read_with(window, |app, _| app.cutover_connection());
    fake.drop_connections();
    settle(window, |window| {
        app.read_with(window, |app, _| {
            app.cutover_connection().is_some() && app.cutover_connection() != connection
        })
    });
    for _ in 0..10 {
        window.update(gpui::Window::simulate_next_frame);
        window.run_until_parked();
    }
    assert_eq!(
        fake.requests("cutover")
            .iter()
            .filter(|req| req["action"] == "claim")
            .count(),
        2
    );
    assert!(
        !fake
            .requests("cutover")
            .iter()
            .any(|req| req["token"] == "second-root")
    );
    assert_ne!(app.read_with(window, |app, _| app.view()), View::Cutover);
    window.update(|_, cx| cutover::open(&app, cx));
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
}
