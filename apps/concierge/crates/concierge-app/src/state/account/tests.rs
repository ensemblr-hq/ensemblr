use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use concierge_client::AccountsStatus;
use concierge_core::{AccountChoice, AccountId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::AccountModel;
use crate::model::account::Action;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

const SERVER: &str = "https://sync.example.com";
const ACCOUNT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";

fn account() -> AccountId {
    ACCOUNT.parse().unwrap()
}

fn machine_id(n: u8) -> String {
    format!("0190f0e2-6c1e-7b1a-9f00-00000000000{n}")
}

fn machine(n: u8, name: &str, this: bool) -> Value {
    json!({
        "id": machine_id(n),
        "name": name,
        "this": this,
        "signed_in": 1_000,
        "last_seen": 2_000,
    })
}

fn signed_out(notice: Option<&str>) -> Value {
    json!({"accounts": [], "signing_in": null, "notice": notice})
}

fn signed_in(machines: &[Value], problem: Option<&str>) -> Value {
    json!({
        "accounts": [{
            "account": ACCOUNT,
            "server": SERVER,
            "email": "ada@example.com",
            "machines": machines,
            "problem": problem,
        }],
        "signing_in": null,
        "notice": null,
    })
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

fn answer(status: &Value) -> Value {
    json!({"ok": {"type": "accounts", "status": status}})
}

/// A daemon that keeps the status it starts with and moves it the way the
/// real one does: "123456" is the code that works, "000000" is a wrong one
/// that leaves the code waiting, and "999999" one that had run out.
fn daemon(start: Value) -> FakeDaemon {
    let status = Arc::new(Mutex::new(start));
    FakeDaemon::start(move |request| {
        let mut status = status.lock().unwrap_or_else(PoisonError::into_inner);
        match request["type"].as_str() {
            Some("accounts") => answer(&status),
            Some("send_account_code") => {
                if request["email"] == "blocked@example.org" {
                    return refused(
                        "sync_server",
                        "sync.example.com doesn't accept sign-ups from example.org",
                    );
                }
                *status = code_sent(request["email"] == "ada@example.com");
                answer(&status)
            }
            Some("sign_in_account") => match request["code"].as_str() {
                Some("123456") => {
                    *status = signed_in(
                        &[machine(1, "laptop", true), machine(2, "desktop", false)],
                        None,
                    );
                    answer(&status)
                }
                Some("999999") => {
                    *status = signed_out(None);
                    refused("sync_server", "that code ran out; ask for another")
                }
                _ => refused("sync_server", "that isn't the code the server sent"),
            },
            Some("sign_out_machine") => {
                let gone = request["machine"].clone();
                if let Some(machines) = status["accounts"][0]["machines"].as_array_mut() {
                    machines.retain(|machine| machine["id"] != gone);
                }
                answer(&status)
            }
            Some("set_account_alias") => {
                let alias = request["alias"].as_str().map(str::trim);
                status["accounts"][0]["alias"] = alias
                    .filter(|alias| !alias.is_empty())
                    .map_or(Value::Null, |alias| json!(alias));
                answer(&status)
            }
            Some("sign_out_account" | "cancel_account_sign_in") => {
                *status = signed_out(None);
                answer(&status)
            }
            Some("new_task_defaults") => defaults_answer(&status),
            _ => refused("unsupported", "not in this test"),
        }
    })
}

/// The defaults as the daemon answers with no Default Account picked: the first
/// Account of the accounts `status`, or This Machine only. The starred model
/// repeats it, so a test can tell when the app took in a read.
fn defaults_answer(status: &Value) -> Value {
    let account = status["accounts"][0]["account"]
        .as_str()
        .unwrap_or("this-machine");
    json!({"ok": {
        "type": "new_task_defaults",
        "defaults": {
            "access": "full_access",
            "approval_mode": "ask",
            "grants": [],
            "follow_last_choice": true,
            "account": account,
        },
        "models": [],
        "installed_harnesses": [],
        "starred_models": [account],
        "harness_models": [],
    }})
}

fn starred(app: &Entity<AppState>, cx: &TestAppContext) -> Vec<String> {
    app.read_with(cx, |app, _| app.model_lists().starred.clone())
}

/// The status read from `fake`, with the app connected to it.
fn loaded(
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
    });
    // The app reads the Accounts itself as it connects, for the rest of the
    // app; the pane's reads come after it.
    wait_until(cx, |_| fake.requests("accounts").len() == 1);
    let model = cx.new(|cx| AccountModel::new(app.clone(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.status().is_some())
    });
    (app, model, runtime)
}

