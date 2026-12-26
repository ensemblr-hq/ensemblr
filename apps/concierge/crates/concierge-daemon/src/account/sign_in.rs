//! Trading the code for a token, and keeping the token.
//!
//! The Machine signs in under a Machine id made for the Account, which
//! becomes the Account's stream in the store (ADR 0097). Once the server
//! answers, it holds that Machine as signed in under the token it sent. So
//! the call and the save of its answer run in a task of their own that the
//! request only waits for: a client that goes away mid-request drops the
//! wait, never the token.

use std::sync::Arc;

use concierge_core::{AccountChoice, MachineId, SignInCode};
use concierge_protocol::{Failure, FailureKind};
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::{ErrorKind, MAX_MACHINE_NAME, SignInRequest};
use uuid::Uuid;

use super::away::Reuse;
use super::keys::{self, Made};
use super::saved::{Saved, SecretText};
use super::words::{code_stopped, invalid, sync_failure};
use super::{Account, Inner, SignIn, Unanswered, expire, take_pending};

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
            // Fields apart, so the keys can leave while the code is read.
            let SignIn {
                pending,
                unanswered,
                ..
            } = &mut *sign_in;
            let Some(pending) = &*pending else {
                return Err(Failure::new(
                    FailureKind::InvalidRequest,
                    "No code is waiting. Send one first.",
                ));
            };
            let code = SignInCode::parse(code).map_err(|error| invalid(&error))?;
            // Before the keys are taken out: a refusal must not lose them.
            self.refuse_second(pending.client.address())?;
            self.refuse_beside_away(pending.client.address(), &pending.email)?;
            // Keys an earlier sign-in made for this server and email, and
            // never saw an answer to: the server may have kept them, and
            // they hold the Account's only Recovery key. Otherwise a new
            // Account gets its keys from the Machine that makes it. Keys for
            // another server or email stay for their own retry.
            let unanswered = unanswered
                .take_if(|kept| {
                    kept.server == *pending.client.address() && kept.email == pending.email
                })
                .map(|kept| kept.made);
            let made = match unanswered {
                Some(made) => Some(made),
                None => pending.new_account.then(Made::new).transpose()?,
            };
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
        // A stream this Machine had of the Account goes on: what it wrote
        // and the server never got goes up after the sign-in.
        let mut request = request;
        let reuse = self.reuse_for(client.address(), &request.email).await;
        if let Some(reuse) = &reuse {
            request.machine = reuse.stream;
        }
        let keys = Keys {
            made,
            recovery,
            reuse,
        };
        tokio::spawn(self.complete(pending, client, request, keys))
            .await
            .map_err(|error| {
                tracing::error!(%error, "the sign-in stopped");
                Failure::new(FailureKind::Internal, "The sign-in stopped.")
            })?
    }

    /// Signs in to `client`'s server with `request` for the code numbered
    /// `pending`, with the Account `keys`: makes the Account's stream, saves
    /// the token and signs the Machine in here. Answers the Account.
    ///
    /// The server may still list the old stream's Machine, as after a list of
    /// Accounts that couldn't be read: a new stream then takes the old one's
    /// things over instead ([`Inner::keep`]), and that refusal kept the code.
    /// With no good answer the server may have made the Account anyway, so
    /// the key made for it is kept. A code that got an answer is used up,
    /// whatever comes of keeping the token. The stream of an Account that is
    /// gone isn't the new one's at the same address. The Account key this
    /// Machine kept while it was signed out is taken up again. A sign-in that
    /// can't be kept here is signed out on the server, which would otherwise
    /// list a Machine nobody can sign out.
    ///
    /// # Errors
    ///
    /// What the server or this Machine refused the sign-in with.
    async fn complete(
        self: Arc<Self>,
        pending: u64,
        client: SyncClient,
        mut request: SignInRequest,
        keys: Keys,
    ) -> Result<Arc<Account>, Failure> {
        let mut answer = client.sign_in(&request).await;
        if keys.reuse.is_some()
            && matches!(&answer, Err(error) if error.kind() == Some(ErrorKind::MachineSignedIn))
        {
            tracing::info!(server = %client.address(), "the server still lists the old stream; signing in as a new one");
            request.machine = MachineId::from_uuid(Uuid::new_v4());
            answer = client.sign_in(&request).await;
        }
        let signed = match answer {
            Ok(signed) => signed,
            Err(error) => {
                if error.kind() == Some(ErrorKind::CodeExpired) {
                    let mut sign_in = self.sign_in.lock().await;
                    if take_pending(&mut sign_in, pending).is_some() {
                        sign_in.notice = Some(code_stopped(&request.email));
                    }
                }
                if let Some(made) = keys.made {
                    self.sign_in.lock().await.unanswered = Some(Unanswered {
                        server: client.address().clone(),
                        email: request.email.clone(),
                        made,
                    });
                }
                return Err(sync_failure(&error, client.address()));
            }
        };
        if let Some(reuse) = &keys.reuse
            && reuse.account != signed.account.id
        {
            let _signed_out = client
                .sign_out_machine(&signed.token, request.machine)
                .await;
            return Err(Failure::new(
                FailureKind::SyncServer,
                format!(
                    "{} on {} is a different Account now: the one this Machine was signed out \
                     of no longer exists. Remove that one from this Machine, then sign in.",
                    request.email,
                    client.address()
                ),
            ));
        }
        {
            let mut sign_in = self.sign_in.lock().await;
            let _used = take_pending(&mut sign_in, pending);
            sign_in.notice = None;
        }
        let mut resolved = keys::resolve(&client, &signed, keys.made, keys.recovery).await;
        if resolved.key.is_none()
            && let Some(kept) = keys.reuse.and_then(|reuse| reuse.key)
            && let Ok(kept) = keys::is_known_by(kept, signed.public_key.as_deref())
        {
            resolved.key = Some(kept);
            resolved.notice = None;
        }
        let saved = Saved {
            server: client.address().to_string(),
            email: signed.account.email.to_string(),
            account: signed.account.id.to_string(),
            token: signed.token,
            stream: request.machine.to_string(),
            key: resolved
                .key
                .as_ref()
                .map(|key| SecretText(key.to_base64())),
            wrapped_key: resolved.wrapped,
            public_key: resolved.public,
            signed_out_elsewhere: false,
            alias: None,
        };
        let account = Account::new(&self, saved).ok_or_else(|| {
            Failure::new(
                FailureKind::SyncServer,
                "The Sync server answered the sign-in with an Account this Machine can't read.",
            )
        })?;
        if let Err(failure) = self.keep(&account).await {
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
        // The stream this Machine had of the Account, taken up again, or
        // one the server wouldn't sign in as, which the new one takes over.
        let had = self.store.stream_for(AccountChoice::Account(id));
        let reused = had == Some(stream);
        let listed = super::lock(&self.list).iter().any(|known| known.id == id);
        let took_over = match had {
            Some(old) if !reused && !listed => {
                self.take_over(account, old).await?;
                true
            }
            _ => false,
        };
        if !reused
            && !took_over
            && let Err(error) = self
                .store
                .with(move |store| store.add_stream_as(stream, id))
                .await
        {
            tracing::error!(%error, account = %id, "couldn't make the Account's stream");
            return Err(Failure::new(
                FailureKind::Internal,
                format!("Couldn't keep the Account's events apart. ({error})"),
            ));
        }
        let parked = self.unpark(id);
        // Signing in again where another Machine signed this one out keeps
        // the Alias the user gave it.
        if let Some(parked) = &parked {
            account.set_alias(parked.alias.clone());
        }
        self.add(Arc::clone(account));
        if self.save().await {
            self.note_stream(account.client().address(), account.email(), stream)
                .await;
            return Ok(());
        }
        super::lock(&self.list).retain(|known| !Arc::ptr_eq(known, account));
        account.retire();
        if reused || took_over {
            // Its things and unsent changes stay, as before the sign-in.
            if let Some(parked) = parked {
                // A stream taken over is the one the things are in now.
                let parked = Saved {
                    stream: stream.to_string(),
                    ..parked
                };
                super::lock(&self.away).push(parked);
            }
            return Err(Failure::new(
                FailureKind::Internal,
                format!("Couldn't save the Account in {}.", self.file.display()),
            ));
        }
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
    /// Hands `old`, the live stream the store still has of `account`'s
    /// Account that its server won't sign this Machine in as, over to
    /// `account`'s new stream (ADR 0097): what `old` wrote that the server
    /// never got is carried into the new one and goes up with it. Nothing
    /// of the old one is deleted.
    async fn take_over(&self, account: &Arc<Account>, old: MachineId) -> Result<(), Failure> {
        let (id, stream) = (account.id, account.stream);
        let held_key = crate::sync::account_key(crate::sync::HELD_KEY, id);
        let held = self
            .store
            .meta(&held_key)
            .await
            .ok()
            .flatten()
            .and_then(|held| held.parse::<u64>().ok())
            .unwrap_or(0);
        // What the server held of the old stream says nothing of the new
        // one, so the mark goes in the same transaction: a mark left behind
        // would let a removal count the new stream's events as sent.
        let reset = [(held_key, String::new())];
        let taken = self
            .store
            .with(move |store| store.take_over_stream_noting(old, stream, id, held, &reset))
            .await
            .map_err(|error| {
                tracing::error!(%error, account = %id, "couldn't take the Account's old stream over");
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't keep the Account's events apart. ({error})"),
                )
            })?;
        tracing::info!(account = %id, %old, carried = taken.carried, "a new stream took over one the server still lists");
        super::lock(&self.taken_over).extend(taken.tasks);
        // A daemon that stops before `accounts.json` is written finds the
        // new stream noted, and lists it as signed out here.
        self.note_stream(account.client().address(), account.email(), stream)
            .await;
        self.sign_in
            .lock()
            .await
            .notice
            .get_or_insert_with(|| SIGNED_IN_AGAIN.to_owned());
        Ok(())
    }
}

/// What Settings says after a sign-in that took over a stream the server
/// still listed, as one left from a list of Accounts that couldn't be read.
const SIGNED_IN_AGAIN: &str = "This Machine kept what it held of this Account, and signed in to \
    it as a new Machine: the server still lists the old one, which another of the Account's \
    Machines can sign out. Changes made here that hadn't reached the server go up now.";

/// The keys a sign-in brings: those this Machine made for a new Account, and
/// the Recovery key the user typed for one that exists.
struct Keys {
    made: Option<Made>,
    recovery: Option<ensemblr_crypto::RecoveryKey>,
    /// The stream this Machine had of the Account, taken up again.
    reuse: Option<Reuse>,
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
