use std::sync::{Arc, Mutex, PoisonError};

use concierge_core::AccountId;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::model::account::Action;
use crate::runtime::{self, Io};
use crate::state::account::AccountModel;
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

const SERVER: &str = "https://sync.example.com";
const ACCOUNT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
const KEY: &str = "ABCD-EFGH-JKMN-PQRS-TVWX-YZ23-4567-89AB";
const FINGERPRINT: &str = "3f9a 1c07 b2e4 88d1 0a5e 77c2 e910 4b6d";

fn account() -> AccountId {
    ACCOUNT.parse().unwrap()
}

fn code_sent(new_account: bool) -> Value {
    json!({
        "accounts": [],
        "signing_in": {
            "server": SERVER,
            "email": "ada@example.com",
            "new_account": new_account,
            "expires_at": 9_999_999,
        },
        "notice": null,
    })
}

fn signed_in() -> Value {
    json!({
        "accounts": [{
            "account": ACCOUNT,
            "server": SERVER,
            "email": "ada@example.com",
            "machines": [],
            "problem": null,
        }],
        "signing_in": null,
        "notice": null,
    })
}

fn keys(locked: bool, recovery_key: Option<&str>) -> Value {
    json!([{
        "account": ACCOUNT,
        "fingerprint": FINGERPRINT,
        "locked": locked,
        "recovery_key": recovery_key,
    }])
}

/// What the fake daemon holds: the status and the keys.
struct Held {
    status: Value,
    keys: Value,
}

/// A daemon that moves the status and the keys the way the real one does.
/// "123456" is the code that works. A sign-in with [`KEY`] opens the
/// Account, one without a key leaves it locked, and a new Account comes
/// with a Recovery key to show.
fn daemon(status: Value, start_keys: Value) -> FakeDaemon {
    let held = Arc::new(Mutex::new(Held {
        status,
        keys: start_keys,
    }));
    FakeDaemon::start(move |request| {
        let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
        let accounts = |held: &Held| json!({"ok": {"type": "accounts", "status": held.status}});
        let answer_keys = |held: &Held| json!({"ok": {"type": "account_keys", "keys": held.keys}});
        match (request["type"].as_str(), request["action"].as_str()) {
            (Some("accounts"), _) => accounts(&held),
            (Some("sign_in_account"), _) => {
                let new_account = held.status["signing_in"]["new_account"] == true;
                held.status = signed_in();
                held.keys = if new_account {
                    keys(false, Some(KEY))
                } else {
                    keys(true, None)
                };
                accounts(&held)
            }
            (Some("account_key"), Some("sign_in_account_with_key")) => {
                held.status = signed_in();
                held.keys = keys(request["recovery_key"] != KEY, None);
                accounts(&held)
            }
            (Some("account_key"), Some("account_keys")) => answer_keys(&held),
            (Some("account_key"), Some("unlock_account")) => {
                if request["recovery_key"] != KEY {
                    return refused(
                        "invalid_request",
                        "That Recovery key doesn't open this Account's key.",
                    );
                }
                held.keys = keys(false, None);
                answer_keys(&held)
            }
            (Some("account_key"), Some("recovery_key_seen")) => {
                held.keys = keys(false, None);
                answer_keys(&held)
            }
            (Some("account_key"), Some("new_recovery_key")) => {
                held.keys = keys(false, Some(KEY));
                answer_keys(&held)
            }
            _ => refused("unsupported", "not in this test"),
        }
    })
}

/// The model reading from `fake`, with the app connected to it.
fn loaded(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<AccountModel>, Runtime) {
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
    });
    let model = cx.new(|cx| AccountModel::new(app, cx));
    settled(&model, cx);
    (model, runtime)
}

/// Waits for the request on its way and for any read after it.
fn settled(model: &Entity<AccountModel>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model.status().is_some() && model.busy().is_none() && !model.is_reading()
        })
    });
}

fn key_requests(fake: &FakeDaemon, action: &str) -> Vec<Value> {
    fake.requests("account_key")
        .into_iter()
        .filter(|request| request["action"] == action)
        .collect()
}

/// Signs in with the code that works and `key` typed in the Recovery key
/// field.
fn signed_in_with(
    fake: &FakeDaemon,
    key: &str,
    cx: &mut TestAppContext,
) -> (Entity<AccountModel>, Runtime) {
    let (model, runtime) = loaded(fake, cx);
    model.update(cx, |model, cx| {
        model.set_code("123456".to_owned(), cx);
        model.set_recovery_key(key.to_owned(), cx);
        model.sign_in(cx);
    });
    settled(&model, cx);
    (model, runtime)
}

#[gpui::test]
fn signing_in_to_an_account_that_exists_sends_its_recovery_key(cx: &mut TestAppContext) {
    let fake = daemon(code_sent(false), json!([]));
    let (model, _runtime) = signed_in_with(&fake, &format!("  {KEY} "), cx);

    let sent = key_requests(&fake, "sign_in_account_with_key");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["code"], "123456");
    assert_eq!(sent[0]["recovery_key"], KEY);
    assert_eq!(fake.requests("sign_in_account"), Vec::<Value>::new());
    model.read_with(cx, |model, _| {
        assert!(!model.is_locked(account()));
        // The step is over, so what was typed is gone.
        assert_eq!(model.recovery_key(), "");
    });
}