/// Waits for the request on its way and for any read after it.
fn settled(model: &Entity<AccountModel>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.busy().is_none() && !model.is_reading())
    });
}

fn type_in(model: &Entity<AccountModel>, server: &str, email: &str, cx: &mut TestAppContext) {
    model.update(cx, |model, cx| {
        model.set_server(server.to_owned(), cx);
        model.set_email(email.to_owned(), cx);
    });
}

fn waiting_for_code(cx: &mut TestAppContext) -> (FakeDaemon, Entity<AccountModel>, Runtime) {
    let fake = daemon(signed_out(None));
    let (_app, model, runtime) = loaded(&fake, cx);
    type_in(&model, SERVER, "ada@example.com", cx);
    model.update(cx, AccountModel::send_code);
    settled(&model, cx);
    (fake, model, runtime)
}

fn machines(model: &Entity<AccountModel>, cx: &TestAppContext) -> Vec<(String, bool)> {
    model.read_with(cx, |model, _| match model.status() {
        Some(AccountsStatus { accounts, .. }) if !accounts.is_empty() => accounts[0]
            .machines
            .iter()
            .map(|machine| (machine.name.clone(), machine.this))
            .collect(),
        other => panic!("not signed in: {other:?}"),
    })
}

#[gpui::test]
fn the_status_is_read_when_the_pane_opens(cx: &mut TestAppContext) {
    let fake = daemon(signed_out(Some("Another Machine signed this one out.")));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(
            model.status(),
            Some(&AccountsStatus {
                notice: Some("Another Machine signed this one out.".to_owned()),
                ..AccountsStatus::default()
            })
        );
        assert_eq!(model.failure(), None);
    });
    // The app's own read, then the pane's.
    assert_eq!(fake.requests("accounts").len(), 2);
}

#[gpui::test]
fn sending_a_code_sends_the_trimmed_server_and_address_and_waits_for_the_code(
    cx: &mut TestAppContext,
) {
    let fake = daemon(signed_out(None));
    let (_app, model, _runtime) = loaded(&fake, cx);
    type_in(
        &model,
        "  https://sync.example.com ",
        " Ada@Example.com ",
        cx,
    );

    model.update(cx, |model, cx| {
        assert!(model.can_send_code());
        model.send_code(cx);
        assert_eq!(model.busy(), Some(Action::SendCode));
        assert!(!model.can_send_code());
    });
    settled(&model, cx);

    let sent = fake.requests("send_account_code");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["server"], SERVER);
    assert_eq!(sent[0]["email"], "ada@example.com");
    model.read_with(cx, |model, _| {
        let Some(pending) = model.status().and_then(|status| status.signing_in.as_ref()) else {
            panic!("no code is waiting: {:?}", model.status());
        };
        assert!(pending.new_account);
        assert_eq!(pending.email, "ada@example.com");
        assert_eq!(model.failure(), None);
    });
}

