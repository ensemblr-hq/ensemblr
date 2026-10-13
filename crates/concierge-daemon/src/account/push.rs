//! The push socket: while this Machine is signed in, one WebSocket to the
//! Sync server, opened again whenever it drops.

use std::sync::Weak;
use std::time::Duration;

use concierge_sync::client::SyncClient;
use concierge_sync::wire::{MachineToken, Push};
use tokio::time::{Instant, sleep};

use super::{Inner, SIGNED_OUT_ELSEWHERE};

/// The first wait before opening a dropped socket again.
const FIRST_WAIT: Duration = Duration::from_secs(1);

/// The longest wait between tries.
const LONGEST_WAIT: Duration = Duration::from_mins(1);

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
                loop {
                    match socket.next().await {
                        Some(Ok(Push::SignedOut)) => {
                            signed_out(&account, &token).await;
                            return;
                        }
                        Some(Ok(_)) => {}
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
                    backoff = Backoff::default();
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

/// The waits between tries: doubling from [`FIRST_WAIT`] up to
/// [`LONGEST_WAIT`], each somewhere between half and all of it, so Machines
/// that lost the server together don't come back together.
#[derive(Debug)]
struct Backoff {
    wait: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self { wait: FIRST_WAIT }
    }
}

impl Backoff {
    fn next_wait(&mut self) -> Duration {
        let wait = self.wait;
        self.wait = (wait * 2).min(LONGEST_WAIT);
        let mut random = [0; 4];
        // Without randomness every wait is the full one, which still works.
        let fraction = getrandom::fill(&mut random).map_or(1.0, |()| {
            f64::from(u32::from_le_bytes(random)) / f64::from(u32::MAX)
        });
        wait.mul_f64(0.5 + fraction / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Backoff, FIRST_WAIT, LONGEST_WAIT};

    #[test]
    fn the_waits_double_up_to_a_minute_with_jitter() {
        let mut backoff = Backoff::default();
        let mut full = FIRST_WAIT;
        for _ in 0..10 {
            let wait = backoff.next_wait();
            assert!(wait >= full / 2 && wait <= full, "{wait:?} for {full:?}");
            full = (full * 2).min(LONGEST_WAIT);
        }
        assert_eq!(full, LONGEST_WAIT);
        assert!(backoff.next_wait() <= Duration::from_mins(1));
    }
}
