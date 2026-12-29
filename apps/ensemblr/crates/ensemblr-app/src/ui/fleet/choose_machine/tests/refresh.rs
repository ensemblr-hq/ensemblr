//! Which repositories' details the dialog refreshes, and that a refused
//! refresh costs only that.

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::{
    HERE, audit, declaring, holding, hosting, list_of, overview, read, rig, shown, to_json,
};
use crate::model::automation_machines::scope::Scope;
use crate::model::workspaces::testing::project_id;
use crate::state::fake_daemon::{FakeDaemon, gate, wait_until};
use crate::ui::fleet::choose_machine::work::SURVEY_DEADLINE;
use crate::ui::fleet::choose_machine::{ChooseMachine, Loaded};
use ensemblr_client::AutomationList;

/// Project `n`'s list of one pickup whose repository was never read.
fn cold(n: u128) -> AutomationList {
    let mut pickup = audit(AutomationState::Off);
    pickup.action = Action::Pickup {
        issues: "Ready".to_owned(),
        prompt: "Handle it".to_owned(),
        max_active: PickupLimit::DEFAULT,
        batch: false,
    };
    list_of(n, vec![pickup])
}

/// A daemon holding `website` and `docs`, both cold, that refuses to refresh
/// either of them.
fn refusing_refreshes() -> FakeDaemon {
    let lists = overview(&[cold(1), cold(2)]);
    holding(&["website", "docs"], move |request| {
        match request["op"].as_str() {
            Some("host") => hosting(None),
            Some("refresh") => json!({"err": {"code": "automation", "problem": "store_failed"}}),
            _ => lists.clone(),
        }
    })
}

#[gpui::test]
fn a_repository_the_choice_does_not_move_is_not_refreshed(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let rig = rig(
        refusing_refreshes(),
        declaring(AutomationState::Off, false),
        &[],
        cx,
    );
    let app = rig.app.clone();
    let scope = Scope::one("github.com/acme/docs".to_owned(), false);
    let dialog = cx.new(|cx| ChooseMachine::new(app, HERE, scope, cx));

    wait_until(cx, |cx| {
        dialog.read_with(cx, |dialog, _| !matches!(dialog.loaded, Loaded::Reading))
    });

    let refreshed: Vec<Value> = rig
        .own
        .requests("automation")
        .into_iter()
        .filter(|request| request["op"] == "refresh")
        .map(|request| request["project"].clone())
        .collect();
    assert_eq!(refreshed, [to_json(project_id(2))]);
}

#[gpui::test]
fn a_refused_refresh_keeps_the_cached_list_and_the_plan_is_shown(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let rig = rig(
        refusing_refreshes(),
        declaring(AutomationState::Off, false),
        &[],
        cx,
    );

    let dialog = read(&rig, HERE, cx);

    assert_eq!(shown(&dialog, cx).offers.len(), 2);
}

#[gpui::test]
fn details_that_are_late_leave_the_cached_list_at_the_deadline(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (_never, hold) = gate();
    let lists = overview(&[cold(1)]);
    let own = holding(&["website"], move |request| match request["op"].as_str() {
        Some("host") => hosting(None),
        Some("refresh") => {
            hold();
            json!({"err": {"code": "automation", "problem": "store_failed"}})
        }
        _ => lists.clone(),
    });
    let rig = rig(own, declaring(AutomationState::Off, false), &[], cx);
    let app = rig.app.clone();
    let dialog = cx.new(|cx| ChooseMachine::new(app, HERE, Scope::Default, cx));
    wait_until(cx, |cx| {
        dialog.read_with(cx, |dialog, _| dialog.answered == 2)
    });

    cx.executor().advance_clock(SURVEY_DEADLINE);
    cx.run_until_parked();

    assert_eq!(shown(&dialog, cx).offers.len(), 1);
}
