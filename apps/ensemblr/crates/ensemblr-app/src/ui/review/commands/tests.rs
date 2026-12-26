use ensemblr_core::review::pr::PrPill;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};

use crate::command::review::ReviewCommand;
use crate::model::workspaces::testing::workspace;
use crate::state::fake_daemon::{FakeDaemon, wait_until};
use crate::state::review::ReviewState;
use crate::ui::review::fixtures;
use crate::ui::review::tests::connected_with;

/// The daemon's answer to a review `request`: the review subscription
/// opens, `checks` answers a Checks one, and the rest is refused.
fn answer(request: &Value, checks: Option<&Value>) -> Value {
    match (request["review"].as_str(), checks) {
        (Some("subscribe_review"), _) => json!({"ok": {
            "type": "review",
            "review": "review_subscribed",
            "view": {
                "comments": [],
                "github": {"threads": [], "fetched_at": null, "failure": null},
                "todos": [],
            },
        }}),
        (Some("subscribe_checks"), Some(checks)) => {
            json!({"ok": {"type": "review", "review": "checks_subscribed", "checks": checks}})
        }
        _ => json!({"err": {"code": "unsupported"}}),
    }
}

/// Runs `command` on a review whose daemon answers Checks with `checks`,
/// in a new window of `cx` that shows toasts, and waits for one. Returns
/// the daemon, the runtime and the window.
fn toasted(
    command: ReviewCommand,
    checks: Option<Value>,
    cx: &mut TestAppContext,
) -> (FakeDaemon, tokio::runtime::Runtime, &mut VisualTestContext) {
    let summary = workspace(1, 1, "Review the diff");
    let (fake, runtime, review): (_, _, Entity<ReviewState>) =
        connected_with(cx, summary, move |request| answer(request, checks.as_ref()));
    cx.run_until_parked();
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.update(|window, cx| super::run(command, &review, window, cx));
    let handle = window.update(|window, _| window.window_handle());
    wait_until(window, |cx| {
        cx.update_window(handle, |_, window, cx| window.notifications(cx).len() == 1)
            .expect("the window stays")
    });
    (fake, runtime, window)
}

#[gpui::test]
fn resolve_conflicts_says_why_it_was_refused(cx: &mut TestAppContext) {
    toasted(ReviewCommand::ResolveConflicts, None, cx);
}

#[gpui::test]
fn fix_errors_says_why_it_was_refused(cx: &mut TestAppContext) {
    toasted(ReviewCommand::FixErrors, None, cx);
}

#[gpui::test]
fn fix_errors_after_a_failed_refresh_asks_no_agent(cx: &mut TestAppContext) {
    let mut stale = fixtures::checks(PrPill::Failing);
    stale.failure = fixtures::refresh_failed().failure;
    let stale = serde_json::to_value(stale).expect("it serialises");
    let (fake, _runtime, window) = toasted(ReviewCommand::FixErrors, Some(stale), cx);
    window.run_until_parked();
    assert!(
        fake.requests("review")
            .iter()
            .all(|request| request["review"] != "send_action")
    );
}

#[gpui::test]
fn fix_errors_with_nothing_failing_any_more_asks_no_agent(cx: &mut TestAppContext) {
    let passing = serde_json::to_value(fixtures::checks(PrPill::Ready)).expect("it serialises");
    let (fake, _runtime, window) = toasted(ReviewCommand::FixErrors, Some(passing), cx);
    window.run_until_parked();
    assert!(
        fake.requests("review")
            .iter()
            .all(|request| request["review"] != "send_action")
    );
}
