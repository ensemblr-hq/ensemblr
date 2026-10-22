//! Trading the code for a token, and keeping the token.
//!
//! The Machine signs in under a Machine id made for the Account, which
//! becomes the Account's stream in the store (ADR 0097). Once the server
//! answers, it holds that Machine as signed in under the token it sent. So
//! the call and the save of its answer run in a task of their own that the
//! request only waits for: a client that goes away mid-request drops the
//! wait, never the token.

use std::sync::Arc;

use concierge_core::{AccountChoice, AccountId, MachineId, SignInCode};
use concierge_protocol::{Failure, FailureKind};
use concierge_sync::client::SyncClient;
use concierge_sync::wire::{ErrorKind, MAX_MACHINE_NAME, SignInRequest};
use uuid::Uuid;

use super::keys::{self, Made};
use super::saved::{Saved, SecretText};
use super::words::{code_stopped, invalid, sync_failure};
use super::{Account, Inner, expire, take_pending};

/// What a Machine whose host has no name is called.
const UNNAMED: &str = "Unnamed Machine";

impl Inner {
    /// Signs in with the code that is waiting, and answers with the new
    /// Account. `recovery` is the Recovery key the user typed for an
    /// Account that exists already; without it, or with a wrong one, the
    /// Account is signed in locked (ADR 0098).
    pub(super) async fn sign_in(
        self: Arc<Self>,
        code: &str,
        recovery: Option<&str>,
    ) -> Result<Arc<Account>, Failure> {
        // Read before the code is spent on the server.
        let recovery = recovery.map(keys::parse).transpose()?;
        let (pending, client, request, made) = {
            let mut sign_in = self.sign_in.lock().await;
            expire(&mut sign_in);
            let Some(pending) = &sign_in.pending else {
                return Err(Failure::new(
                    FailureKind::InvalidRequest,
                    "No code is waiting. Send one first.",
                ));
            };
            let code = SignInCode::parse(code).map_err(|error| invalid(&error))?;
            // A new Account gets its keys from the Machine that makes it.
            let made = pending.new_account.then(Made::new).transpose()?;
            let request = SignInRequest {
                email: pending.email.clone(),
                code,
                // A Machine id no stream has had: the Account's own.
                machine: MachineId::from_uuid(Uuid::new_v4()),
                machine_name: machine_name(),
                new_account_keys: made.as_ref().map(Made::for_server),
            };
            (pending.id, pending.client.clone(), request, made)
        };
        self.refuse_second(client.address())?;
        let keys = Keys { made, recovery };
        tokio::spawn(self.complete(pending, client, request, keys))
            .await
            .map_err(|error| {
                tracing::error!(%error, "the sign-in stopped");
                Failure::new(FailureKind::Internal, "The sign-in stopped.")
            })?
    }

    /// Makes the sign-in call, makes the Account's stream, saves the token
    /// and signs the Machine in here.
    async fn complete(
        self: Arc<Self>,
        pending: u64,
        client: SyncClient,
        request: SignInRequest,
        keys: Keys,
    ) -> Result<Arc<Account>, Failure> {
        let signed = match client.sign_in(&request).await {
            Ok(signed) => signed,
            Err(error) => {
                if error.kind() == Some(ErrorKind::CodeExpired) {
                    let mut sign_in = self.sign_in.lock().await;
                    if take_pending(&mut sign_in, pending).is_some() {
                        sign_in.notice = Some(code_stopped(&request.email));
                    }
                }
                return Err(sync_failure(&error, client.address()));
            }
        };
        // The code is used up, whatever comes of keeping the token.
        {
            let mut sign_in = self.sign_in.lock().await;
            let _used = take_pending(&mut sign_in, pending);
            sign_in.notice = None;
        }
        let resolved = keys::resolve(&client, &signed, keys.made, keys.recovery).await;
        let saved = Saved {
            server: client.address().to_string(),
            email: signed.account.email.to_string(),
            account: signed.account.id.to_string(),
            token: signed.token,
            stream: request.machine.to_string(),
            key: resolved
                .key
                .as_ref()
                .map(|key| SecretText(keys::to_text(key))),
            wrapped_key: resolved.wrapped,
            public_key: resolved.public,
        };
        let account = Account::new(&self, saved).ok_or_else(|| {
            Failure::new(
                FailureKind::SyncServer,
                "The Sync server answered the sign-in with an Account this Machine can't read.",
            )
        })?;
        if let Err(failure) = self.keep(&account).await {
            // Signed in on the server but not here would leave the server
            // listing a Machine nobody can sign out.
            let _signed_out = client
                .sign_out_machine(account.token(), account.stream)
                .await;
            return Err(failure);
        }
        if let Some(recovery) = resolved.show {
            account.show_recovery_key(recovery);
        }
        if resolved.notice.is_some() {
            self.sign_in.lock().await.notice = resolved.notice;
        }
        tracing::info!(
            server = %account.client().address(),
            account = %account.id,
            locked = account.keys().is_none(),
            "signed in to an Account"
        );
        self.start_push(&account);
        Ok(account)
    }

