//! The Account section's scenes for Settings: what the daemon would have
//! said for each, the keys of its Accounts (ADR 0098), and the dialog that
//! signs this Machine out of the last Account it holds.

use concierge_client::{
    AccountEntry, AccountKeyStatus, AccountMachine, AccountsStatus, FailureKind, PendingSignIn,
    SyncStatus, TaskInfo, TaskListEvent, TaskStatus,
};
use concierge_core::{AccountChoice, AccountId, MachineId};
use gpui::Entity;

use super::{HOUR, Scene};
use crate::model::account::Action;
use crate::state::account::AccountModel;
use crate::state::app::{AppState, ListFeed};
use crate::ui::parts::now_ms;
use crate::ui::placement::open_sign_out;
use crate::ui::settings::SettingsView;

/// A Recovery key as the daemon shows one.
/// What the daemon says once another Machine signed this one out.
const SIGNED_OUT_ELSEWHERE: &str = "Another Machine of the Account, or the Sync server's \
    operator, signed this Machine out of an Account. Its Tasks and Projects stay here, unsent \
    changes included, but don't sync until you sign in again.";

const RECOVERY_KEY: &str = "7QXM-K4RB-2WNJ-HT9C-PV3D-8GZE-LS5F-YA6U";

/// The fingerprints of the two Accounts.
const HOME_FINGERPRINT: &str = "3f9a 1c07 b2e4 88d1 0a5e 77c2 e910 4b6d";
const WORK_FINGERPRINT: &str = "c41e 9b0d 52a7 fe38 6d19 a0c4 3b8e 7712";

/// What the daemon says after a sign-in whose Recovery key was wrong.
const WRONG_KEY_AT_SIGN_IN: &str = "Signed in, but that Recovery key doesn't open the Account's \
     key, so this Machine syncs nothing yet. Enter the right Recovery key to unlock it.";

/// Why a locked Account syncs nothing, as the daemon says it.
const LOCKED: &str = "This Machine needs the Account's Recovery key before it can read or send \
     anything. Enter the Recovery key to start syncing.";

/// What the daemon says to a Recovery key that doesn't open the Account.
const WRONG_KEY: &str = "That Recovery key doesn't open this Account's key. Check it against \
     the one you wrote down. If someone made a new Recovery key since this Machine signed in, \
     sign it out and in again with the new one.";

pub(super) fn machine_id(n: u8) -> MachineId {
    format!("0190f0e2-6c1e-7b1a-9f00-00000000000{n}")
        .parse()
        .unwrap()
}

/// What the daemon would have said about the Account for `scene`.
pub(super) fn account_id() -> AccountId {
    "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap()
}

fn account(scene: Scene) -> AccountsStatus {
    let server = "https://sync.example.com".to_owned();
    let email = "ada@example.com".to_owned();
    let now = i64::try_from(now_ms()).unwrap_or(i64::MAX);
    let hour = i64::try_from(HOUR).unwrap_or(i64::MAX);
    match scene {
        Scene::AccountCodeSent | Scene::AccountSigningIn | Scene::AccountSignInWithKey => {
            AccountsStatus {
                signing_in: Some(PendingSignIn {
                    server,
                    email,
                    new_account: !matches!(scene, Scene::AccountSignInWithKey),
                    expires_at: now + 10 * 60 * 1000,
                }),
                ..AccountsStatus::default()
            }
        }
        Scene::AccountRecoveryKey | Scene::AccountRecoveryKeyNarrow => AccountsStatus {
            accounts: several_accounts(now, hour).split_off(1),
            ..AccountsStatus::default()
        },
        Scene::AccountLocked | Scene::AccountLockedNarrow => {
            let mut accounts = several_accounts(now, hour);
            if let Some(work) = accounts.get_mut(1) {
                work.problem = Some(LOCKED.to_owned());
                work.sync = None;
            }
            AccountsStatus {
                accounts,
                notice: Some(WRONG_KEY_AT_SIGN_IN.to_owned()),
                ..AccountsStatus::default()
            }
        }
        Scene::AccountSignedOutElsewhere | Scene::AccountSignedOutElsewhereNarrow => {
            let mut accounts = several_accounts(now, hour);
            if let Some(work) = accounts.get_mut(1) {
                work.machines = Vec::new();
                work.sync = None;
                work.signed_out_elsewhere = true;
            }
            AccountsStatus {
                accounts,
                notice: Some(SIGNED_OUT_ELSEWHERE.to_owned()),
                ..AccountsStatus::default()
            }
        }
        Scene::AccountSignedIn | Scene::AccountSignOutFailed => AccountsStatus {
            accounts: vec![AccountEntry {
                account: account_id(),
                server,
                email,
                alias: None,
                machines: vec![
                    AccountMachine {
                        id: machine_id(1),
                        name: "ada-laptop".to_owned(),
                        this: true,
                        signed_in: now - 48 * hour,
                        last_seen: now,
                    },
                    AccountMachine {
                        id: machine_id(2),
                        name: "ada-desktop".to_owned(),
                        this: false,
                        signed_in: now - 72 * hour,
                        last_seen: now - 3 * hour,
                    },
                ],
                problem: Some(
                    "sync.example.com didn't answer. The Machines below are from the last time it \
                 did."
                        .to_owned(),
                ),
                sync: None,
                signed_out_elsewhere: false,
            }],
            ..AccountsStatus::default()
        },
        Scene::AccountsSeveral
        | Scene::AccountsNarrow
        | Scene::AccountsWide
        | Scene::AccountsShort
        | Scene::AccountSigningOut
        | Scene::AccountNewRecoveryKey => AccountsStatus {
            accounts: several_accounts(now, hour),
            ..AccountsStatus::default()
        },
        _ => AccountsStatus {
            notice: matches!(scene, Scene::Account)
                .then(|| "ada-desktop signed this Machine out of its Account.".to_owned()),
            ..AccountsStatus::default()
        },
    }
}

