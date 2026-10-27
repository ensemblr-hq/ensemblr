//! What runs while this Machine is signed in: the rounds, at most one at a
//! time, and the push socket that asks for them. A round starts when the
//! socket opens, when the server pushes `Events`, a second after this
//! Machine writes (so a burst goes in one round), and every five minutes in
//! case a push was missed. One that fails is tried again after a wait that
//! doubles up to a minute. Nothing polls faster than that (ADR 0108).

use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::SyncStatus;
use ensemblr_sync::wire::Push;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio::time::sleep;

use super::{Session, round, signed_out_if_current};
use crate::shared::Shared;
use crate::sync::port::SyncProblem;

/// How long after this Machine writes a round sends it.
const DEBOUNCE: Duration = Duration::from_secs(1);

/// How often a round runs whatever was pushed.
const FALLBACK_EVERY: Duration = Duration::from_mins(5);

/// The first wait after a failure, and the longest.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_mins(1);

/// What asks for a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// This Machine wrote: wait a second for more.
    Wrote,
    /// The server has something: now.
    Now,
}

/// Starts the rounds and the push socket for `session`: their tasks, to
/// stop when it ends.
pub(super) fn spawn(shared: &Arc<Shared>, session: &Arc<Session>) -> Vec<AbortHandle> {
    let (asks, asked) = mpsc::unbounded_channel();
    let own = session.file.machine;
    let written = shared.state.store().subscribe();
    let wrote = asks.clone();
    // The log tells its subscribers on a std channel; a thread waits on it
    // and is done once the rounds are.
    let _watcher = std::thread::Builder::new()
        .name("ensemblr-sync-writes".to_owned())
        .spawn(move || {
            while let Ok(batch) = written.recv() {
                if batch.iter().any(|event| event.id.machine == own)
                    && wrote.send(Ask::Wrote).is_err()
                {
                    return;
                }
            }
        });
    let rounds = tokio::spawn(rounds(Arc::downgrade(shared), asked));
    let pushes = tokio::spawn(pushes(Arc::downgrade(shared), Arc::clone(session), asks));
    vec![rounds.abort_handle(), pushes.abort_handle()]
}

async fn rounds(shared: Weak<Shared>, mut asked: mpsc::UnboundedReceiver<Ask>) {
    let mut failed: Option<Duration> = None;
    loop {
        let wait = failed.unwrap_or(FALLBACK_EVERY);
        let ask = tokio::select! {
            ask = asked.recv() => ask,
            () = sleep(wait) => Some(Ask::Now),
        };
        let Some(ask) = ask else {
            return;
        };
        if ask == Ask::Wrote {
            sleep(DEBOUNCE).await;
        }
        // One round answers every ask that came meanwhile.
        while asked.try_recv().is_ok() {}
        let Some(shared) = shared.upgrade() else {
            return;
        };
        failed = match round(&shared).await {
            Ok(()) => None,
            Err(SyncProblem::NotSignedIn) => return,
            Err(_) => Some(failed.map_or(FIRST_WAIT, |wait| (wait * 2).min(LONGEST_WAIT))),
        };
    }
}

async fn pushes(shared: Weak<Shared>, session: Arc<Session>, asks: mpsc::UnboundedSender<Ask>) {
    let mut wait = FIRST_WAIT;
    loop {
        match session.client.connect_push(&session.token).await {
            Ok(mut socket) => {
                wait = FIRST_WAIT;
                let _ = asks.send(Ask::Now);
                while let Some(push) = socket.next().await {
                    match push {
                        Ok(Push::Events) => {
                            let _ = asks.send(Ask::Now);
                        }
                        Ok(Push::SignedOut) => return signed_out_elsewhere(&shared, &session),
                        Ok(Push::TurnStarted { turn }) => {
                            if let Some(shared) = shared.upgrade() {
                                crate::lease::taken_elsewhere(&shared, &turn);
                            }
                        }
                        Ok(Push::TurnEnded { task, .. }) => {
                            // A lease that waits for this one claims now.
                            if let Some(shared) = shared.upgrade() {
                                crate::lease::nudge(&shared, WorkspaceId::from_uuid(task));
                            }
                        }
                        Ok(_) => {}
                        Err(error) if error.is_signed_out() => {
                            return signed_out_elsewhere(&shared, &session);
                        }
                        Err(error) => {
                            tracing::debug!(%error, "the push socket closed");
                            break;
                        }
                    }
                }
            }
            Err(error) if error.is_signed_out() => {
                return signed_out_elsewhere(&shared, &session);
            }
            Err(error) => tracing::debug!(%error, "couldn't open the push socket"),
        }
        sleep(wait).await;
        wait = (wait * 2).min(LONGEST_WAIT);
    }
}

fn signed_out_elsewhere(shared: &Weak<Shared>, session: &Arc<Session>) {
    if let Some(shared) = shared.upgrade()
        && signed_out_if_current(&shared, session, SyncStatus::SignedOutElsewhere)
    {
        tracing::warn!("another Machine signed this one out");
    }
}
