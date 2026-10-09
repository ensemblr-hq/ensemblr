//! What `concierge-computer-use-mcp` and the daemon say to each other over
//! the daemon's private Computer use socket: JSON, one message per line.
//!
//! 1. The binary connects and sends a [`Hello`] with the Task and the
//!    per-launch token it was started with.
//! 2. The daemon answers [`HelloReply::Welcome`], or
//!    [`HelloReply::Refused`] and hangs up.
//! 3. Each tool call is a [`CallRequest`], answered by a [`CallReply`]
//!    under the same id. The binary sends one at a time.

use std::io;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::tool::{ToolCall, ToolFailure, ToolOutput};

/// The variable that names the daemon's Computer use socket.
pub const SOCKET_VARIABLE: &str = "CONCIERGE_CU_SOCKET";
/// The variable that names the Task the binary works for.
pub const TASK_VARIABLE: &str = "CONCIERGE_CU_TASK";
/// The variable that holds the per-launch token.
pub const TOKEN_VARIABLE: &str = "CONCIERGE_CU_TOKEN";

/// The longest reply the binary reads: a screenshot of a large screen, in
/// base64.
pub const MAX_MESSAGE: usize = 64 * 1024 * 1024;

/// The longest [`Hello`] the daemon reads. A task id and a token fit many
/// times over.
pub const MAX_HELLO: usize = 4 * 1024;

/// The longest [`CallRequest`] the daemon reads. The longest text
/// `type_text` takes, every character escaped, fits.
pub const MAX_REQUEST: usize = 1024 * 1024;

/// The binary's first message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The Task, as its id.
    pub task: String,
    /// The token the daemon put in the binary's environment.
    pub token: String,
}

/// The daemon's answer to a [`Hello`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum HelloReply {
    /// The token is good; tool calls may follow.
    Welcome,
    /// The token is wrong, or the launch it belonged to has ended.
    Refused {
        /// Why.
        reason: String,
    },
}

/// One tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRequest {
    /// The id its reply comes back under.
    pub id: u64,
    /// The call.
    pub call: ToolCall,
}

/// The answer to a [`CallRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallReply {
    /// The request's id.
    pub id: u64,
    /// What happened.
    pub outcome: CallOutcome,
}

/// Whether a call worked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallOutcome {
    /// It did.
    Ok(ToolOutput),
    /// It didn't.
    Err(ToolFailure),
}

impl From<Result<ToolOutput, ToolFailure>> for CallOutcome {
    fn from(result: Result<ToolOutput, ToolFailure>) -> Self {
        match result {
            Ok(output) => Self::Ok(output),
            Err(failure) => Self::Err(failure),
        }
    }
}

impl From<CallOutcome> for Result<ToolOutput, ToolFailure> {
    fn from(outcome: CallOutcome) -> Self {
        match outcome {
            CallOutcome::Ok(output) => Ok(output),
            CallOutcome::Err(failure) => Err(failure),
        }
    }
}

/// Why a message couldn't be read or written.
#[derive(Debug, thiserror::Error)]
pub enum WireError {
    /// The other side failed or hung up mid-message.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// A line was longer than its limit.
    #[error("a message was longer than {0} bytes")]
    TooLong(usize),
    /// A line wasn't the message expected.
    #[error("a message didn't read: {0}")]
    Malformed(#[from] serde_json::Error),
}

/// Reads one line of at most `limit` bytes, without its newline. `None`
/// when the input ended first.
///
/// # Errors
///
/// [`WireError::TooLong`] for a longer line, and [`WireError::Io`] when
/// the input fails or the line isn't UTF-8.
pub async fn read_line<R>(reader: &mut R, limit: usize) -> Result<Option<String>, WireError>
where
    R: AsyncBufRead + Unpin,
{
    let mut line = Vec::new();
    let read = reader
        .take(u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1))
        .read_until(b'\n', &mut line)
        .await?;
    if read == 0 {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
    } else if line.len() > limit {
        return Err(WireError::TooLong(limit));
    }
    String::from_utf8(line)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error).into())
}

/// Reads one message of at most `limit` bytes. `None` when the input ended
/// first.
///
/// # Errors
///
/// The errors of [`read_line`], and [`WireError::Malformed`] for a line
/// that isn't a `T`.
pub async fn read_message<R, T>(reader: &mut R, limit: usize) -> Result<Option<T>, WireError>
where
    R: AsyncBufRead + Unpin,
    T: DeserializeOwned,
{
    match read_line(reader, limit).await? {
        Some(line) => Ok(Some(serde_json::from_str(&line)?)),
        None => Ok(None),
    }
}