/// The keys the daemon would have given for `scene`: a fingerprint for
/// each Account it has the key of, and a Recovery key waiting to be shown
/// in the scenes that show one.
fn keys(scene: Scene) -> Vec<AccountKeyStatus> {
    let key = |account: AccountId, fingerprint: &str, locked: bool, shown: bool| AccountKeyStatus {
        account,
        fingerprint: fingerprint.to_owned(),
        locked,
        recovery_key: shown.then(|| RECOVERY_KEY.to_owned()),
    };
    let (home, work) = (account_id(), work_account_id());
    match scene {
        Scene::AccountRecoveryKey | Scene::AccountRecoveryKeyNarrow => {
            vec![key(work, WORK_FINGERPRINT, false, true)]
        }
        Scene::AccountNewRecoveryKey => vec![
            key(home, HOME_FINGERPRINT, false, true),
            key(work, WORK_FINGERPRINT, false, false),
        ],
        Scene::AccountLocked | Scene::AccountLockedNarrow => vec![
            key(home, HOME_FINGERPRINT, false, false),
            key(work, "", true, false),
        ],
        Scene::AccountSignedIn
        | Scene::AccountSignOutFailed
        | Scene::AccountSignedOutElsewhere
        | Scene::AccountSignedOutElsewhereNarrow => {
            vec![key(home, HOME_FINGERPRINT, false, false)]
        }
        Scene::AccountsSeveral
        | Scene::AccountsNarrow
        | Scene::AccountsWide
        | Scene::AccountsShort
        | Scene::AccountSigningOut => vec![
            key(home, HOME_FINGERPRINT, false, false),
            key(work, WORK_FINGERPRINT, false, false),
        ],
        _ => Vec::new(),
    }
}

/// A personal Account that syncs, with two Machines, and a work Account
/// whose only Machine is this one.
fn several_accounts(now: i64, hour: i64) -> Vec<AccountEntry> {
    let laptop = |signed_in: i64| AccountMachine {
        id: machine_id(1),
        name: "ada-laptop".to_owned(),
        this: true,
        signed_in,
        last_seen: now,
    };
    vec![
        AccountEntry {
            account: account_id(),
            server: "https://sync.home.example".to_owned(),
            email: "ada@home.example".to_owned(),
            alias: None,
            machines: vec![
                laptop(now - 48 * hour),
                AccountMachine {
                    id: machine_id(2),
                    name: "ada-desktop".to_owned(),
                    this: false,
                    signed_in: now - 72 * hour,
                    last_seen: now - 3 * hour,
                },
            ],
            problem: None,
            sync: Some(SyncStatus {
                last_synced: Some(now - 2 * 60 * 1000),
                problem: None,
                unsent: 3,
            }),
            signed_out_elsewhere: false,
        },
        AccountEntry {
            account: work_account_id(),
            server: "https://sync.lovelace-labs.example".to_owned(),
            email: "ada.lovelace@lovelace-labs.example".to_owned(),
            alias: None,
            machines: vec![laptop(now - hour)],
            problem: None,
            sync: Some(SyncStatus {
                last_synced: Some(now - 30 * 1000),
                problem: None,
                unsent: 0,
            }),
            signed_out_elsewhere: false,
        },
    ]
}

