use ensemblr_core::integrations::LinearAccountId;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::*;
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, gate, overview, subscribed, wait_until};

impl IssueLists {
    /// Makes `accounts` what is known, as answers would; one still on its way is
    /// dropped. The caller tells the views.
    pub(crate) fn show(&mut self, accounts: Vec<AccountList>) {
        self.asks.clear();
        self.accounts = Some(accounts);
    }
}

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

/// The lists for Project 1 of `fake`, whose app and runtime come beside them:
/// both have to stay for as long as the lists are asked for.
fn lists_of(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (
    Entity<IssueLists>,
    Entity<AppState>,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let lists = cx.new(|cx| IssueLists::new(app.clone(), Some(project_id(1)), cx));
    (lists, app, runtime)
}

/// The info in an overview of the Linear accounts `linear`.
fn info(linear: &[(u128, &str)]) -> Value {
    overview(linear, &[])["ok"]["info"].clone()
}

/// The names of what `lists` offers of Linear, in order.
fn names(lists: &IssueLists) -> Vec<String> {
    let choices = lists.offers(LinkTracker::Linear).choices();
    choices.into_iter().map(|choice| choice.name).collect()
}

#[gpui::test]
fn one_failed_account_leaves_the_others_and_is_asked_again_only_on_retry(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("subscribe")) => overview(&[(1, "acme"), (2, "globex")], &[]),
            (_, Some("linear_metadata")) => listed(request),
            _ => done(),
        }
    });
    let (lists, _app, _runtime) = lists_of(&fake, cx);
    let settled = |cx: &TestAppContext| {
        lists.read_with(cx, |lists, _| {
            stands(lists, 1, |listed| matches!(listed, Listed::Ready { .. }))
                && stands(lists, 2, |listed| matches!(listed, Listed::Failed(_)))
        })
    };
    wait_until(cx, |cx| settled(cx));
    lists.read_with(cx, |lists, _| {
        assert_eq!(names(lists), ["Next", "Engineering"]);
        assert!(!lists.offers(LinkTracker::Linear).loading());
    });

    fake.integrations_changed(&info(&[(1, "acme"), (2, "globex")]));
    wait_until(cx, |_| asked(&fake, 1) == 2);
    assert_eq!(asked(&fake, 2), 1, "its failure may be what the feed says");

    lists.update(cx, IssueLists::retry);
    wait_until(cx, |cx| asked(&fake, 2) == 2 && settled(cx));
}

#[gpui::test]
fn what_an_account_lists_is_read_again_when_the_feed_speaks_and_stays_meanwhile(
    cx: &mut TestAppContext,
) {
    let (release, hold) = gate();
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("subscribe")) => overview(&[(1, "acme")], &[]),
            (_, Some("linear_metadata")) => {
                hold();
                listed(request)
            }
            _ => done(),
        }
    });
    let (lists, _app, _runtime) = lists_of(&fake, cx);
    release.send(()).expect("the fake waits");
    wait_until(cx, |cx| {
        lists.read_with(cx, |lists, _| !names(lists).is_empty())
    });

    fake.integrations_changed(&info(&[(1, "acme")]));
    wait_until(cx, |_| asked(&fake, 1) == 2);

    lists.read_with(cx, |lists, _| {
        assert_eq!(names(lists), ["Next", "Engineering"], "the answer is out");
    });
}

#[gpui::test]
fn an_answer_from_before_an_account_needed_another_sign_in_is_dropped(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => {
                subscribed(&json!([project(1, "web")]), &json!([]))
            }
            (_, Some("subscribe")) => overview(&[(1, "acme"), (3, "initech")], &[]),
            (_, Some("linear_metadata")) => {
                if account_of(request) == Some(1) {
                    hold();
                }
                listed(request)
            }
            _ => done(),
        }
    });
    let (lists, _app, _runtime) = lists_of(&fake, cx);
    wait_until(cx, |_| asked(&fake, 1) == 1);

    let mut lapsed = info(&[(1, "acme"), (3, "initech")]);
    lapsed["linear"][0]["state"] = json!("reconnect_required");
    fake.integrations_changed(&lapsed);
    wait_until(cx, |cx| {
        lists.read_with(cx, |lists, _| {
            stands(lists, 1, |listed| *listed == Listed::Reconnect)
        })
    });
    drop(release);

    wait_until(cx, |cx| {
        lists.read_with(cx, |lists, _| {
            stands(lists, 3, |listed| matches!(listed, Listed::Ready { .. }))
        })
    });
    lists.read_with(cx, |lists, _| {
        assert!(stands(lists, 1, |listed| *listed == Listed::Reconnect));
    });
}
