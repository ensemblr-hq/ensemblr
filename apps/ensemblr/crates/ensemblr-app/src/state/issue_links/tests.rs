use ensemblr_client::integrations::IntegrationsInfo;
use ensemblr_core::integrations::LinearAccountId;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::*;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, overview, subscribed, wait_until};

/// Returns the answer to one account's list, or a refusal for account 2.
fn listed(request: &Value) -> Value {
    if account_of(request) == Some(2) {
        return json!({"err": {"code": "integrations", "problem": "linear_unreachable"}});
    }
    json!({"ok": {
        "type": "integrations", "integrations": "linear_metadata", "metadata": {
            "account": request["account"],
            "viewer": {"id": "me", "name": "Me"},
            "teams": [{"id": "team", "key": "ENG", "name": "Engineering", "states": []}],
            "users": [],
            "projects": [{"id": "next", "name": "Next"}],
            "labels": [],
        },
    }})
}

/// The number of the Linear account `request` names.
fn account_of(request: &Value) -> Option<u128> {
    serde_json::from_value::<TrackerAccountRef>(request["account"].clone())
        .ok()
        .and_then(|account| match account {
            TrackerAccountRef::Linear(id) => Some(id.uuid().as_u128()),
            TrackerAccountRef::Kaneo(_) => None,
        })
}

/// How many times `fake` was asked for the list of account `n`.
fn asked(fake: &FakeDaemon, n: u128) -> usize {
    fake.requests("integrations")
        .iter()
        .filter(|request| request["integrations"] == "linear_metadata")
        .filter(|request| account_of(request) == Some(n))
        .count()
}

/// Whether the list of account `n` among `lists` stands where `is` says.
fn stands(lists: &IssueLists, n: u128, is: impl Fn(&Listed) -> bool) -> bool {
    let account: TrackerAccountRef = LinearAccountId::from_uuid(uuid::Uuid::from_u128(n)).into();
    lists
        .accounts
        .iter()
        .flatten()
        .any(|held| held.account == account && is(&held.listed))
}

#[gpui::test]
fn one_failed_account_leaves_the_others_and_is_asked_again_only_on_retry(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(|request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("overview")) => overview(&[(1, "acme"), (2, "globex")], &[]),
            (_, Some("linear_metadata")) => listed(request),
            _ => done(),
        }
    });
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let lists = cx.new(|cx| IssueLists::new(app.clone(), Some(project_id(1)), cx));
    let settled = |cx: &TestAppContext| {
        lists.read_with(cx, |lists, _| {
            stands(lists, 1, |listed| matches!(listed, Listed::Ready { .. }))
                && stands(lists, 2, |listed| matches!(listed, Listed::Failed(_)))
        })
    };
    wait_until(cx, |cx| settled(cx));
    lists.read_with(cx, |lists, _| {
        let offers = lists.offers(LinkTracker::Linear);
        let names: Vec<String> = offers
            .choices()
            .into_iter()
            .map(|choice| choice.name)
            .collect();
        assert_eq!(names, ["Next", "Engineering"]);
        assert!(!offers.loading());
    });

    let info: IntegrationsInfo =
        serde_json::from_value(overview(&[(1, "acme"), (2, "globex")], &[])["ok"]["info"].clone())
            .expect("an overview");
    lists.update(cx, |lists, cx| lists.take(&info, cx));
    cx.run_until_parked();
    assert_eq!(
        (asked(&fake, 1), asked(&fake, 2)),
        (1, 1),
        "what the feed says asks no known account again"
    );

    lists.update(cx, IssueLists::retry);
    wait_until(cx, |cx| asked(&fake, 2) == 2 && settled(cx));
    assert_eq!(asked(&fake, 1), 1);
}
