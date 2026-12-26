use std::cell::Cell;
use std::rc::Rc;

use concierge_client::{AccountEntry, AccountMachine, AccountThing};
use concierge_core::{AccountChoice, AccountId};
use gpui::{AppContext as _, Entity, Task, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::{MoveModel, SignOutModel};
use crate::model::placement::MovedKind;
use crate::runtime::{self, Io};
use crate::state::account::AccountModel;
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

pub(crate) const HOME: &str = "0190f0e2-6c1e-7b1a-9f00-0000000007a1";
pub(crate) const WORK: &str = "0190f0e2-6c1e-7b1a-9f00-0000000007a2";

/// Returns the fixture Home Account id.
pub(crate) fn home() -> AccountId {
    HOME.parse().unwrap()
}

/// Returns an Account fixture for `account`, `email` and `machines`.
///
/// # Panics
/// Panics if `account` is not an Account id.
pub(crate) fn entry(account: &str, email: &str, machines: Vec<AccountMachine>) -> AccountEntry {
    AccountEntry {
        account: account.parse().unwrap(),
        server: format!("https://{}", email.split('@').nth(1).unwrap_or("x")),
        email: email.to_owned(),
        alias: None,
        machines,
        problem: None,
        sync: None,
        signed_out_elsewhere: false,
    }
}

/// Returns the fixture entry for this Machine.
pub(crate) fn this_machine() -> AccountMachine {
    AccountMachine {
        id: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
        name: "laptop".to_owned(),
        this: true,
        signed_in: 0,
        last_seen: 0,
    }
}

/// A daemon with two Skills, one in each Account, that moves anything but
/// what `refuse` names and signs out.
fn daemon(refuse: Option<&'static str>) -> FakeDaemon {
    FakeDaemon::start(move |request: &Value| match request["type"].as_str() {
        Some("list_skills") => json!({"ok": {"type": "skills", "skills": {
            "concierge": [
                {"name": "taxes", "description": "Taxes", "enabled": true, "account": HOME},
                {"name": "slides", "description": "Slides", "enabled": true, "account": WORK},
            ],
            "directory": "/data/skills",
            "harnesses": [],
        }}}),
        Some("move_to_account")
            if Some(request["thing"]["id"].as_str().unwrap_or("")) == refuse =>
        {
            refused("invalid_request", "Computer use is running in this Task.")
        }
        Some("move_to_account") => done(),
        Some("sign_out_account") => {
            json!({"ok": {"type": "accounts", "status": {"accounts": [], "signing_in": null}}})
        }
        _ => refused("unsupported", "not in this test"),
    })
}

/// Returns the app, its Accounts pane and I/O runtime, connected to `fake`
/// and signed in to both fixture Accounts, using `cx`.
///
/// # Panics
/// Panics if the runtime or fake client cannot start.
pub(crate) fn connected(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<AccountModel>, Runtime) {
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
        app.take_in_accounts(
            &[
                entry(HOME, "ada@home.example", Vec::new()),
                entry(WORK, "ada@work.example", Vec::new()),
            ],
            cx,
        );
    });
    let accounts = cx.new(|cx| AccountModel::new(app.clone(), cx));
    (app, accounts, runtime)
}

/// Whether `confirmed` answered that it went through.
fn finished(
    confirmed: Task<Result<bool, gpui::SharedString>>,
    cx: &mut TestAppContext,
) -> Rc<Cell<bool>> {
    let seen = Rc::new(Cell::new(false));
    let sink = Rc::clone(&seen);
    cx.update(|cx| {
        cx.spawn(async move |_| sink.set(confirmed.await.unwrap_or(false)))
            .detach();
    });
    seen
}

#[gpui::test]
fn on_its_last_machine_the_accounts_things_move_first_then_it_signs_out(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (app, accounts, _runtime) = connected(&fake, cx);
    let last = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &last, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });

    model.read_with(cx, |model, cx| {
        assert!(model.last_line().is_some());
        assert!(model.move_first(), "nothing would keep them otherwise");
        assert_eq!(
            model.target(),
            AccountChoice::Account(WORK.parse().unwrap())
        );
        assert_eq!(model.targets(cx).len(), 2);
        assert_eq!(model.leaving().unwrap().skills, 1);
    });
    let confirmed = model.update(cx, SignOutModel::confirm);
    let done = finished(confirmed, cx);
    wait_until(cx, |_| {
        done.get() && fake.requests("sign_out_account").len() == 1
    });

    let moved = fake.requests("move_to_account");
    assert_eq!(moved.len(), 1);
    assert_eq!(
        moved[0]["thing"],
        json!({"kind": "skill", "id": "taxes", "from": HOME})
    );
    assert_eq!(moved[0]["account"], json!(WORK));
    assert_eq!(fake.requests("sign_out_account").len(), 1);
}