#[gpui::test]
fn a_wrong_recovery_key_signs_in_without_the_accounts_key(cx: &mut TestAppContext) {
    let fake = daemon(code_sent(false), json!([]));
    let (model, _runtime) = signed_in_with(&fake, "WXYZ-WXYZ", cx);

    model.read_with(cx, |model, _| {
        assert!(model.is_locked(account()));
        assert_eq!(model.waiting_key(), None);
    });
}

#[gpui::test]
fn a_new_account_signs_in_with_the_code_alone(cx: &mut TestAppContext) {
    let fake = daemon(code_sent(true), json!([]));
    // A key typed before the step changed to a new Account isn't sent.
    let (model, _runtime) = signed_in_with(&fake, KEY, cx);

    assert_eq!(fake.requests("sign_in_account").len(), 1);
    assert_eq!(
        key_requests(&fake, "sign_in_account_with_key"),
        Vec::<Value>::new()
    );
    model.read_with(cx, |model, _| {
        assert_eq!(model.waiting_key(), Some((account(), KEY)));
        assert!(!model.waiting_key_replaced());
    });
}

#[gpui::test]
fn the_recovery_key_stays_until_the_user_says_they_kept_it(cx: &mut TestAppContext) {
    let fake = daemon(code_sent(true), json!([]));
    let (model, _runtime) = signed_in_with(&fake, "", cx);

    // Done does nothing until the box is ticked.
    model.update(cx, AccountModel::finish_key);
    settled(&model, cx);
    assert_eq!(
        key_requests(&fake, "recovery_key_seen"),
        Vec::<Value>::new()
    );
    model.read_with(cx, |model, _| assert!(!model.can_finish_key()));

    model.update(cx, |model, cx| model.set_key_kept(true, cx));
    model.read_with(cx, |model, _| assert!(model.can_finish_key()));
    model.update(cx, AccountModel::finish_key);
    settled(&model, cx);

    let seen = key_requests(&fake, "recovery_key_seen");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0]["account"], ACCOUNT);
    model.read_with(cx, |model, _| {
        assert_eq!(model.waiting_key(), None);
        assert!(!model.key_kept());
    });
}

#[gpui::test]
fn a_refused_unlock_shows_on_its_card_until_the_key_is_typed_again(cx: &mut TestAppContext) {
    let fake = daemon(signed_in(), keys(true, None));
    let (model, _runtime) = loaded(&fake, cx);
    model.read_with(cx, |model, _| {
        assert!(model.is_locked(account()));
        assert!(!model.can_unlock(account()));
    });

    model.update(cx, |model, cx| {
        model.set_unlock_draft(account(), "WXYZ-WXYZ".to_owned(), cx);
        model.unlock(account(), cx);
    });
    settled(&model, cx);
    model.read_with(cx, |model, _| {
        let failed = model.key_failure(account()).expect("the refusal shows");
        assert_eq!(failed.action, Action::Unlock(account()));
        assert_eq!(
            failed.message,
            "That Recovery key doesn't open this Account's key."
        );
        assert!(model.is_locked(account()));
    });

    model.update(cx, |model, cx| {
        model.set_unlock_draft(account(), KEY.to_owned(), cx);
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.key_failure(account()), None);
    });
    model.update(cx, |model, cx| model.unlock(account(), cx));
    settled(&model, cx);

    model.read_with(cx, |model, _| {
        assert!(!model.is_locked(account()));
        assert_eq!(model.unlock_draft(account()), "");
        assert_eq!(model.failure(), None);
    });
    // Unlocking changes how the Account syncs, so the status is read again.
    assert!(fake.requests("accounts").len() >= 3);
}

#[gpui::test]
fn a_new_recovery_key_shows_as_replacing_the_old_one(cx: &mut TestAppContext) {
    let fake = daemon(signed_in(), keys(false, None));
    let (model, _runtime) = loaded(&fake, cx);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.key_of(account()).map(|key| key.fingerprint.as_str()),
            Some(FINGERPRINT)
        );
    });

    model.update(cx, |model, cx| model.new_recovery_key(account(), cx));
    settled(&model, cx);

    assert_eq!(key_requests(&fake, "new_recovery_key").len(), 1);
    model.read_with(cx, |model, _| {
        assert_eq!(model.waiting_key(), Some((account(), KEY)));
        assert!(model.waiting_key_replaced());
        assert!(!model.key_kept());
    });
}

#[gpui::test]
fn a_daemon_without_keys_still_shows_the_accounts(cx: &mut TestAppContext) {
    let status = Arc::new(signed_in());
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("accounts") => json!({"ok": {"type": "accounts", "status": *status}}),
        _ => refused("unsupported", "this daemon doesn't know the request"),
    });
    let (model, _runtime) = loaded(&fake, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(model.status().map(|status| status.accounts.len()), Some(1));
        assert_eq!(model.key_of(account()), None);
        assert!(!model.is_locked(account()));
    });
}
