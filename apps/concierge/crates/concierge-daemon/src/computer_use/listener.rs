//! The private socket `concierge-computer-use-mcp` forwards tool calls on.
//! It sits beside the daemon's socket, in the directory only the user can
//! enter, with mode 0600, and takes only this user's processes holding a
//! launch's token.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use concierge_computer_use::ToolFailure;
use concierge_computer_use::wire::{
    self, CallOutcome, CallReply, CallRequest, Hello, HelloReply, WireError,
};
use concierge_core::TaskId;
use tokio::io::BufReader;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use crate::registry::Registry;
use crate::socket::{self, SocketError};

/// The socket's name, beside `daemon.sock`.
pub(crate) const SOCKET_NAME: &str = "computer-use.sock";

/// How long the MCP server gets to say hello.
const HELLO_PATIENCE: Duration = Duration::from_secs(5);

/// What a wrong or stale token is told.
const REFUSED: &str = "Computer use refused this connection: its token isn't one the daemon gave \
    out, or the claude it was given to has stopped.";

/// Makes the socket at `path`, clearing one a dead daemon left.
pub(crate) fn listen(path: &Path) -> Result<UnixListener, SocketError> {
    socket::listen(path)
}

/// Serves MCP servers until shutdown, then waits for their connections to
/// close.
pub(crate) async fn accept(
    listener: UnixListener,
    registry: Arc<Registry>,
    mut stopping: watch::Receiver<bool>,
) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    if !socket::is_same_user(&stream) {
                        tracing::warn!("refused a Computer use connection from another user");
                        continue;
                    }
                    connections.spawn(serve(stream, Arc::clone(&registry), stopping.clone()));
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't accept a Computer use connection");
                    sleep(Duration::from_millis(100)).await;
                }
            },
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            _ = stopping.changed() => break,
        }
    }
    drop(listener);
    while connections.join_next().await.is_some() {}
}

/// Serves one MCP server: its hello, then its calls, one at a time.
async fn serve(stream: UnixStream, registry: Arc<Registry>, mut stopping: watch::Receiver<bool>) {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let hello: Hello = match timeout(
        HELLO_PATIENCE,
        wire::read_message(&mut reader, wire::MAX_HELLO),
    )
    .await
    {
        Ok(Ok(Some(hello))) => hello,
        Ok(Ok(None)) | Err(_) => return,
        Ok(Err(error)) => {
            tracing::info!(%error, "a Computer use server sent an unreadable hello");
            return;
        }
    };
    let broker = &registry.shared.computer_use;
    let Some(task) = broker.launch_of(&hello.task, &hello.token) else {
        tracing::warn!("refused a Computer use connection with a wrong token");
        let refused = HelloReply::Refused {
            reason: REFUSED.to_owned(),
        };
        if let Err(error) = wire::write_message(&mut writer, &refused).await {
            tracing::debug!(%error, "couldn't tell a Computer use server why it was refused");
        }
        return;
    };
    if wire::write_message(&mut writer, &HelloReply::Welcome)
        .await
        .is_err()
    {
        return;
    }
    tracing::debug!(%task, "a Computer use server connected");
    loop {
        tokio::select! {
            served = serve_call(&registry, &hello, task, &mut reader, &mut writer) => match served {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    tracing::info!(%task, %error, "closing a Computer use connection");
                    break;
                }
            },
            _ = stopping.changed() => break,
        }
    }
}

/// Reads one call and answers it. `false` once the server hung up.
async fn serve_call(
    registry: &Arc<Registry>,
    hello: &Hello,
    task: TaskId,
    reader: &mut BufReader<OwnedReadHalf>,
    writer: &mut OwnedWriteHalf,
) -> Result<bool, WireError> {
    let Some(CallRequest { id, call }) = wire::read_message(reader, wire::MAX_REQUEST).await?
    else {
        return Ok(false);
    };
    let broker = &registry.shared.computer_use;
    // The launch may have ended since the hello; its token goes with it.
    // A call the MCP server should have refused never reaches the session:
    // the daemon checks it whoever sent it.
    let outcome = if broker.launch_of(&hello.task, &hello.token).is_none() {
        CallOutcome::Err(ToolFailure::new(REFUSED))
    } else if let Err(error) = call.validate() {
        CallOutcome::Err(ToolFailure::new(error.to_string()))
    } else {
        broker.call(registry, task, &call).await.into()
    };
    wire::write_message(writer, &CallReply { id, outcome }).await?;
    Ok(true)
}