#[gpui::test]
fn a_refused_move_stops_there_and_signs_nothing_out(cx: &mut TestAppContext) {
    let fake = daemon(Some("taxes"));
    let (app, accounts, _runtime) = connected(&fake, cx);
    let last = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &last, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });

    let confirmed = model.update(cx, SignOutModel::confirm);
    let outcome = Rc::new(std::cell::RefCell::new(None));
    let received = Rc::clone(&outcome);
    cx.update(|cx| {
        cx.spawn(async move |_| {
            received.replace(Some(confirmed.await));
        })
        .detach();
    });
    wait_until(cx, |_| outcome.borrow().is_some());
    assert_eq!(
        *outcome.borrow(),
        Some(Err("Computer use is running in this Task.".into()))
    );

    model.read_with(cx, |model, _| {
        assert!(model.was_refused());
        assert!(!model.is_running());
    });
    assert_eq!(fake.requests("sign_out_account").len(), 0);
}

#[gpui::test]
fn a_retry_after_a_refused_move_passes_over_what_already_moved(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some("list_skills") => json!({"ok": {"type": "skills", "skills": {
            "concierge": [
                {"name": "taxes", "description": "Taxes", "enabled": true, "account": HOME},
                {"name": "zines", "description": "Zines", "enabled": true, "account": HOME},
            ],
            "directory": "/data/skills",
            "harnesses": [],
        }}}),
        Some("move_to_account") if request["thing"]["id"] == "zines" => {
            refused("invalid_request", "Computer use is running in this Task.")
        }
        Some("move_to_account") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let last = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &last, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });

    for tries in [2, 3] {
        model.update(cx, SignOutModel::confirm).detach();
        wait_until(cx, |cx| {
            fake.requests("move_to_account").len() == tries
                && model.read_with(cx, |model, _| !model.is_running())
        });
    }

    let moved: Vec<Value> = fake
        .requests("move_to_account")
        .iter()
        .map(|request| request["thing"]["id"].clone())
        .collect();
    assert_eq!(moved, [json!("taxes"), json!("zines"), json!("zines")]);
}

#[gpui::test]
fn signing_out_without_moving_sends_no_move(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (app, accounts, _runtime) = connected(&fake, cx);
    let mut other = this_machine();
    other.this = false;
    let other_machines = entry(HOME, "ada@home.example", vec![this_machine(), other]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &other_machines, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });

    model.read_with(cx, |model, _| {
        assert!(model.last_line().is_none());
        assert!(!model.move_first(), "the server keeps them");
        assert_eq!(model.account(), home());
    });
    let confirmed = model.update(cx, SignOutModel::confirm);
    let done = finished(confirmed, cx);
    wait_until(cx, |_| {
        done.get() && fake.requests("sign_out_account").len() == 1
    });

    assert_eq!(fake.requests("move_to_account").len(), 0);
    assert_eq!(fake.requests("sign_out_account").len(), 1);
}

#[gpui::test]
fn a_move_shows_the_daemons_refusal_and_finishes_once_it_moved(cx: &mut TestAppContext) {
    let fake = daemon(Some("taxes"));
    let (app, _accounts, _runtime) = connected(&fake, cx);
    let skill = |name: &str, from: AccountChoice| AccountThing::Skill {
        id: name.to_owned(),
        from,
    };
    let refused = cx.new(|cx| {
        MoveModel::new(
            app.clone(),
            skill("taxes", AccountChoice::Account(home())),
            MovedKind::Skill,
            AccountChoice::Account(home()),
            cx,
        )
    });
    refused.update(cx, |model, cx| {
        model.set_target(AccountChoice::ThisMachineOnly, cx);
        model.confirm(cx).detach();
    });
    wait_until(cx, |cx| {
        refused.read_with(cx, |model, _| model.was_refused())
    });
    assert_eq!(
        fake.requests("move_to_account")[0]["account"],
        json!("this-machine")
    );

    let moving = cx.new(|cx| {
        MoveModel::new(
            app,
            skill("slides", AccountChoice::Account(WORK.parse().unwrap())),
            MovedKind::Skill,
            AccountChoice::Account(WORK.parse().unwrap()),
            cx,
        )
    });
    moving.read_with(cx, |model, cx| {
        assert_eq!(model.target(), AccountChoice::Account(home()));
        assert_eq!(model.targets(cx).len(), 2);
    });
    let confirmed = moving.update(cx, MoveModel::confirm);
    let done = finished(confirmed, cx);
    wait_until(cx, |_| done.get());
}