#[gpui::test]
fn an_address_that_isnt_one_is_refused_without_asking_the_daemon(cx: &mut TestAppContext) {
    let fake = daemon(signed_out(None));
    let (_app, model, _runtime) = loaded(&fake, cx);
    type_in(&model, SERVER, "ada", cx);

    model.update(cx, AccountModel::send_code);

    assert_eq!(fake.requests("send_account_code").len(), 0);
    model.read_with(cx, |model, _| {
        let failed = model.failure().unwrap();
        assert_eq!(failed.action, Action::SendCode);
        assert_eq!(failed.message, "\"ada\" isn't an email address.");
        assert_eq!(model.busy(), None);
    });
    // Typing again answers it.
    model.update(cx, |model, cx| model.set_email("ada@".to_owned(), cx));
    model.read_with(cx, |model, _| assert_eq!(model.failure(), None));
}

#[gpui::test]
fn a_server_the_daemon_refuses_shows_its_words_and_the_pane_stays(cx: &mut TestAppContext) {
    let fake = daemon(signed_out(None));
    let (_app, model, _runtime) = loaded(&fake, cx);
    type_in(&model, SERVER, "blocked@example.org", cx);

    model.update(cx, AccountModel::send_code);
    settled(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(
            model.failure().map(|failed| failed.message.as_str()),
            Some("sync.example.com doesn't accept sign-ups from example.org")
        );
        assert_eq!(model.status(), Some(&AccountsStatus::default()));
        // What was typed stays to correct.
        assert_eq!(model.email(), "blocked@example.org");
    });
}

#[gpui::test]
fn a_code_that_isnt_six_digits_is_refused_without_asking_the_daemon(cx: &mut TestAppContext) {
    let (fake, model, _runtime) = waiting_for_code(cx);

    model.update(cx, |model, cx| {
        model.set_code("12345".to_owned(), cx);
        model.sign_in(cx);
    });

    assert_eq!(fake.requests("sign_in_account").len(), 0);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.failure().map(|failed| failed.message.as_str()),
            Some("A code is six digits.")
        );
    });
}

#[gpui::test]
fn a_wrong_code_stays_on_the_code_step_with_the_error_and_what_was_typed(cx: &mut TestAppContext) {
    let (fake, model, _runtime) = waiting_for_code(cx);

    model.update(cx, |model, cx| {
        model.set_code("000 000".to_owned(), cx);
        model.sign_in(cx);
    });
    settled(&model, cx);

    assert_eq!(fake.requests("sign_in_account")[0]["code"], "000000");
    // The status was read again to see whether the code still waits.
    assert_eq!(fake.requests("accounts").len(), 3);
    model.read_with(cx, |model, _| {
        assert!(
            model
                .status()
                .is_some_and(|status| status.signing_in.is_some())
        );
        let failed = model.failure().unwrap();
        assert_eq!(failed.action, Action::SignIn);
        assert_eq!(failed.message, "that isn't the code the server sent");
        assert_eq!(model.code(), "000 000");
    });
}

#[gpui::test]
fn a_code_that_ran_out_goes_back_to_the_start_with_the_error_shown(cx: &mut TestAppContext) {
    let (_fake, model, _runtime) = waiting_for_code(cx);

    model.update(cx, |model, cx| {
        model.set_code("999999".to_owned(), cx);
        model.sign_in(cx);
    });
    settled(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(model.status(), Some(&AccountsStatus::default()));
        assert_eq!(
            model.failure().map(|failed| failed.message.as_str()),
            Some("that code ran out; ask for another")
        );
        // The fields keep what was sent, to try again.
        assert_eq!(model.email(), "ada@example.com");
        assert_eq!(model.code(), "");
    });
}

#[gpui::test]
fn the_right_code_signs_in_and_lists_the_accounts_machines(cx: &mut TestAppContext) {
    let (fake, model, _runtime) = waiting_for_code(cx);

    model.update(cx, |model, cx| {
        model.set_code("123456".to_owned(), cx);
        model.sign_in(cx);
    });
    settled(&model, cx);

    assert_eq!(fake.requests("sign_in_account")[0]["code"], "123456");
    assert_eq!(
        machines(&model, cx),
        [("laptop".to_owned(), true), ("desktop".to_owned(), false)]
    );
    model.read_with(cx, |model, _| {
        assert_eq!(model.failure(), None);
        assert_eq!(model.code(), "");
    });
}

