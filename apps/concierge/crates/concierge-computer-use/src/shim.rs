//! The tool handler of `concierge-computer-use-mcp`: every call goes to the
//! daemon, which holds the session, the consent and the kill switch.

use std::env;
use std::fmt;
use std::path::PathBuf;

use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};

use crate::backend::BoxFuture;
use crate::mcp::ToolHandler;
use crate::tool::{ToolCall, ToolFailure, ToolOutput};
use crate::wire::{
    self, CallReply, CallRequest, Hello, HelloReply, SOCKET_VARIABLE, TASK_VARIABLE, TOKEN_VARIABLE,
};

/// Why the binary can't start.
#[derive(Debug, thiserror::Error)]
pub enum ShimError {
    /// A variable the daemon sets is missing: something other than the
    /// daemon started the binary.
    #[error("{0} isn't set; only the Concierge daemon starts this program")]
    Missing(&'static str),
}

/// Forwards each tool call to the daemon over its Computer use socket. It
/// connects with the first call, and again after a dropped connection,
/// sending the call on the new one when the old one failed before the
/// daemon could read it.
pub struct Forwarder {
    socket: PathBuf,
    hello: Hello,
    connection: Option<Connection>,
    next: u64,
}

impl fmt::Debug for Forwarder {
    // The token stays out of logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Forwarder")
            .field("socket", &self.socket)
            .field("task", &self.hello.task)
            .field("connected", &self.connection.is_some())
            .finish_non_exhaustive()
    }
}

struct Connection {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl Forwarder {
    /// A forwarder for `task` that reaches the daemon at `socket` with
    /// `token`.
    #[must_use]
    pub fn new(socket: impl Into<PathBuf>, task: String, token: String) -> Self {
        Self {
            socket: socket.into(),
            hello: Hello { task, token },
            connection: None,
            next: 0,
        }
    }

    /// A forwarder from the variables the daemon puts in the binary's
    /// environment.
    ///
    /// # Errors
    ///
    /// [`ShimError::Missing`] for a variable that isn't set.
    pub fn from_env() -> Result<Self, ShimError> {
        let read = |name| {
            env::var(name)
                .ok()
                .filter(|value| !value.is_empty())
                .ok_or(ShimError::Missing(name))
        };
        Ok(Self::new(
            read(SOCKET_VARIABLE)?,
            read(TASK_VARIABLE)?,
            read(TOKEN_VARIABLE)?,
        ))
    }

    async fn connect(&self) -> Result<Connection, ToolFailure> {
        let unreachable = |error: &dyn fmt::Display| {
            ToolFailure::new(format!(
                "Couldn't reach the Concierge daemon for Computer use: {error}"
            ))
        };
        let stream = UnixStream::connect(&self.socket)
            .await
            .map_err(|error| unreachable(&error))?;
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        wire::write_message(&mut writer, &self.hello)
            .await
            .map_err(|error| unreachable(&error))?;
        match wire::read_message(&mut reader, wire::MAX_HELLO).await {
            Ok(Some(HelloReply::Welcome)) => Ok(Connection { reader, writer }),
            Ok(Some(HelloReply::Refused { reason })) => Err(ToolFailure::new(reason)),
            Ok(None) => Err(unreachable(&"it hung up")),
            Err(error) => Err(unreachable(&error)),
        }
    }

    /// A new connection with `request` sent on it.
    async fn connect_and_send(&self, request: &CallRequest) -> Result<Connection, ToolFailure> {
        let mut connection = self.connect().await?;
        wire::write_message(&mut connection.writer, request)
            .await
            .map_err(|error| lost(&error))?;
        Ok(connection)
    }

    async fn forward(&mut self, call: ToolCall) -> Result<ToolOutput, ToolFailure> {
        self.next += 1;
        let request = CallRequest {
            id: self.next,
            call,
        };
        let kept = match self.connection.take() {
            Some(mut kept) => wire::write_message(&mut kept.writer, &request)
                .await
                .is_ok()
                .then_some(kept),
            None => None,
        };
        let mut connection = match kept {
            Some(kept) => kept,
            // No connection yet, or the kept one failed before the daemon
            // could read the call, as after a restart: sending it on a new
            // one can't carry it out twice.
            None => self.connect_and_send(&request).await?,
        };
        // A connection that fails from here is dropped, and the call isn't
        // sent again: the daemon may have carried it out.
        match wire::read_message::<_, CallReply>(&mut connection.reader, wire::MAX_MESSAGE).await {
            Ok(Some(reply)) if reply.id == request.id => {
                self.connection = Some(connection);
                reply.outcome.into()
            }
            Ok(Some(_)) => Err(ToolFailure::new(
                "The Concierge daemon answered a different call.",
            )),
            Ok(None) => Err(lost(&"it hung up")),
            Err(error) => Err(lost(&error)),
        }
    }
}

fn lost(error: &dyn fmt::Display) -> ToolFailure {
    ToolFailure::new(format!(
        "Lost the connection to the Concierge daemon: {error}"
    ))
}

impl ToolHandler for Forwarder {
    fn call(&mut self, call: ToolCall) -> BoxFuture<'_, Result<ToolOutput, ToolFailure>> {
        Box::pin(self.forward(call))
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::BufReader;
    use tokio::net::UnixListener;
    use tokio::sync::mpsc;

    use super::Forwarder;
    use crate::mcp::ToolHandler;
    use crate::tool::{ToolCall, ToolFailure, ToolOutput};
    use crate::wire::{self, CallOutcome, CallReply, CallRequest, Hello, HelloReply};