#[gpui::test]
fn unreadable_skills_stop_the_sign_out_instead_of_leaving_them_out(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some("list_skills") => refused("internal", "the Skills are unreadable"),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let last = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &last, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving_line().is_some())
    });

    model.read_with(cx, |model, _| {
        assert!(model.leaving().is_none(), "nothing was counted");
        assert!(model.leaving_line().unwrap().contains("Couldn't read"));
    });
    model.update(cx, SignOutModel::confirm).detach();
    assert_eq!(fake.requests("sign_out_account").len(), 0);
    assert_eq!(fake.requests("move_to_account").len(), 0);
}

#[gpui::test]
fn a_busy_accounts_pane_is_said_not_silently_skipped(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, accounts, _runtime) = connected(&fake, cx);
    accounts.update(cx, |model, cx| {
        model.set_default_account(AccountChoice::ThisMachineOnly, cx);
        assert!(
            !model.sign_out_this_machine(home(), cx),
            "a request is on its way, so the sign-out was not sent"
        );
    });
}

#[gpui::test]
fn an_unread_machine_list_warns_that_the_account_may_go(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (app, accounts, _runtime) = connected(&fake, cx);
    let unknown = entry(HOME, "ada@home.example", Vec::new());
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &unknown, cx));

    model.read_with(cx, |model, _| {
        assert!(model.last_line().is_some());
        assert!(
            !model.is_known_last(),
            "the label doesn't promise a deletion"
        );
        assert!(
            model
                .last_line()
                .unwrap()
                .contains("may be the Account's last")
        );
    });
}

#[gpui::test]
fn the_dialog_stays_open_and_shows_the_daemons_refusal_of_the_sign_out(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some("list_skills") => json!({"ok": {"type": "skills", "skills": {
            "concierge": [], "directory": "/data/skills", "harnesses": [],
        }}}),
        Some("sign_out_account") => refused("invalid_request", "3 changes aren't sent yet."),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let other = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &other, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });

    let confirmed = model.update(cx, SignOutModel::confirm);
    let done = finished(confirmed, cx);
    wait_until(cx, |cx| model.read_with(cx, |model, _| model.was_refused()));

    model.read_with(cx, |model, _| {
        assert!(model.was_refused());
        assert!(!model.is_running(), "it can be asked again");
    });
    assert!(!done.get(), "a refused sign-out doesn't close the dialog");
}

#[gpui::test]
fn a_refused_sign_out_after_the_moves_leaves_nothing_to_move(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some("list_skills") => json!({"ok": {"type": "skills", "skills": {
            "concierge": [
                {"name": "taxes", "description": "Taxes", "enabled": true, "account": HOME},
            ],
            "directory": "/data/skills",
            "harnesses": [],
        }}}),
        Some("move_to_account") => done(),
        Some("sign_out_account") => refused("invalid_request", "3 changes aren't sent yet."),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let last = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &last, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });
    let confirmed = model.update(cx, SignOutModel::confirm);
    let _done = finished(confirmed, cx);
    wait_until(cx, |cx| model.read_with(cx, |model, _| model.was_refused()));
    assert_eq!(fake.requests("move_to_account").len(), 1);
    model.read_with(cx, |model, _| {
        assert!(model.leaving().unwrap().is_empty());
    });
}

#[gpui::test]
fn a_confirmed_sign_out_survives_the_dialog_model_being_released(cx: &mut TestAppContext) {
    let (release, held) = std::sync::mpsc::channel();
    let held = std::sync::Mutex::new(held);
    let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = std::sync::Arc::clone(&order);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("list_skills") => json!({"ok": {"type": "skills", "skills": {
            "concierge": [
                {"name": "first", "description": "First", "enabled": true, "account": HOME},
                {"name": "second", "description": "Second", "enabled": true, "account": HOME},
            ],
            "directory": "/data/skills", "harnesses": [],
        }}}),
        Some("move_to_account") => {
            let id = request["thing"]["id"].as_str().expect("skill id");
            recorded.lock().expect("order lock").push(id.to_owned());
            if id == "first" {
                held.lock()
                    .expect("reply lock")
                    .recv()
                    .expect("release move");
            }
            done()
        }
        Some("sign_out_account") => {
            recorded
                .lock()
                .expect("order lock")
                .push("sign out".to_owned());
            json!({"ok": {"type": "accounts", "status": {"accounts": [], "signing_in": null}}})
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let last = entry(HOME, "ada@home.example", vec![this_machine()]);
    let model = cx.new(|cx| SignOutModel::new(app, accounts, &last, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.leaving().is_some())
    });
    let confirmed = model.update(cx, SignOutModel::confirm);
    let completed = finished(confirmed, cx);
    wait_until(cx, |_| fake.requests("move_to_account").len() == 1);
    drop(model);
    cx.run_until_parked();
    release.send(()).expect("release first move");
    wait_until(cx, |_| completed.get());
    assert_eq!(
        *order.lock().expect("order lock"),
        ["first", "second", "sign out"]
    );
    assert_eq!(fake.requests("sign_out_account").len(), 1);
}
