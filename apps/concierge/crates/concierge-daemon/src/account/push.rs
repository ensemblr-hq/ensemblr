//! The push socket: while this Machine is signed in to an Account, one
//! WebSocket to its Sync server, opened again whenever it drops.

use std::sync::Weak;
use std::time::Duration;

use ensemblr_sync::wire::Push;
use tokio::time::Instant;

use super::{Account, Signal};
use crate::sync::Backoff;

/// How long a socket has to stay open for the next drop to start the
/// waits over from [`FIRST_WAIT`]; a server that closes every socket at
/// once is tried no more often than one that refuses them.
const SETTLED: Duration = Duration::from_mins(1);

/// Keeps `account`'s push socket open until the server signs this Machine
/// out of it, or the task is aborted on sign-out or shutdown. A wake cuts the
/// wait between two tries short and starts the waits over, one that fell into
/// the try or the open socket before it too (ADR 0334).
pub(super) async fn run(account: Weak<Account>) {
    let Some((client, token)) = account
        .upgrade()
        .map(|account| (account.client().clone(), account.token().clone()))
    else {
        return;
    };
    let server = client.address().to_string();
    let mut backoff = Backoff::default();
    loop {
        let since = ensemblr_host::awake::slept();
        match client.connect_push(&token).await {
            Ok(mut socket) => {
                tracing::info!(%server, "the Sync server's push socket is open");
                let opened = Instant::now();
                tell(&account, Signal::SocketOpened);
                loop {
                    match socket.next().await {
                        Some(Ok(Push::SignedOut)) => {
                            signed_out(&account).await;
                            return;
                        }
                        Some(Ok(push)) => tell(&account, Signal::Pushed(push)),
                        Some(Err(error)) => {
                            tracing::warn!(%server, %error, "the push socket broke");
                            break;
                        }
                        None => {
                            tracing::info!(%server, "the Sync server closed the push socket");
                            break;
                        }
                    }
                }
                if opened.elapsed() >= SETTLED {
                    backoff.reset();
                }
            }
            Err(error) if error.is_signed_out() => {
                signed_out(&account).await;
                return;
            }
            Err(error) => {
                tracing::warn!(%server, %error, "couldn't open the push socket");
            }
        }
        if account.strong_count() == 0 {
            return;
        }
        if ensemblr_host::awake::rest(backoff.next_wait(), since).await {
            backoff.reset();
        }
    }
}

/// Tells the sync engine, if the Account still exists.
fn tell(account: &Weak<Account>, signal: Signal) {
    if let Some(account) = account.upgrade() {
        account.signal(signal);
    }
}

/// Signs this Machine out of the Account here, if it still holds it.
async fn signed_out(account: &Weak<Account>) {
    let Some(account) = account.upgrade() else {
        return;
    };
    let Some(registry) = account.registry() else {
        return;
    };
    tracing::info!(account = %account.id, "the Sync server signed this Machine out");
    registry.forget_elsewhere(&account).await;
}
