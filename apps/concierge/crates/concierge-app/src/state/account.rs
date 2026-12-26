//! [`AccountModel`]: where this Machine stands with its Sync server, for
//! Settings' Account section (ADR 0065, ADR 0070). It reads the status when
//! the pane opens, when the daemon comes back and after every request, and
//! runs the user's requests one at a time. The daemon decides what each one
//! comes to; the model only checks what is typed before it goes out, and
//! says what the daemon refused. With the status it reads each Account's
//! keys (ADR 0098): whether it is locked, its fingerprint, and a Recovery
//! key waiting to be shown once.

mod alias;
mod default;
mod keys;

use std::collections::BTreeMap;
use std::future::Future;

use concierge_client::{AccountKeyStatus, AccountsStatus, Client, ClientError};
use concierge_core::{AccountChoice, AccountId, MachineId};
use gpui::{Context, Entity, EventEmitter, Subscription, Task};

use crate::model::account::{
    Action, Failed, asks_for_key, check_code, check_email, check_server, failure_kind,
    failure_message,
};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::loading::Loading;

/// What the daemon answered a request with.
pub(crate) enum Answer {
    /// The Accounts, and their keys when they could be read after.
    Accounts {
        status: AccountsStatus,
        keys: Option<Vec<AccountKeyStatus>>,
    },
    /// The keys alone, after a request about them.
    Keys(Vec<AccountKeyStatus>),
    /// The Default Account the daemon saved.
    DefaultAccount(Option<AccountChoice>),
}

/// What the daemon answers each request with.
type Reply = Result<Answer, ClientError>;

/// The keys of this Machine's Accounts, read over `client`, or `None` when
/// reading them failed.
async fn read_keys(client: &Client) -> Option<Vec<AccountKeyStatus>> {
    match client.account_keys().await {
        Ok(keys) => Some(keys),
        Err(error) => {
            tracing::debug!(%error, "couldn't read the Accounts' keys");
            None
        }
    }
}

/// The model's event for a sign-in the daemon accepted.
pub(crate) struct SignedIn;

impl EventEmitter<SignedIn> for AccountModel {}