#[gpui::test]
fn signing_in_reads_the_default_account_again(cx: &mut TestAppContext) {
    let fake = daemon(signed_out(None));
    let (app, model, _runtime) = loaded(&fake, cx);
    wait_until(cx, |cx| starred(&app, cx) == ["this-machine"]);
    type_in(&model, SERVER, "ada@example.com", cx);
    model.update(cx, AccountModel::send_code);
    settled(&model, cx);

    model.update(cx, |model, cx| {
        model.set_code("123456".to_owned(), cx);
        model.sign_in(cx);
    });
    settled(&model, cx);

    // With no Default Account picked, the daemon's is now the first Account.
    wait_until(cx, |cx| starred(&app, cx) == [ACCOUNT]);
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.accounts().default_choice(),
            AccountChoice::Account(account())
        );
    });
}

#[gpui::test]
fn signing_another_machine_out_sends_its_id_and_takes_it_off_the_list(cx: &mut TestAppContext) {
    let fake = daemon(signed_in(
        &[machine(1, "laptop", true), machine(2, "desktop", false)],
        None,
    ));
    let (_app, model, _runtime) = loaded(&fake, cx);
    let desktop = machine_id(2).parse().unwrap();

    model.update(cx, |model, cx| {
        model.sign_out_machine(account(), desktop, cx);
        assert_eq!(model.busy(), Some(Action::SignOutMachine(desktop)));
    });
    settled(&model, cx);

    assert_eq!(
        fake.requests("sign_out_machine")[0]["machine"],
        machine_id(2)
    );
    assert_eq!(machines(&model, cx), [("laptop".to_owned(), true)]);
}

#[gpui::test]
fn an_alias_is_saved_once_and_an_empty_one_takes_it_away(cx: &mut TestAppContext) {
    let fake = daemon(signed_in(&[machine(1, "laptop", true)], None));
    let (app, model, _runtime) = loaded(&fake, cx);
    let save = |model: &Entity<AccountModel>, text: &str, cx: &mut TestAppContext| {
        model.update(cx, |model, cx| {
            model.set_alias_draft(account(), text.to_owned(), cx);
            model.save_alias(account(), cx);
        });
        settled(model, cx);
    };

    save(&model, "  Work ", cx);
    assert_eq!(fake.requests("set_account_alias")[0]["alias"], "Work");
    model.read_with(cx, |model, _| {
        assert_eq!(model.alias_draft(account()), "Work");
    });
    // The rest of the app names the Account by it.
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.accounts().name(AccountChoice::Account(account())),
            "Work"
        );
    });

    // Leaving the field with the Alias it has sends nothing.
    save(&model, "Work ", cx);
    assert_eq!(fake.requests("set_account_alias").len(), 1);

    save(&model, "", cx);
    assert_eq!(fake.requests("set_account_alias")[1]["alias"], Value::Null);
    model.read_with(cx, |model, _| {
        assert_eq!(model.alias_draft(account()), "");
    });
}

#[gpui::test]
fn signing_this_machine_out_goes_back_to_the_start_and_keeps_the_fields(cx: &mut TestAppContext) {
    let fake = daemon(signed_in(&[machine(1, "laptop", true)], None));
    let (_app, model, _runtime) = loaded(&fake, cx);
    type_in(&model, SERVER, "ada@example.com", cx);

    model.update(cx, |model, cx| model.sign_out_this_machine(account(), cx));
    settled(&model, cx);

    assert_eq!(fake.requests("sign_out_account").len(), 1);
    model.read_with(cx, |model, _| {
        assert_eq!(model.status(), Some(&AccountsStatus::default()));
        assert_eq!(model.server(), SERVER);
    });
}

