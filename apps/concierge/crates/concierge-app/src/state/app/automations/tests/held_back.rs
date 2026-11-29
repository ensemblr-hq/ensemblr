//! While a Computer use session runs, the Automations the sidebar and the
//! editor would change, run or turn on stay as they are.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Entity, Task, TestAppContext};
use serde_json::json;

use super::{automation_id, connected, numbered, receipts, task};
use crate::model::grants::HELD_BACK;
use crate::state::app::AppState;
use crate::state::fake_daemon::{refused, wait_until};
use concierge_client::AutomationInfo;
use concierge_core::ProjectId;

/// Why `answer` was refused, if it was.
fn why<T>(answer: Option<Result<T, String>>) -> Option<String> {
    answer.and_then(Result::err)
}

/// What `ask` resolves to once the app has had its say.
fn resolved<T: 'static>(
    app: &Entity<AppState>,
    ask: impl FnOnce(&mut AppState, &mut Context<'_, AppState>) -> Task<Result<T, String>>,
    cx: &mut TestAppContext,
) -> Option<Result<T, String>> {
    let answer = Rc::new(RefCell::new(None));
    let sink = Rc::clone(&answer);
    app.update(cx, |app, cx| {
        let asked = ask(app, cx);
        cx.spawn(async move |_, _| *sink.borrow_mut() = Some(asked.await))
            .detach();
    });
    wait_until(cx, |_| answer.borrow().is_some());
    answer.take()
}

#[gpui::test]
fn while_a_session_runs_an_automation_is_not_saved_run_turned_on_renamed_or_moved(
    cx: &mut TestAppContext,
) {
    let off = AutomationInfo {
        enabled: false,
        ..numbered(2, "Invoices")
    };
    let turned_off = AutomationInfo {
        enabled: false,
        ..receipts()
    };
    let (app, fake, _runtime) = connected(
        vec![receipts(), off.clone()],
        move |request| match request["type"].as_str() {
            Some("set_automation_enabled") => {
                json!({"ok": {"type": "automation", "automation": turned_off}})
            }
            _ => refused("unsupported", "not in this test"),
        },
        cx,
    );
    app.update(cx, |app, cx| {
        app.set_computer_use_session(Some(task(1)), cx);
    });
    assert_eq!(
        why(resolved(
            &app,
            |app, cx| app.save_automation(None, receipts().spec, None, None, cx),
            cx
        )),
        Some(HELD_BACK.to_string())
    );
    assert_eq!(
        why(resolved(
            &app,
            |app, cx| app.save_automation(Some(automation_id()), receipts().spec, None, None, cx),
            cx
        )),
        Some(HELD_BACK.to_string())
    );
    assert_eq!(
        why(resolved(
            &app,
            |app, cx| app.run_automation_now(automation_id(), cx),
            cx
        )),
        Some(HELD_BACK.to_string())
    );
    assert_eq!(
        why(resolved(
            &app,
            |app, cx| app.set_automation_enabled(off.id, true, cx),
            cx
        )),
        Some(HELD_BACK.to_string())
    );

    // The sidebar's rename and move show why, and change nothing.
    app.update(cx, |app, cx| {
        app.rename_automation(automation_id(), "Receipts 2026".to_owned(), cx);
    });
    app.read_with(cx, |app, _| {
        assert_eq!(app.error(), Some(HELD_BACK.get()));
        assert_eq!(
            app.automations().get(automation_id()).unwrap().spec.name,
            "Receipts"
        );
    });
    app.update(cx, AppState::dismiss_error);
    app.update(cx, |app, cx| {
        app.move_automation(
            automation_id(),
            Some(
                "0190f0e2-6c1e-7b1a-9f00-0000000000bb"
                    .parse::<ProjectId>()
                    .unwrap(),
            ),
            cx,
        );
    });
    app.read_with(cx, |app, _| {
        assert_eq!(app.error(), Some(HELD_BACK.get()));
        assert_eq!(
            app.automations().get(automation_id()).unwrap().spec.project,
            None
        );
    });
    assert_eq!(fake.requests("create_automation").len(), 0);
    assert_eq!(fake.requests("update_automation").len(), 0);
    assert_eq!(fake.requests("run_automation_now").len(), 0);
    assert_eq!(fake.requests("set_automation_enabled").len(), 0);

    // Turning one off stays possible.
    let switched = resolved(
        &app,
        |app, cx| app.set_automation_enabled(automation_id(), false, cx),
        cx,
    );
    assert!(switched.is_some_and(|switched| switched.is_ok_and(|info| !info.enabled)));
    assert_eq!(fake.requests("set_automation_enabled").len(), 1);
}