/// Writes one message and its newline, and flushes.
///
/// # Errors
///
/// [`WireError::Io`] when the other side fails.
pub async fn write_message<W, T>(writer: &mut W, message: &T) -> Result<(), WireError>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        CallOutcome, CallReply, CallRequest, Hello, HelloReply, MAX_HELLO, MAX_REQUEST, WireError,
        read_line, read_message, write_message,
    };
    use crate::tool::{ToolCall, ToolFailure, ToolOutput};

    #[tokio::test]
    async fn messages_cross_as_one_json_line_each() {
        let mut buffer = Vec::new();
        write_message(
            &mut buffer,
            &Hello {
                task: "t".to_owned(),
                token: "k".to_owned(),
            },
        )
        .await
        .unwrap();
        write_message(
            &mut buffer,
            &CallReply {
                id: 3,
                outcome: CallOutcome::Err(ToolFailure::new("no")),
            },
        )
        .await
        .unwrap();

        let text = String::from_utf8(buffer.clone()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(lines[1]).unwrap(),
            json!({"id": 3, "outcome": {"err": {"message": "no"}}})
        );
        let mut reader = &buffer[..];
        let hello: Hello = read_message(&mut reader, MAX_HELLO).await.unwrap().unwrap();
        assert_eq!(hello.token, "k");
    }

    #[tokio::test]
    async fn a_hello_or_request_past_its_limit_is_refused() {
        let token = "k".repeat(MAX_HELLO);
        let mut buffer = Vec::new();
        write_message(
            &mut buffer,
            &Hello {
                task: "t".to_owned(),
                token,
            },
        )
        .await
        .unwrap();

        let mut reader = &buffer[..];
        let read = read_message::<_, Hello>(&mut reader, MAX_HELLO).await;
        assert!(
            matches!(read, Err(WireError::TooLong(MAX_HELLO))),
            "{read:?}"
        );

        let text = "x".repeat(MAX_REQUEST);
        let mut buffer = Vec::new();
        let request = CallRequest {
            id: 1,
            call: ToolCall::TypeText { text },
        };
        write_message(&mut buffer, &request).await.unwrap();
        let mut reader = &buffer[..];
        let read = read_message::<_, CallRequest>(&mut reader, MAX_REQUEST).await;
        assert!(
            matches!(read, Err(WireError::TooLong(MAX_REQUEST))),
            "{read:?}"
        );
    }

    #[test]
    fn every_message_survives_the_wire() {
        let request = CallRequest {
            id: 1,
            call: ToolCall::PointerMove { x: 1, y: 2 },
        };
        let reply = CallReply {
            id: 1,
            outcome: CallOutcome::Ok(ToolOutput::Image {
                data: "AA==".to_owned(),
                width: 1,
                height: 1,
            }),
        };
        let refused = HelloReply::Refused {
            reason: "wrong token".to_owned(),
        };
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(serde_json::from_str::<CallRequest>(&json).unwrap(), request);
        let json = serde_json::to_string(&reply).unwrap();
        assert_eq!(serde_json::from_str::<CallReply>(&json).unwrap(), reply);
        let json = serde_json::to_value(&refused).unwrap();
        assert_eq!(json, json!({"result": "refused", "reason": "wrong token"}));
        assert_eq!(
            serde_json::to_value(HelloReply::Welcome).unwrap(),
            json!({"result": "welcome"})
        );
    }

    #[tokio::test]
    async fn a_line_past_its_limit_is_refused() {
        let mut reader = &b"0123456789\n"[..];

        let error = read_line(&mut reader, 4).await.unwrap_err();

        assert!(matches!(error, WireError::TooLong(4)), "{error:?}");
    }

    #[tokio::test]
    async fn the_last_line_may_end_without_a_newline() {
        let mut reader = &b"one\ntwo"[..];

        assert_eq!(
            read_line(&mut reader, 10).await.unwrap().as_deref(),
            Some("one")
        );
        assert_eq!(
            read_line(&mut reader, 10).await.unwrap().as_deref(),
            Some("two")
        );
        assert_eq!(read_line(&mut reader, 10).await.unwrap(), None);
    }
}
