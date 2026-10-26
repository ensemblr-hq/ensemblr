//! Builder A: this Machine's Account (ADR 0065, 0070, 0098). Signing in
//! with the mailed code, a new Account's keys and its Recovery key shown
//! once, an existing Account opened with its Recovery key, the Account
//! file (`account.json` in the data dir, 0600, never in the store), and
//! signing out. One Account per Ensemblr database (Q9): the stream is the
//! log's Machine id, and an Account it went to before is the only one it
//! goes to.

mod file;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};

use ensemblr_base::SignInCode;
use ensemblr_core::{EmailAddress, MachineId};
use ensemblr_crypto::{
    AccountKey, CollaboratorKeyPair, CryptoError, RecoveryKey, WrappedKey, unwrap, wrap,
};
use ensemblr_protocol::{Failure, Response, SyncFailure, SyncResponse, SyncStatus};
use ensemblr_sync::client::{ServerAddress, SyncClient, SyncError};
use ensemblr_sync::wire::{
    App, AppSignIn, ErrorKind, MachineToken, NewAccountKeys, ServerInfo, SignInRequest, SignedIn,
};

use super::engine::{self, Pending, Session};
use crate::shared::Shared;

pub(crate) use file::AccountFile;

/// The `sync_meta` key of the Account this database's stream went to.
pub(super) const SYNCED_ACCOUNT: &str = "synced_account";

fn sync(failure: SyncFailure) -> Failure {
    Failure::Sync(failure)
}

/// `Sync(CodeSent)` once `server` mailed a code to `email`.
pub(super) async fn request_code(
    shared: &Arc<Shared>,
    server: String,
    email: EmailAddress,
) -> Result<Response, Failure> {
    let engine = &shared.sync.engine;
    if engine.session().is_some() {
        return Err(sync(SyncFailure::AlreadySignedIn));
    }
    let (client, _) = reach(&server).await?;
    let sent = client.request_code(&email).await.map_err(refused_code)?;
    engine.set_pending(Pending {
        server: client.address().as_str().to_owned(),
        email,
        new_account: sent.new_account,
    });
    Ok(Response::Sync(SyncResponse::CodeSent))
}

/// The client of `server` once it says it is a Sync server that keeps the
/// apps apart, and what it said.
async fn reach(server: &str) -> Result<(SyncClient, ServerInfo), Failure> {
    let address = ServerAddress::parse(server).map_err(|_| {
        sync(SyncFailure::InvalidServer {
            server: server.to_owned(),
        })
    })?;
    let client = SyncClient::new(address);
    let info = client.server_info().await.map_err(|error| match error {
        SyncError::Unreachable { .. } => sync(SyncFailure::ServerUnreachable),
        _ => sync(SyncFailure::InvalidServer {
            server: server.to_owned(),
        }),
    })?;
    if !info.apps.contains(&App::Ensemblr) {
        return Err(sync(SyncFailure::ServerTooOld));
    }
    Ok((client, info))
}

/// What a refused code request or sign-in is to the app.
fn refused_code(error: SyncError) -> Failure {
    match error {
        SyncError::Unreachable { .. } => sync(SyncFailure::ServerUnreachable),
        SyncError::Refused(body) if body.kind == ErrorKind::MachineSignedIn => {
            sync(SyncFailure::AlreadySignedIn)
        }
        SyncError::Refused(_) => sync(SyncFailure::CodeRefused),
        SyncError::Local { .. } => Failure::Internal,
        SyncError::NotSyncServer { .. } | SyncError::UnsupportedApi { .. } => {
            sync(SyncFailure::ServerTooOld)
        }
    }
}

