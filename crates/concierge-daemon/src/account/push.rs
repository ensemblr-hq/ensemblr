//! The push socket: while this Machine is signed in, one WebSocket to the
//! Sync server, opened again whenever it drops.

use std::sync::Weak;
use std::time::Duration;

use concierge_sync::client::SyncClient;
use concierge_sync::wire::{MachineToken, Push};
use tokio::time::{Instant, sleep};

use super::{Inner, SIGNED_OUT_ELSEWHERE, Signal};
use crate::sync::Backoff;

/// How long a socket has to stay open for the next drop to start the
/// waits over from [`FIRST_WAIT`]; a server that closes every socket at
/// once is tried no more often than one that refuses them.
const SETTLED: Duration = Duration::from_mins(1);

/// Keeps the push socket open for `token` until the server signs this
/// Machine out, or the task is aborted on sign-out or shutdown.
pub(super) async fn run(account: Weak<Inner>, client: SyncClient, token: MachineToken) {
    let server = client.address().to_string();
    let mut backoff = Backoff::default();
    loop {
        match client.connect_push(&token).await {
            Ok(mut socket) => {
                tracing::info!(%server, "the Sync server's push socket is open");
                let opened = Instant::now();
                tell(&account, Signal::SocketOpened);
                loop {
                    match socket.next().await {
                        Some(Ok(Push::SignedOut)) => {
                            signed_out(&account, &token).await;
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
                signed_out(&account, &token).await;
                return;
            }
            Err(error) => {
                tracing::warn!(%server, %error, "couldn't open the push socket");
            }
        }
        if account.strong_count() == 0 {
            return;
        }
        sleep(backoff.next_wait()).await;
    }
}

/// Tells the sync engine, if the Account still exists.
fn tell(account: &Weak<Inner>, signal: Signal) {
    if let Some(account) = account.upgrade() {
        account.signal(signal);
    }
}

/// Signs this Machine out here, if `token` is still the one it holds.
async fn signed_out(account: &Weak<Inner>, token: &MachineToken) {
    let Some(account) = account.upgrade() else {
        return;
    };
    tracing::info!("the Sync server signed this Machine out");
    account
        .forget_token(token, Some(SIGNED_OUT_ELSEWHERE.to_owned()))
        .await;
}
