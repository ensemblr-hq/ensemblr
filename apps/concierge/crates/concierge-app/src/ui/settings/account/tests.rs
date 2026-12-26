use concierge_client::{AccountEntry, AccountMachine, AccountsStatus, PendingSignIn};
use ensemblr_ui::test_support::draw;
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use tokio::runtime::Runtime;

use super::AccountPane;
use crate::model::account::Action;
use crate::runtime::{self, Io};
use crate::state::account::{AccountModel, Answer};
use crate::state::app::AppState;

/// The pane in a window of its own, over a model that has `status`.
fn pane(
    status: AccountsStatus,
    cx: &mut TestAppContext,
) -> (
    Entity<AccountModel>,
    Entity<AccountPane>,
    &mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let model = cx.new(|cx| AccountModel::new(app, cx));
    model.update(cx, |model, cx| model.loaded(status, cx));
    let mut pane = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| AccountPane::new(model.clone(), window, cx));
        pane = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    draw(cx);
    (model, pane.unwrap(), cx, runtime)
}

fn machine(n: u8, this: bool) -> AccountMachine {
    AccountMachine {
        id: format!("0190f0e2-6c1e-7b1a-9f00-00000000000{n}")
            .parse()
            .unwrap(),
        name: format!("machine-{n}"),
        this,
        signed_in: 0,
        last_seen: 0,
    }
}

#[gpui::test]
fn every_step_draws(cx: &mut TestAppContext) {
    let pending = PendingSignIn {
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        new_account: true,
        expires_at: 0,
    };
    let entry = AccountEntry {
        account: "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap(),
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        alias: None,
        machines: vec![machine(1, true), machine(2, false)],
        problem: Some("The server didn't answer.".to_owned()),
        sync: None,
        signed_out_elsewhere: false,
    };
    let statuses = [
        AccountsStatus {
            notice: Some("Signed out by another Machine.".to_owned()),
            ..AccountsStatus::default()
        },
        AccountsStatus {
            signing_in: Some(pending.clone()),
            ..AccountsStatus::default()
        },
        AccountsStatus {
            accounts: vec![entry.clone()],
            ..AccountsStatus::default()
        },
        AccountsStatus {
            accounts: vec![entry],
            signing_in: Some(pending),
            notice: Some("Signed out by another Machine.".to_owned()),
        },
    ];
    for status in statuses {
        let (_model, _pane, window, _runtime) = pane(status, cx);
        draw(window);
    }
}

#[gpui::test]
fn the_fields_show_what_the_model_holds(cx: &mut TestAppContext) {
    let (model, pane, window, _runtime) = pane(AccountsStatus::default(), cx);

    model.update(window, |model, cx| {
        model.set_server("https://sync.example.com".to_owned(), cx);
        model.set_email("ada@example.com".to_owned(), cx);
    });
    draw(window);

    pane.read_with(window, |pane, cx| {
        assert_eq!(pane.server.read(cx).value(), "https://sync.example.com");
        assert_eq!(pane.email.read(cx).value(), "ada@example.com");
    });
}

#[gpui::test]
fn typing_in_a_field_reaches_the_model_and_enter_asks_for_the_code(cx: &mut TestAppContext) {
    let (model, pane, window, _runtime) = pane(AccountsStatus::default(), cx);

    window.update(|window, cx| {
        let email = pane.read(cx).email.read(cx).focus_handle(cx);
        window.focus(&email, cx);
    });
    draw(window);
    window.simulate_input("ada@example.com");

    model.read_with(window, |model, _| {
        assert_eq!(model.email(), "ada@example.com");
        assert_eq!(model.failure(), None);
    });
    // Enter asks for the code; with no daemon to ask, it says so.
    window.simulate_keystrokes("enter");
    model.read_with(window, |model, _| {
        let failed = model.failure().unwrap();
        assert_eq!(failed.action, Action::SendCode);
    });
}

#[gpui::test]
fn several_accounts_draw_as_cards_and_the_app_learns_them(cx: &mut TestAppContext) {
    let entry = |id: &str, email: &str, machines| AccountEntry {
        account: id.parse().unwrap(),
        server: "https://sync.example.com".to_owned(),
        email: email.to_owned(),
        alias: None,
        machines,
        problem: None,
        sync: None,
        signed_out_elsewhere: false,
    };
    let status = AccountsStatus {
        accounts: vec![
            entry(
                "0190f0e2-6c1e-7b1a-9f00-0000000000a1",
                "ada@home.example",
                vec![machine(1, true), machine(2, false)],
            ),
            entry(
                "0190f0e2-6c1e-7b1a-9f00-0000000000a2",
                "ada@work.example",
                vec![machine(1, true)],
            ),
        ],
        ..AccountsStatus::default()
    };
    let (model, _pane, window, _runtime) = pane(status, cx);
    draw(window);

    let app = model.read_with(window, |model, _| model.app().clone());
    app.read_with(window, |app, _| {
        let accounts = app.accounts();
        assert_eq!(accounts.known().len(), 2);
        assert!(accounts.groups_sidebar());
    });
}

#[gpui::test]
fn changing_the_default_account_without_a_daemon_says_so_by_its_row(cx: &mut TestAppContext) {
    let (model, _pane, window, _runtime) = pane(AccountsStatus::default(), cx);

    model.update(window, |model, cx| {
        model.set_default_account(concierge_core::AccountChoice::ThisMachineOnly, cx);
    });
    draw(window);

    model.read_with(window, |model, _| {
        assert_eq!(model.failure().unwrap().action, Action::SetDefaultAccount);
        assert_eq!(model.busy(), None);
    });
}