/// `Sync(SignedIn)` once this Machine is signed in.
pub(super) async fn sign_in(
    shared: &Arc<Shared>,
    server: String,
    email: EmailAddress,
    code: String,
    recovery_key: Option<String>,
) -> Result<Response, Failure> {
    let engine = &shared.sync.engine;
    if engine.session().is_some() {
        return Err(sync(SyncFailure::AlreadySignedIn));
    }
    let code = SignInCode::parse(code.trim()).map_err(|_| sync(SyncFailure::InvalidCode))?;
    let (client, info) = reach(&server).await?;
    let pending = engine
        .pending()
        .filter(|pending| pending.server == client.address().as_str() && pending.email == email);
    let new_account = pending
        .as_ref()
        .map_or(recovery_key.is_none(), |pending| pending.new_account);
    let recovery = match (new_account, recovery_key) {
        (true, _) => None,
        (false, None) => return Err(sync(SyncFailure::RecoveryKeyNeeded)),
        (false, Some(text)) => {
            Some(RecoveryKey::parse(&text).map_err(|_| sync(SyncFailure::RecoveryKeyWrong))?)
        }
    };
    let fresh = new_account.then(new_keys).transpose()?;
    let machine = shared.state.store().machine();
    let request = AppSignIn {
        request: SignInRequest {
            email: email.clone(),
            code,
            machine,
            machine_name: machine_name(),
            new_account_keys: fresh.as_ref().map(|fresh| fresh.keys.clone()),
        },
        app: App::Ensemblr,
    };
    let signed = client.sign_in_as(&request).await.map_err(refused_code)?;
    let token = signed.token.clone();
    let opened = open_account(&signed, fresh, recovery.as_ref());
    let (key, shown) = match opened {
        Ok(opened) => opened,
        Err(failure) => {
            leave(&client, &token, machine).await;
            return Err(failure);
        }
    };
    if let Err(failure) = check_stream(shared, &signed) {
        leave(&client, &token, machine).await;
        return Err(failure);
    }
    let file = AccountFile {
        server: client.address().as_str().to_owned(),
        email: signed.account.email.clone(),
        account: signed.account.id,
        machine,
        token: token.as_str().to_owned(),
        key: key.to_base64(),
    };
    if let Err(error) = file.write(engine.account_file()) {
        tracing::error!(%error, "couldn't write the Account file");
        leave(&client, &token, machine).await;
        return Err(Failure::Internal);
    }
    remember_stream(shared, &signed);
    let machines = client
        .account(&token)
        .await
        .map(|state| state.machines)
        .unwrap_or_default();
    let session = session_of(file, info.max_file).map_err(|_| Failure::Internal)?;
    engine::signed_in(shared, session, machines);
    let account = engine::account_view(engine).ok_or(Failure::Internal)?;
    tracing::info!(account = %signed.account.id, "this Machine signed in");
    Ok(Response::Sync(SyncResponse::SignedIn {
        account,
        recovery_key: shown,
    }))
}

/// A new Account's key, the Recovery key it is wrapped with, and what the
/// server keeps of them.
struct Fresh {
    key: AccountKey,
    recovery: RecoveryKey,
    keys: NewAccountKeys,
}

fn new_keys() -> Result<Fresh, Failure> {
    let internal = |error: CryptoError| {
        tracing::error!(%error, "couldn't make an Account's keys");
        Failure::Internal
    };
    let key = AccountKey::generate().map_err(internal)?;
    let recovery = RecoveryKey::generate().map_err(internal)?;
    let wrapped = wrap(&key, &recovery).map_err(internal)?;
    let keys = NewAccountKeys {
        wrapped_key: wrapped.to_base64(),
        public_key: CollaboratorKeyPair::of(&key).public().to_base64(),
    };
    Ok(Fresh {
        key,
        recovery,
        keys,
    })
}

/// The Account key, and the Recovery key to show once for a new Account:
/// the one made here when the server kept this sign-in's keys, or the one
/// `recovery` unwraps.
fn open_account(
    signed: &SignedIn,
    fresh: Option<Fresh>,
    recovery: Option<&RecoveryKey>,
) -> Result<(AccountKey, Option<String>), Failure> {
    if let Some(fresh) = fresh {
        // The address had an Account after all, made in between.
        if signed.wrapped_key.as_deref() != Some(fresh.keys.wrapped_key.as_str()) {
            return Err(sync(SyncFailure::RecoveryKeyNeeded));
        }
        return Ok((fresh.key, Some(fresh.recovery.to_string())));
    }
    let wrong = || sync(SyncFailure::RecoveryKeyWrong);
    let wrapped = signed
        .wrapped_key
        .as_deref()
        .ok_or_else(wrong)
        .and_then(|text| WrappedKey::from_base64(text).map_err(|_| wrong()))?;
    let recovery = recovery.ok_or_else(|| sync(SyncFailure::RecoveryKeyNeeded))?;
    let key = unwrap(&wrapped, recovery).map_err(|_| wrong())?;
    Ok((key, None))
}