pub(super) fn work_account_id() -> AccountId {
    "0190f0e2-6c1e-7b1a-9f00-0000000000a2".parse().unwrap()
}

/// Puts two Tasks and a Project in the work Account and asks before this
/// Machine, its last, signs out of it.
pub(super) fn open_signing_out(
    cx: &mut gpui::HeadlessAppContext,
    app: &Entity<AppState>,
    settings: &Entity<SettingsView>,
    window: gpui::AnyWindowHandle,
) {
    let model = cx.update(|cx| settings.read(cx).account_model().cloned().unwrap());
    let entry = several_accounts(
        i64::try_from(now_ms()).unwrap_or(i64::MAX),
        i64::try_from(HOUR).unwrap_or(i64::MAX),
    )
    .remove(1);
    let work = AccountChoice::Account(work_account_id());
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            for (n, title) in [(7, "Quarterly report"), (8, "Hiring plan")] {
                let task = TaskInfo {
                    account: work,
                    ..super::super::task(n, title, TaskStatus::Idle, now_ms())
                };
                app.receive(ListFeed::Event(TaskListEvent::Changed(task)), cx);
            }
            let mut projects = super::super::projects();
            if let Some(project) = projects.first_mut() {
                project.account = work;
            }
            app.projects_loaded(projects, cx);
        });
    });
    let opened = app.clone();
    cx.update_window(window, |_, window, cx| {
        open_sign_out(opened, model, &entry, window, cx);
    })
    .unwrap();
}

/// Gives the Account model what the daemon would have said for `scene`.
pub(super) fn show_account(scene: Scene, model: &Entity<AccountModel>, cx: &mut gpui::App) {
    if matches!(scene, Scene::AccountWaiting) {
        return;
    }
    model.update(cx, |model, cx| {
        model.loaded(account(scene), cx);
        model.keys_loaded(keys(scene), cx);
        show_keys(scene, model, cx);
        if matches!(scene, Scene::AccountSigningIn) {
            model.set_code("428913".to_owned(), cx);
            model.sending(Action::SignIn, cx);
        }
        if matches!(scene, Scene::AccountSignOutFailed) {
            model.failed(
                Action::SignOutThisMachine(account_id()),
                "sync.example.com didn't answer, so it wasn't told this Machine signs out.",
                Some(FailureKind::SyncServer),
                cx,
            );
        }
        if matches!(
            scene,
            Scene::AccountSignedOutElsewhere | Scene::AccountSignedOutElsewhereNarrow
        ) {
            model.failed(
                Action::SignOutThisMachine(work_account_id()),
                "3 changes made on this Machine never reached sync.lovelace-labs.example, and \
                 removing the Account here loses them for good. Sign in again to send them, or \
                 remove it anyway.",
                Some(FailureKind::SyncServer),
                cx,
            );
        }
        if matches!(scene, Scene::AccountRefused) {
            model.set_server("https://sync.example.com".to_owned(), cx);
            model.set_email("ada@example.org".to_owned(), cx);
            model.failed(
                Action::SendCode,
                "sync.example.com doesn't accept sign-ups from example.org.",
                None,
                cx,
            );
        }
    });
}

/// What the user typed or ticked about the keys in `scene`, and what the
/// daemon refused.
fn show_keys(scene: Scene, model: &mut AccountModel, cx: &mut gpui::Context<'_, AccountModel>) {
    match scene {
        Scene::AccountSignInWithKey => {
            model.set_code("428913".to_owned(), cx);
            model.set_recovery_key(RECOVERY_KEY.to_owned(), cx);
        }
        Scene::AccountNewRecoveryKey => {
            model.showing_replaced_key(account_id(), cx);
            model.set_key_kept(true, cx);
        }
        Scene::AccountLocked | Scene::AccountLockedNarrow => {
            let work = work_account_id();
            model.set_unlock_draft(
                work,
                "7QXM-K4RB-2WNJ-HT9C-PV3D-8GZE-LS5F-YA6W".to_owned(),
                cx,
            );
            model.failed(
                Action::Unlock(work),
                WRONG_KEY,
                Some(FailureKind::InvalidRequest),
                cx,
            );
        }
        _ => {}
    }
}