const KEY: &str = "ABCD-EFGH-JKMN-PQRS-TVWX-YZ23-4567-89AB";

fn signed_in_entry() -> AccountEntry {
    AccountEntry {
        account: "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap(),
        server: "https://sync.example.com".to_owned(),
        email: "ada@example.com".to_owned(),
        alias: None,
        machines: vec![machine(1, true)],
        problem: None,
        sync: None,
        signed_out_elsewhere: false,
    }
}

fn key_status(locked: bool, recovery_key: Option<&str>) -> concierge_client::AccountKeyStatus {
    concierge_client::AccountKeyStatus {
        account: signed_in_entry().account,
        fingerprint: if locked {
            String::new()
        } else {
            "3f9a 1c07 b2e4 88d1 0a5e 77c2 e910 4b6d".to_owned()
        },
        locked,
        recovery_key: recovery_key.map(str::to_owned),
    }
}

#[gpui::test]
fn a_recovery_key_waiting_takes_the_pane_until_it_is_kept(cx: &mut TestAppContext) {
    let status = AccountsStatus {
        accounts: vec![signed_in_entry()],
        ..AccountsStatus::default()
    };
    let (model, _pane, window, _runtime) = pane(status, cx);
    model.update(window, |model, cx| {
        model.keys_loaded(vec![key_status(false, Some(KEY))], cx);
    });
    draw(window);

    assert!(window.debug_bounds("recovery-key-screen").is_some());
    assert!(window.debug_bounds("recovery-key").is_some());
    model.read_with(window, |model, _| assert!(!model.can_finish_key()));

    model.update(window, |model, cx| {
        model.keys_loaded(vec![key_status(false, None)], cx);
    });
    draw(window);
    assert!(window.debug_bounds("recovery-key-screen").is_none());
}

#[gpui::test]
fn the_code_step_of_an_account_that_exists_asks_for_its_recovery_key(cx: &mut TestAppContext) {
    let status = AccountsStatus {
        signing_in: Some(PendingSignIn {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            new_account: false,
            expires_at: 0,
        }),
        ..AccountsStatus::default()
    };
    let (model, pane, window, _runtime) = pane(status, cx);

    window.update(|window, cx| {
        let field = pane.read(cx).recovery_key.read(cx).focus_handle(cx);
        window.focus(&field, cx);
    });
    draw(window);
    window.simulate_input(KEY);

    model.read_with(window, |model, _| assert_eq!(model.recovery_key(), KEY));
}

#[gpui::test]
fn an_account_without_its_key_gets_a_field_that_unlocks_it(cx: &mut TestAppContext) {
    let status = AccountsStatus {
        accounts: vec![signed_in_entry()],
        ..AccountsStatus::default()
    };
    let (model, pane, window, _runtime) = pane(status, cx);
    let account = signed_in_entry().account;
    model.update(window, |model, cx| {
        model.keys_loaded(vec![key_status(true, None)], cx);
    });
    draw(window);

    window.update(|window, cx| {
        let (field, _) = &pane.read(cx).unlock[&account];
        let handle = field.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    });
    draw(window);
    window.simulate_input("WXYZ");
    model.read_with(window, |model, _| {
        assert_eq!(model.unlock_draft(account), "WXYZ");
        assert!(model.can_unlock(account));
    });

    // Unlocked, the field goes and the fingerprint shows instead.
    model.update(window, |model, cx| {
        model.keys_loaded(vec![key_status(false, None)], cx);
    });
    draw(window);
    pane.read_with(window, |pane, _| assert!(pane.unlock.is_empty()));
}

#[gpui::test]
fn an_account_signed_out_elsewhere_draws_its_card_and_signing_in_again_asks_for_a_code(
    cx: &mut TestAppContext,
) {
    let entry = AccountEntry {
        machines: Vec::new(),
        signed_out_elsewhere: true,
        ..signed_in_entry()
    };
    let (model, pane, window, _runtime) = pane(
        AccountsStatus {
            accounts: vec![entry.clone()],
            ..AccountsStatus::default()
        },
        cx,
    );

    model.update(window, |model, cx| {
        model.sign_in_again(entry.server.clone(), entry.email.clone(), cx);
    });
    draw(window);

    pane.read_with(window, |pane, cx| {
        assert_eq!(pane.server.read(cx).value(), "https://sync.example.com");
        assert_eq!(pane.email.read(cx).value(), "ada@example.com");
    });
    model.read_with(window, |model, _| {
        assert_eq!(model.failure().unwrap().action, Action::SendCode);
    });
}

#[gpui::test]
fn the_add_account_form_closes_once_the_account_is_signed_in(cx: &mut TestAppContext) {
    let status = AccountsStatus {
        accounts: vec![signed_in_entry()],
        ..AccountsStatus::default()
    };
    let (model, pane, cx, _runtime) = pane(status.clone(), cx);
    pane.update(cx, |pane, _| pane.adding = true);
    model.update(cx, |model, cx| {
        model.finished(
            Action::SignIn,
            Ok(Answer::Accounts { status, keys: None }),
            cx,
        );
    });
    cx.run_until_parked();

    pane.read_with(cx, |pane, _| assert!(!pane.adding));
}