/// Refuses an Account other than the one this database's stream went to.
fn check_stream(shared: &Shared, signed: &SignedIn) -> Result<(), Failure> {
    let synced = shared
        .state
        .store()
        .read(|connection| engine::meta_get(connection, SYNCED_ACCOUNT))
        .map_err(|_| Failure::Internal)?;
    match synced {
        Some(account) if account != signed.account.id.to_string() => {
            Err(sync(SyncFailure::OtherAccountsStream))
        }
        _ => Ok(()),
    }
}

fn remember_stream(shared: &Shared, signed: &SignedIn) {
    let account = signed.account.id.to_string();
    let kept = shared
        .state
        .store()
        .local(|transaction| engine::meta_set(transaction, SYNCED_ACCOUNT, &account));
    if let Err(error) = kept {
        tracing::warn!(%error, "couldn't note the Account this Machine's stream goes to");
    }
}

/// Signs this Machine out again after a sign-in it can't finish. Its
/// Account had other Machines, so this deletes nothing.
async fn leave(client: &SyncClient, token: &MachineToken, machine: MachineId) {
    if let Err(error) = client.sign_out_machine(token, machine).await {
        tracing::warn!(%error, "couldn't sign out a sign-in left unfinished");
    }
}

/// What this Machine calls itself on the server: its host name, so the
/// Account's other Machines, Concierge's too, can tell it apart.
fn machine_name() -> String {
    let uname = rustix::system::uname();
    let host = uname.nodename().to_string_lossy();
    let host = host.trim();
    if host.is_empty() {
        "This Machine (Ensemblr)".to_owned()
    } else {
        format!("{host} (Ensemblr)")
    }
}

/// The session `file` keeps.
pub(super) fn session_of(file: AccountFile, max_file: Option<u64>) -> Result<Session, CryptoError> {
    let key = AccountKey::from_base64(&file.key)?;
    let address = ServerAddress::parse(&file.server).map_err(|_| CryptoError::Malformed {
        what: "server address",
    })?;
    Ok(Session {
        client: SyncClient::new(address),
        token: MachineToken::new(file.token.clone()),
        pair: CollaboratorKeyPair::of(&key),
        key,
        file,
        max_file: AtomicU64::new(max_file.unwrap_or(engine::DEFAULT_MAX_FILE)),
        checked: AtomicBool::new(max_file.is_some()),
    })
}

/// `Sync(SignedOut)` once this Machine is signed out.
pub(super) async fn sign_out(
    shared: &Arc<Shared>,
    this_machine_only: bool,
) -> Result<Response, Failure> {
    let engine = &shared.sync.engine;
    let session = engine.session().ok_or(sync(SyncFailure::NotSignedIn))?;
    if !this_machine_only {
        // What is unsent goes up first; a round that can't says so below.
        if let Err(problem) = engine::round(shared).await {
            tracing::info!(%problem, "the round before signing out didn't finish");
        }
        let last = shared
            .state
            .store()
            .last_own()
            .map_err(|_| Failure::Internal)?;
        let count = engine.unsent(last);
        if count > 0 {
            return Err(sync(SyncFailure::UnsentChanges { count }));
        }
    }
    let account_deleted = match session
        .client
        .sign_out_machine(&session.token, session.file.machine)
        .await
    {
        Ok(deleted) => deleted,
        // Signed out already, elsewhere.
        Err(error) if error.is_signed_out() => false,
        Err(SyncError::Refused(body)) if body.kind == ErrorKind::NotFound => false,
        Err(SyncError::Unreachable { .. }) => return Err(sync(SyncFailure::ServerUnreachable)),
        Err(error) => {
            tracing::warn!(%error, "the server refused to sign this Machine out");
            return Err(Failure::Internal);
        }
    };
    engine::signed_out(shared, SyncStatus::SignedOut);
    tracing::info!(account_deleted, "this Machine signed out");
    Ok(Response::Sync(SyncResponse::SignedOut { account_deleted }))
}

#[cfg(test)]
mod tests;