    /// Makes `account`'s stream in the store and saves it in
    /// `accounts.json`, undoing the stream when the save fails.
    async fn keep(&self, account: &Arc<Account>) -> Result<(), Failure> {
        let (id, stream) = (account.id, account.stream);
        let listed = super::lock(&self.list).iter().any(|known| known.id == id);
        if !listed {
            self.retire_left_over(id, stream).await?;
        }
        if let Err(error) = self
            .store
            .with(move |store| store.add_stream_as(stream, id))
            .await
        {
            tracing::error!(%error, account = %id, "couldn't make the Account's stream");
            return Err(Failure::new(
                FailureKind::Internal,
                format!("Couldn't keep the Account's events apart: {error}"),
            ));
        }
        self.add(Arc::clone(account));
        if self.save().await {
            return Ok(());
        }
        super::lock(&self.list).retain(|known| !Arc::ptr_eq(known, account));
        account.retire();
        if let Err(error) = self.store.with(move |store| store.forget_account(id)).await {
            tracing::error!(%error, account = %id, "couldn't retire the stream of an Account that wasn't saved");
        }
        Err(Failure::new(
            FailureKind::Internal,
            format!("Couldn't save the Account in {}.", self.file.display()),
        ))
    }
}

impl Inner {
    /// Retires a live stream the store still has of `account`, which no
    /// signed-in Account lists, as one left from a list of Accounts that
    /// couldn't be read (ADR 0097): the new sign-in writes into `stream`.
    /// Nothing of the old one is deleted. What reached the server comes
    /// down again, and a notice says what that leaves out.
    async fn retire_left_over(&self, account: AccountId, stream: MachineId) -> Result<(), Failure> {
        let retired = self
            .store
            .with(
                move |store| match store.stream_for(AccountChoice::Account(account)) {
                    Some(old) if old != stream => store.retire_stream(old).map(|()| true),
                    _ => Ok(false),
                },
            )
            .await
            .map_err(|error| {
                tracing::error!(%error, %account, "couldn't retire the Account's old stream");
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't keep the Account's events apart: {error}"),
                )
            })?;
        if retired {
            tracing::info!(%account, "retired a stream left over from before the list of Accounts was read");
            self.sign_in
                .lock()
                .await
                .notice
                .get_or_insert_with(|| SIGNED_IN_AGAIN.to_owned());
        }
        Ok(())
    }
}

/// What Settings says after a sign-in to an Account whose stream was left
/// over from a list of Accounts that couldn't be read.
const SIGNED_IN_AGAIN: &str = "This Machine kept what it held of this Account from before its \
    list of Accounts couldn't be read. What reached the server syncs again; changes made here \
    that hadn't reached it stay on this Machine and don't sync.";

/// The keys a sign-in brings: those this Machine made for a new Account, and
/// the Recovery key the user typed for one that exists.
struct Keys {
    made: Option<Made>,
    recovery: Option<concierge_crypto::RecoveryKey>,
}

/// What the Account's other Machines call this one: the host name, cut to
/// what the server keeps.
pub(super) fn machine_name() -> String {
    let uname = rustix::system::uname();
    let host = uname.nodename().to_string_lossy();
    let host = host.trim();
    if host.is_empty() || host == "localhost" {
        UNNAMED.to_owned()
    } else {
        host.chars().take(MAX_MACHINE_NAME).collect()
    }
}