#[gpui::test]
fn using_another_address_forgets_the_code_and_puts_what_it_went_to_back_in_the_fields(
    cx: &mut TestAppContext,
) {
    let (fake, model, _runtime) = waiting_for_code(cx);
    type_in(&model, "", "", cx);

    model.update(cx, AccountModel::use_another_address);
    settled(&model, cx);

    assert_eq!(fake.requests("cancel_account_sign_in").len(), 1);
    model.read_with(cx, |model, _| {
        assert_eq!(model.status(), Some(&AccountsStatus::default()));
        assert_eq!(model.server(), SERVER);
        assert_eq!(model.email(), "ada@example.com");
    });
}

#[gpui::test]
fn a_server_that_cant_be_reached_shows_its_problem_over_the_machines(cx: &mut TestAppContext) {
    let fake = daemon(signed_in(
        &[machine(1, "laptop", true)],
        Some("sync.example.com didn't answer"),
    ));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.read_with(cx, |model, _| {
        let Some(account) = model.status().and_then(|status| status.accounts.first()) else {
            panic!("not signed in");
        };
        assert_eq!(
            account.problem.as_deref(),
            Some("sync.example.com didn't answer")
        );
        assert_eq!(account.machines.len(), 1);
    });
}

#[gpui::test]
fn a_request_while_another_runs_is_ignored(cx: &mut TestAppContext) {
    let fake = daemon(signed_out(None));
    let (_app, model, _runtime) = loaded(&fake, cx);
    type_in(&model, SERVER, "ada@example.com", cx);

    model.update(cx, |model, cx| {
        model.send_code(cx);
        model.send_code(cx);
    });
    settled(&model, cx);

    assert_eq!(fake.requests("send_account_code").len(), 1);
}

/// A daemon whose server is gone: signing out fails with the server's
/// refusal unless it is forced, and the pane's second status read, the
/// third after the app's own, is held until the test sends on the returned
/// channel.
fn gone_server() -> (FakeDaemon, mpsc::Sender<()>) {
    let (release, held) = mpsc::channel::<()>();
    let held = Mutex::new(held);
    let reads = AtomicUsize::new(0);
    let status = Mutex::new(signed_in(&[machine(1, "laptop", true)], None));
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("accounts") => {
            let answered = status
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if reads.fetch_add(1, Ordering::SeqCst) == 2 {
                let _waited = held
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .recv_timeout(std::time::Duration::from_secs(10));
            }
            answer(&answered)
        }
        Some("sign_out_account") if request["force"] == true => {
            let mut status = status.lock().unwrap_or_else(PoisonError::into_inner);
            *status = signed_out(Some("sync.example.com couldn't be told."));
            answer(&status)
        }
        Some("sign_out_account") => refused("sync_server", "sync.example.com didn't answer"),
        _ => refused("unsupported", "not in this test"),
    });
    (fake, release)
}

#[gpui::test]
fn a_read_that_left_before_a_request_failed_doesnt_erase_its_error(cx: &mut TestAppContext) {
    let (fake, release) = gone_server();
    let (_app, model, _runtime) = loaded(&fake, cx);

    // A read goes out and is held; the sign-out fails meanwhile.
    model.update(cx, AccountModel::load);
    wait_until(cx, |_| fake.requests("accounts").len() == 3);
    model.update(cx, |model, cx| model.sign_out_this_machine(account(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| {
            model.busy().is_none() && model.failure().is_some()
        })
    });
    release.send(()).unwrap();
    settled(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(
            model.failure().map(|failed| failed.message.as_str()),
            Some("sync.example.com didn't answer")
        );
    });
}

