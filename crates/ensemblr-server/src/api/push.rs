//! `GET /v1/push`: the WebSocket the server pushes to a Machine down.
//!
//! The token is checked before the upgrade. After it, the socket is pinged
//! and its token checked again at each push interval, which is how a
//! Machine signed out with the CLI hears of it. A Machine signed out
//! through the API hears at once, through the hub. A socket that leaves
//! two pings in a row unanswered is closed, and so is one that sends a
//! message over 4 KiB, one that takes a push interval to take a message,
//! and one the hub dropped: too far behind, or past its Machine's cap.

use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{
    CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code,
    rejection::WebSocketUpgradeRejection,
};
use axum::response::{IntoResponse, Response};
use ensemblr_base::MachineId;
use ensemblr_sync::wire::Push;
use tokio::sync::mpsc::Receiver;
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};

use super::extract::Authenticated;
use super::{ApiError, AppState};
use crate::hub::Command;
use crate::secret::Hash;

/// `GET /v1/push`.
pub(super) async fn push(
    State(state): State<AppState>,
    signed_in: Authenticated,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let upgrade = match upgrade {
        Ok(upgrade) => upgrade,
        Err(rejection) => return ApiError::invalid(rejection.body_text()).into_response(),
    };
    let machine = signed_in.owner.machine;
    let token_hash = signed_in.token_hash;
    // Joined before the answer goes out, so a Machine that sees the socket
    // open, then asks for the run requests waiting for it, misses none made
    // in between: each is either waiting or pushed (ADR 0078, 0092). An
    // upgrade that fails leaves again.
    let hub = Arc::clone(&state.0.hub);
    let joined = hub.join(machine);
    let id = joined.0;
    // Events, blobs and the rest go up over HTTP (ADR 0073, 0074); a
    // Machine sends nothing up this socket but pongs.
    upgrade
        .max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_failed_upgrade(move |_| hub.leave(machine, id))
        .on_upgrade(move |socket| run(socket, state, machine, token_hash, joined))
}

/// The largest message a Machine may send. It sends nothing but pongs, even
/// since events travel (they go up over HTTP), so anything bigger is a
/// mistake or an attack, and ends the socket.
const MAX_MESSAGE: usize = 4 * 1024;
/// How many pings in a row may go unanswered before the socket is closed.
const MAX_UNANSWERED_PINGS: u32 = 2;

/// Why a socket ends.
enum End {
    /// Its Machine was signed out: push that, then close.
    SignedOut,
    /// The server is stopping.
    Stopping,
    /// The Machine answered none of the last pings.
    Silent,
    /// The hub let go of it: it fell too far behind, or its Machine opened
    /// too many.
    Dropped,
    /// The Machine closed it, or it broke.
    Gone,
}

/// Serves one socket until it ends. `joined` is its place in the hub, which
/// it leaves at the end.
async fn run(
    mut socket: WebSocket,
    state: AppState,
    machine: MachineId,
    token_hash: Hash,
    joined: (u64, Receiver<Command>),
) {
    let hub = Arc::clone(&state.0.hub);
    let (id, mut commands) = joined;
    let mut stopping = hub.stopping();
    // `wait_for`'s guard isn't `Send`; drop it before the loop holds it.
    let stopped = async move {
        let _ = stopping.wait_for(|stopping| *stopping).await;
    };
    tokio::pin!(stopped);
    let period = state.0.config.push_interval;
    let mut ticks = interval_at(Instant::now() + period, period);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tracing::debug!(%machine, "a push socket opened");
    let mut unanswered: u32 = 0;
    let end = loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::SignedOut) => break End::SignedOut,
                Some(Command::Push(text)) => {
                    if !send(&mut socket, Message::Text(text.as_ref().into()), period).await {
                        break End::Gone;
                    }
                }
                None => break End::Dropped,
            },
            _ = ticks.tick() => {
                let signed_in = state
                    .store(move |store| store.token_is_signed_in(&token_hash))
                    .await;
                // When the database fails, the next tick asks again.
                if matches!(signed_in, Ok(false)) {
                    break End::SignedOut;
                }
                if unanswered >= MAX_UNANSWERED_PINGS {
                    break End::Silent;
                }
                if !send(&mut socket, Message::Ping(Bytes::new()), period).await {
                    break End::Gone;
                }
                unanswered += 1;
            },
            message = socket.recv() => match message {
                None | Some(Err(_) | Ok(Message::Close(_))) => break End::Gone,
                Some(Ok(Message::Pong(_))) => unanswered = 0,
                // Machines send nothing else.
                Some(Ok(_)) => {}
            },
            () = &mut stopped => break End::Stopping,
        }
    };
    hub.leave(machine, id);
    match end {
        End::SignedOut => {
            if let Ok(text) = serde_json::to_string(&Push::SignedOut)
                && send(&mut socket, Message::Text(text.into()), period).await
            {
                close(socket, (close_code::NORMAL, "signed out"), period).await;
            }
        }
        End::Stopping => {
            close(socket, (close_code::AWAY, "the server is stopping"), period).await;
        }
        End::Silent => {
            tracing::debug!(%machine, "a push socket answered no pings");
            close(socket, (close_code::POLICY, "no answer to pings"), period).await;
        }
        End::Dropped => {
            tracing::debug!(%machine, "the hub dropped a push socket");
            close(socket, (close_code::POLICY, "too far behind"), period).await;
        }
        End::Gone => {}
    }
    tracing::debug!(%machine, "a push socket closed");
}

/// Sends `message` down `socket`, and says whether it went within `limit`.
/// A send waits for the Machine to take it, and one that stopped reading
/// would hold the socket's loop, its pings included, for good.
async fn send(socket: &mut WebSocket, message: Message, limit: Duration) -> bool {
    matches!(timeout(limit, socket.send(message)).await, Ok(Ok(())))
}

/// Closes `socket` with `code` and its reason, ignoring a socket that is
/// already gone or doesn't take the frame within `limit`.
async fn close(mut socket: WebSocket, (code, reason): (u16, &'static str), limit: Duration) {
    let frame = Message::Close(Some(CloseFrame {
        code,
        reason: reason.into(),
    }));
    send(&mut socket, frame, limit).await;
}