    /// A daemon that welcomes `token` and answers every call with what it
    /// was asked.
    async fn daemon(listener: UnixListener, token: &'static str) {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let (reader, mut writer) = stream.into_split();
            let mut reader = BufReader::new(reader);
            let hello: Hello = wire::read_message(&mut reader, wire::MAX_HELLO)
                .await
                .unwrap()
                .unwrap();
            if hello.token != token {
                let reason = "That token isn't one this daemon gave out.".to_owned();
                wire::write_message(&mut writer, &HelloReply::Refused { reason })
                    .await
                    .unwrap();
                continue;
            }
            wire::write_message(&mut writer, &HelloReply::Welcome)
                .await
                .unwrap();
            while let Ok(Some(request)) =
                wire::read_message::<_, CallRequest>(&mut reader, wire::MAX_REQUEST).await
            {
                let text = format!("{} for {}", request.call.name(), hello.task);
                let reply = CallReply {
                    id: request.id,
                    outcome: CallOutcome::Ok(ToolOutput::Text { text }),
                };
                wire::write_message(&mut writer, &reply).await.unwrap();
            }
        }
    }

    #[tokio::test]
    async fn calls_go_to_the_daemon_over_one_connection_and_come_back() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("computer-use.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        tokio::spawn(daemon(listener, "right"));
        let mut forwarder = Forwarder::new(&socket, "task-1".to_owned(), "right".to_owned());

        let first = forwarder.call(ToolCall::Screenshot).await.unwrap();
        let second = forwarder
            .call(ToolCall::PointerMove { x: 1, y: 1 })
            .await
            .unwrap();

        assert_eq!(
            first,
            ToolOutput::Text {
                text: "screenshot for task-1".to_owned()
            }
        );
        assert_eq!(
            second,
            ToolOutput::Text {
                text: "pointer_move for task-1".to_owned()
            }
        );
    }

    /// A daemon that serves each connection one call and then hangs up, as
    /// a restart does, answering that call only when `answers`. It sends
    /// the name of each call it reads on `read`, once that connection is
    /// closed.
    async fn daemon_that_hangs_up(
        listener: UnixListener,
        answers: bool,
        read: mpsc::UnboundedSender<String>,
    ) {
        while let Ok((stream, _)) = listener.accept().await {
            let (reader, mut writer) = stream.into_split();
            let mut reader = BufReader::new(reader);
            let _hello: Hello = wire::read_message(&mut reader, wire::MAX_HELLO)
                .await
                .unwrap()
                .unwrap();
            wire::write_message(&mut writer, &HelloReply::Welcome)
                .await
                .unwrap();
            let request: CallRequest = wire::read_message(&mut reader, wire::MAX_REQUEST)
                .await
                .unwrap()
                .unwrap();
            if answers {
                let reply = CallReply {
                    id: request.id,
                    outcome: CallOutcome::Ok(ToolOutput::Text {
                        text: request.call.name().to_owned(),
                    }),
                };
                wire::write_message(&mut writer, &reply).await.unwrap();
            }
            drop((reader, writer));
            read.send(request.call.name().to_owned()).unwrap();
        }
    }

    #[tokio::test]
    async fn a_call_after_the_daemon_went_away_reconnects_and_goes_through() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("computer-use.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let (read, mut calls) = mpsc::unbounded_channel();
        tokio::spawn(daemon_that_hangs_up(listener, true, read));
        let mut forwarder = Forwarder::new(&socket, "task-1".to_owned(), "right".to_owned());
        forwarder.call(ToolCall::Screenshot).await.unwrap();
        assert_eq!(calls.recv().await.unwrap(), "screenshot");

        let second = forwarder
            .call(ToolCall::PointerMove { x: 1, y: 1 })
            .await
            .unwrap();

        assert_eq!(
            second,
            ToolOutput::Text {
                text: "pointer_move".to_owned()
            }
        );
        assert_eq!(calls.recv().await.unwrap(), "pointer_move");
    }

    #[tokio::test]
    async fn a_call_the_daemon_read_but_never_answered_is_not_sent_again() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("computer-use.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let (read, mut calls) = mpsc::unbounded_channel();
        tokio::spawn(daemon_that_hangs_up(listener, false, read));
        let mut forwarder = Forwarder::new(&socket, "task-1".to_owned(), "right".to_owned());

        let failure = forwarder
            .call(ToolCall::PointerMove { x: 1, y: 1 })
            .await
            .unwrap_err();

        assert!(failure.message.contains("Lost the connection"), "{failure}");
        assert_eq!(calls.recv().await.unwrap(), "pointer_move");
        assert!(calls.try_recv().is_err(), "the call was sent twice");
    }

    #[tokio::test]
    async fn a_refused_token_fails_the_call_with_the_daemons_reason() {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("computer-use.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        tokio::spawn(daemon(listener, "right"));
        let mut forwarder = Forwarder::new(&socket, "task-1".to_owned(), "wrong".to_owned());

        let failure = forwarder.call(ToolCall::Screenshot).await.unwrap_err();

        assert_eq!(
            failure,
            ToolFailure::new("That token isn't one this daemon gave out.")
        );
    }

    #[tokio::test]
    async fn no_daemon_fails_the_call_and_says_so() {
        let directory = tempfile::tempdir().unwrap();
        let mut forwarder = Forwarder::new(
            directory.path().join("missing.sock"),
            "task-1".to_owned(),
            "right".to_owned(),
        );

        let failure = forwarder.call(ToolCall::Screenshot).await.unwrap_err();

        assert!(
            failure
                .message
                .contains("Couldn't reach the Concierge daemon"),
            "{failure}"
        );
    }
}