#[gpui::test]
fn a_server_that_cant_be_told_offers_signing_out_here_only_and_the_account_is_forgotten(
    cx: &mut TestAppContext,
) {
    let (fake, _release) = gone_server();
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| model.sign_out_this_machine(account(), cx));
    settled(&model, cx);

    assert_eq!(fake.requests("sign_out_account")[0]["force"], false);
    model.read_with(cx, |model, _| {
        assert!(
            model
                .status()
                .is_some_and(|status| status.accounts.len() == 1)
        );
        assert_eq!(model.failure().unwrap().forgettable(), Some(account()));
    });

    model.update(cx, |model, cx| model.forget_account(account(), cx));
    settled(&model, cx);

    assert_eq!(fake.requests("sign_out_account")[1]["force"], true);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.status(),
            Some(&AccountsStatus {
                notice: Some("sync.example.com couldn't be told.".to_owned()),
                ..AccountsStatus::default()
            })
        );
        assert_eq!(model.failure(), None);
    });
}

#[gpui::test]
fn only_a_refusal_by_the_server_while_signing_out_offers_signing_out_here_only(
    cx: &mut TestAppContext,
) {
    let fake = daemon(signed_in(&[machine(1, "laptop", true)], None));
    let (_app, model, _runtime) = loaded(&fake, cx);

    // A local refusal has no kind, so there is nothing to forget.
    model.update(cx, |model, cx| {
        model.failed(Action::SignOutThisMachine(account()), "x", None, cx);
    });
    model.read_with(cx, |model, _| {
        assert_eq!(model.failure().unwrap().forgettable(), None);
    });
}

/// A daemon that starts signed out and holds the pane's second status read,
/// the third after the app's own, which answers that a code is waiting,
/// until the test sends on the channel.
fn holding_a_read() -> (FakeDaemon, mpsc::Sender<()>) {
    let (release, held) = mpsc::channel::<()>();
    let held = Mutex::new(held);
    let reads = AtomicUsize::new(0);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("accounts") if reads.fetch_add(1, Ordering::SeqCst) < 2 => answer(&signed_out(None)),
        Some("accounts") => {
            let _waited = held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv_timeout(std::time::Duration::from_secs(10));
            answer(&code_sent(true))
        }
        _ => refused("unsupported", "not in this test"),
    });
    (fake, release)
}

#[gpui::test]
fn a_local_refusal_doesnt_discard_a_read_on_its_way(cx: &mut TestAppContext) {
    let (fake, release) = holding_a_read();
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, AccountModel::load);
    wait_until(cx, |_| fake.requests("accounts").len() == 3);
    // The address isn't one, so nothing goes to the daemon.
    type_in(&model, SERVER, "ada", cx);
    model.update(cx, AccountModel::send_code);
    model.read_with(cx, |model, _| assert!(model.failure().is_some()));
    release.send(()).unwrap();
    settled(&model, cx);

    model.read_with(cx, |model, _| {
        assert!(
            model
                .status()
                .is_some_and(|status| status.signing_in.is_some())
        );
    });
}

#[gpui::test]
fn changing_the_default_account_sends_only_the_account(cx: &mut TestAppContext) {
    let fake = daemon(signed_out(None));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.set_default_account(AccountChoice::ThisMachineOnly, cx);
    });
    settled(&model, cx);

    let sent = fake.requests("set_default_account");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["account"], "this-machine");
    assert_eq!(fake.requests("set_new_task_defaults").len(), 0);
}

#[gpui::test]
fn a_refused_default_change_outlives_a_read_asked_before_it(cx: &mut TestAppContext) {
    let (fake, release) = holding_a_read();
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, AccountModel::load);
    wait_until(cx, |_| fake.requests("accounts").len() == 3);
    model.update(cx, |model, cx| {
        model.set_default_account(AccountChoice::ThisMachineOnly, cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.busy().is_none())
    });
    release.send(()).unwrap();
    settled(&model, cx);

    model.read_with(cx, |model, _| {
        assert_eq!(model.failure().unwrap().action, Action::SetDefaultAccount);
    });
}