/// The status, what is typed, and what became of the last request.
pub(crate) struct AccountModel {
    app: Entity<AppState>,
    /// What the daemon said last, once it said.
    status: Option<AccountsStatus>,
    /// Why the status couldn't be read.
    load_failed: Option<String>,
    /// What is typed in the Sync server's field.
    server: String,
    /// What is typed in the email field.
    email: String,
    /// What is typed in the code field.
    code: String,
    /// What the daemon said last about each Account's keys.
    keys: Vec<AccountKeyStatus>,
    /// What is typed in the Recovery key field of the code step.
    recovery_key: String,
    /// What is typed in each Account's field that unlocks it.
    unlock_drafts: BTreeMap<AccountId, String>,
    /// What is typed in each Account's Alias field, until it is saved.
    alias_drafts: BTreeMap<AccountId, String>,
    /// Whether the user ticked that they kept the Recovery key shown.
    key_kept: bool,
    /// The Account whose Recovery key shown replaced an old one.
    replaced: Option<AccountId>,
    /// The request on its way to the daemon, if one is.
    busy: Option<Action>,
    /// Why the last request failed.
    failure: Option<Failed>,
    /// The connection the status was read on.
    generation: u64,
    /// Counts the statuses taken in, so a read asked for before one landed
    /// doesn't put the older status back.
    epoch: u64,
    loading: Option<Task<()>>,
    /// The tasks of the requests, until they are done.
    requests: Vec<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl AccountModel {
    /// Reads the status now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, app, cx| {
            if app.read(cx).generation() != this.generation {
                this.load(cx);
            }
            cx.notify();
        })];
        let mut this = Self {
            app,
            status: None,
            load_failed: None,
            server: String::new(),
            email: String::new(),
            code: String::new(),
            keys: Vec::new(),
            recovery_key: String::new(),
            unlock_drafts: BTreeMap::new(),
            alias_drafts: BTreeMap::new(),
            key_kept: false,
            replaced: None,
            busy: None,
            failure: None,
            generation: 0,
            epoch: 0,
            loading: None,
            requests: Vec::new(),
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    /// Reads the status from the daemon, which asks the server for the
    /// Account's Machines when this one is signed in. What the last request
    /// said went wrong is forgotten.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.read(false, cx);
    }

    /// Reads the status again, to see what a request left. A failure
    /// stays.
    fn read_again(&mut self, cx: &mut Context<'_, Self>) {
        self.read(true, cx);
    }

    fn read(&mut self, keep_failure: bool, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        self.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let epoch = self.epoch;
        let read = app.io().run(async move {
            let status = client.accounts().await?;
            let keys = read_keys(&client).await;
            Ok::<_, ClientError>((status, keys))
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.loading = None;
                if this.epoch != epoch {
                    // A request answered since this read went out.
                    return;
                }
                match read {
                    Ok((status, keys)) => {
                        this.take(status, cx);
                        if let Some(keys) = keys {
                            this.take_keys(keys);
                        }
                        this.load_failed = None;
                        if !keep_failure {
                            this.failure = None;
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read the Account's status");
                        this.load_failed = Some(failure_message(&error));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Takes in what the daemon said. A code that was typed is gone with
    /// the step that asked for it, so its field empties then; while the
    /// code still waits, what was typed stays to correct.
    fn take(&mut self, status: AccountsStatus, cx: &mut Context<'_, Self>) {
        if status.signing_in.is_none() {
            self.code.clear();
            self.recovery_key.clear();
        }
        let accounts = status.accounts.clone();
        self.app
            .update(cx, |app, cx| app.take_in_accounts(&accounts, cx));
        self.status = Some(status);
        self.epoch += 1;
    }

    /// The app, for the dialogs the pane opens.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The status the pane shows, once the daemon said.
    pub(crate) const fn status(&self) -> Option<&AccountsStatus> {
        self.status.as_ref()
    }

    /// The request on its way to the daemon.
    pub(crate) const fn busy(&self) -> Option<Action> {
        self.busy
    }

    /// Why the last request failed.
    pub(crate) const fn failure(&self) -> Option<&Failed> {
        self.failure.as_ref()
    }

    pub(crate) fn server(&self) -> &str {
        &self.server
    }

    pub(crate) fn email(&self) -> &str {
        &self.email
    }

    pub(crate) fn code(&self) -> &str {
        &self.code
    }

    /// Takes in what the user typed in the Sync server's field.
    pub(crate) fn set_server(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if self.server != text {
            self.server = text;
            self.edited(cx);
        }
    }

    /// Takes in what the user typed in the email field.
    pub(crate) fn set_email(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if self.email != text {
            self.email = text;
            self.edited(cx);
        }
    }

    /// Takes in what the user typed in the code field.
    pub(crate) fn set_code(&mut self, text: String, cx: &mut Context<'_, Self>) {
        if self.code != text {
            self.code = text;
            self.edited(cx);
        }
    }

    /// Typing again answers a refusal of what was typed.
    fn edited(&mut self, cx: &mut Context<'_, Self>) {
        if self
            .failure
            .as_ref()
            .is_some_and(|failed| matches!(failed.action, Action::SendCode | Action::SignIn))
        {
            self.failure = None;
        }
        cx.notify();
    }

    /// Whether "Send code" has what it needs and nothing else is running.
    pub(crate) fn can_send_code(&self) -> bool {
        self.busy.is_none() && !self.server.trim().is_empty() && !self.email.trim().is_empty()
    }

    /// Whether "Sign in" has what it needs and nothing else is running.
    pub(crate) fn can_sign_in(&self) -> bool {
        self.busy.is_none() && !self.code.trim().is_empty()
    }

    /// Has the server mail a code to the address typed, unless the server
    /// or the address can't be one.
    pub(crate) fn send_code(&mut self, cx: &mut Context<'_, Self>) {
        if self.busy.is_some() {
            return;
        }
        let server = match check_server(&self.server) {
            Ok(server) => server,
            Err(message) => return self.refuse(Action::SendCode, message, cx),
        };
        let email = match check_email(&self.email) {
            Ok(email) => email.as_str().to_owned(),
            Err(message) => return self.refuse(Action::SendCode, message, cx),
        };
        self.begin(
            Action::SendCode,
            move |client| async move { client.send_account_code(server, email).await },
            cx,
        );
    }

    /// Has `server` mail a code to `email` again, for an Account this
    /// Machine was signed out of elsewhere: the sign-in that follows takes
    /// its things up where they stopped (ADR 0097).
    pub(crate) fn sign_in_again(
        &mut self,
        server: String,
        email: String,
        cx: &mut Context<'_, Self>,
    ) {
        self.server = server;
        self.email = email;
        self.send_code(cx);
    }

    /// Signs in with the code typed, unless it isn't six digits, and with
    /// the Recovery key typed when the Account exists already: without one
    /// the Machine signs in but syncs nothing until it is unlocked. When the
    /// daemon refuses, the status is read again: a code that was tried too
    /// often or ran out is gone, and the pane goes back to the start.
    pub(crate) fn sign_in(&mut self, cx: &mut Context<'_, Self>) {
        if self.busy.is_some() {
            return;
        }
        let code = match check_code(&self.code) {
            Ok(code) => code.as_str().to_owned(),
            Err(message) => return self.refuse(Action::SignIn, message, cx),
        };
        let key = self.recovery_key.trim().to_owned();
        let asked = self
            .status
            .as_ref()
            .and_then(|status| status.signing_in.as_ref())
            .is_some_and(asks_for_key);
        if asked && !key.is_empty() {
            self.begin(
                Action::SignIn,
                move |client| async move { client.sign_in_account_with_key(code, key).await },
                cx,
            );
        } else {
            self.begin(
                Action::SignIn,
                move |client| async move { client.sign_in_account(code).await },
                cx,
            );
        }
    }

    /// Forgets the code that waits, so another server or address can be
    /// tried. What it was sent to is put back in the fields to correct.
    pub(crate) fn use_another_address(&mut self, cx: &mut Context<'_, Self>) {
        if self.busy.is_some() {
            return;
        }
        if let Some(pending) = self
            .status
            .as_ref()
            .and_then(|status| status.signing_in.as_ref())
        {
            self.server.clone_from(&pending.server);
            self.email.clone_from(&pending.email);
        }
        self.begin(
            Action::UseAnotherAddress,
            |client| async move { client.cancel_account_sign_in().await },
            cx,
        );
    }

    /// Forgets the code that waits, to add no Account after all.
    pub(crate) fn cancel_sign_in(&mut self, cx: &mut Context<'_, Self>) {
        self.begin(
            Action::CancelSignIn,
            |client| async move { client.cancel_account_sign_in().await },
            cx,
        );
    }

    /// Signs another of `account`'s Machines out.
    pub(crate) fn sign_out_machine(
        &mut self,
        account: AccountId,
        machine: MachineId,
        cx: &mut Context<'_, Self>,
    ) {
        self.begin(
            Action::SignOutMachine(machine),
            move |client| async move { client.sign_out_machine(account, machine).await },
            cx,
        );
    }

    /// Forgets `account` here when the server couldn't be told this
    /// Machine signs out. The server keeps listing this Machine.
    pub(crate) fn forget_account(&mut self, account: AccountId, cx: &mut Context<'_, Self>) {
        self.begin(
            Action::ForgetAccount(account),
            move |client| async move { client.forget_account(account).await },
            cx,
        );
    }

    /// Signs this Machine out of `account`.
    pub(crate) fn sign_out_this_machine(
        &mut self,
        account: AccountId,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        self.begin(
            Action::SignOutThisMachine(account),
            move |client| async move { client.sign_out_account(account).await },
            cx,
        )
    }

    /// Says `message` went wrong with `action` without asking the daemon.
    fn refuse(&mut self, action: Action, message: String, cx: &mut Context<'_, Self>) {
        // Nothing the daemon said, so a read on its way still counts.
        self.failure = Some(Failed {
            action,
            message,
            kind: None,
        });
        cx.notify();
    }

    /// Sends the request `send` makes, which the daemon answers with the
    /// Accounts, and reads their keys after it.
    fn begin<F, Fut>(&mut self, action: Action, send: F, cx: &mut Context<'_, Self>) -> bool
    where
        F: FnOnce(Client) -> Fut,
        Fut: Future<Output = Result<AccountsStatus, ClientError>> + Send + 'static,
    {
        self.request(
            action,
            |client| {
                let request = send(client.clone());
                async move {
                    let status = request.await?;
                    let keys = read_keys(&client).await;
                    Ok(Answer::Accounts { status, keys })
                }
            },
            cx,
        )
    }

    /// Sends the request `send` makes, which the daemon answers with the
    /// keys.
    fn begin_keys<F, Fut>(&mut self, action: Action, send: F, cx: &mut Context<'_, Self>) -> bool
    where
        F: FnOnce(Client) -> Fut,
        Fut: Future<Output = Result<Vec<AccountKeyStatus>, ClientError>> + Send + 'static,
    {
        self.request(
            action,
            |client| {
                let request = send(client);
                async move { request.await.map(Answer::Keys) }
            },
            cx,
        )
    }

    /// Sends the request for `action` that `send` makes, unless one is on its
    /// way already. Returns whether it was sent.
    ///
    /// No reply means the runtime stopped, as it does when the app quits.
    fn request<F, Fut>(&mut self, action: Action, send: F, cx: &mut Context<'_, Self>) -> bool
    where
        F: FnOnce(Client) -> Fut,
        Fut: Future<Output = Reply> + Send + 'static,
    {
        if self.busy.is_some() {
            return false;
        }
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            self.refuse(action, NOT_CONNECTED.to_string(), cx);
            return false;
        };
        let reply = app.io().run(send(client));
        self.busy = Some(action);
        self.failure = None;
        self.requests.retain(|task| !task.is_ready());
        self.requests.push(cx.spawn(async move |this, cx| {
            let Some(reply) = reply.await else {
                let _gone = this.update(cx, |this, cx| {
                    this.busy = None;
                    cx.notify();
                });
                return;
            };
            let _gone = this.update(cx, |this, cx| this.finished(action, reply, cx));
        }));
        cx.notify();
        true
    }

    /// Takes in the daemon's `reply` to the request for `action` on its way,
    /// and emits [`SignedIn`] when it accepted a sign-in.
    ///
    /// New Accounts mean a new code is on its way, or the old one is spent.
    /// Unlocking changes how the Account syncs, so keys are followed by a
    /// fresh read. A failure is counted with the statuses, so a read asked for
    /// before the refusal can't clear it when it lands.
    ///
    /// `cx` delivers [`SignedIn`] to its subscribers and notifies observers.
    pub(crate) fn finished(&mut self, action: Action, reply: Reply, cx: &mut Context<'_, Self>) {
        self.busy = None;
        match reply {
            Ok(Answer::Accounts { status, keys }) => {
                self.failure = None;
                if let Action::SetAlias(account) = action {
                    self.alias_drafts.remove(&account);
                }
                self.code.clear();
                self.take(status, cx);
                if action == Action::SignIn {
                    cx.emit(SignedIn);
                }
                if let Some(keys) = keys {
                    self.take_keys(keys);
                }
            }
            Ok(Answer::DefaultAccount(account)) => {
                self.app
                    .update(cx, |app, cx| app.take_in_default_account(account, cx));
            }
            Ok(Answer::Keys(keys)) => {
                self.failure = None;
                self.epoch += 1;
                self.take_keys(keys);
                self.keys_answered(action);
                self.read_again(cx);
            }
            Err(error) => {
                if action == Action::SetDefaultAccount {
                    default::log_refusal(&error);
                } else {
                    tracing::warn!(%error, ?action, "the Account request failed");
                }
                self.failure = Some(Failed {
                    action,
                    message: failure_message(&error),
                    kind: failure_kind(&error),
                });
                self.epoch += 1;
                if action == Action::SignIn {
                    self.read_again(cx);
                }
            }
        }
        cx.notify();
    }

    /// Takes in a status read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(&mut self, status: AccountsStatus, cx: &mut Context<'_, Self>) {
        self.take(status, cx);
        cx.notify();
    }

    /// Why the last request failed, as the snapshots show it.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn failed(
        &mut self,
        action: Action,
        message: &str,
        kind: Option<concierge_client::FailureKind>,
        cx: &mut Context<'_, Self>,
    ) {
        self.failure = Some(Failed {
            action,
            message: message.to_owned(),
            kind,
        });
        cx.notify();
    }

    /// Shows `action` as on its way, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn sending(&mut self, action: Action, cx: &mut Context<'_, Self>) {
        self.busy = Some(action);
        cx.notify();
    }

    /// Whether a read of the status is on its way.
    #[cfg(test)]
    pub(crate) const fn is_reading(&self) -> bool {
        self.loading.is_some()
    }
}

/// What the fields on each Account's card share.
impl AccountModel {
    /// Keeps `text`, typed in `account`'s field, in the drafts `drafts`
    /// picks. Typing again answers a refusal of `action`.
    fn keep_draft(
        &mut self,
        action: Action,
        drafts: fn(&mut Self) -> &mut BTreeMap<AccountId, String>,
        account: AccountId,
        text: String,
        cx: &mut Context<'_, Self>,
    ) {
        drafts(self).insert(account, text);
        if self
            .failure
            .as_ref()
            .is_some_and(|failed| failed.action == action)
        {
            self.failure = None;
        }
        cx.notify();
    }
}

impl Loading for AccountModel {
    fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    fn load_failed(&self) -> Option<&str> {
        self.load_failed.as_deref()
    }

    fn load(&mut self, cx: &mut Context<'_, Self>) {
        Self::load(self, cx);
    }
}

#[cfg(test)]
mod tests;
