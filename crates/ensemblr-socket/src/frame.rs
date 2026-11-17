//! Frames: a 4-byte big-endian length, then that many bytes of JSON
//! (ADR 0012, ADR 0105), for both apps' sockets.
//!
//! A frame is one message. The length comes first so a reader knows how
//! much to wait for and can refuse a frame too large to be honest before it
//! allocates anything.
//!
//! This module isn't under `ensemblr-protocol`'s fingerprint (ADR 0174): a
//! change to the frame raises both protocols' versions by hand (ADR 0204).

use std::io::{self, ErrorKind};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The largest frame either side accepts: 16 MiB. Concierge's largest
/// message is a page of history: its daemon ends a page early at about
/// 8 MiB of encoded entries and caps each entry's text, tool input and tool
/// output at 1 MiB, so a page stays under this. Ensemblr's is a
/// Workspace's detail, with its list of changed files.
pub const MAX_FRAME: u32 = 16 * 1024 * 1024;

/// Why a frame couldn't be read or written.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// The socket failed.
    #[error("the connection failed")]
    Io(#[from] io::Error),
    /// The other side closed the connection partway through a frame.
    #[error("the connection closed partway through a message")]
    Truncated,
    /// A frame claimed more than [`MAX_FRAME`] bytes, or none.
    #[error("a message of {length} bytes is outside what the protocol allows")]
    BadLength {
        /// The length the frame claimed.
        length: u32,
    },
    /// A frame held something other than the message expected.
    #[error("a message couldn't be read")]
    Malformed(#[source] serde_json::Error),
    /// A message couldn't be turned into JSON.
    #[error("a message couldn't be written")]
    Unwritable(#[source] serde_json::Error),
}

/// Reads one frame's bytes, or `None` when the other side closed the
/// connection cleanly between frames.
///
/// # Errors
///
/// [`FrameError::Io`], [`FrameError::Truncated`] or
/// [`FrameError::BadLength`].
pub async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<Vec<u8>>, FrameError> {
    // A clean end comes before a frame's first byte; any later one cuts
    // the frame short.
    let first = match reader.read_u8().await {
        Ok(byte) => byte,
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut rest = [0; 3];
    fill(reader, &mut rest).await?;
    let [second, third, fourth] = rest;
    let length = u32::from_be_bytes([first, second, third, fourth]);
    let size = usize::try_from(length)
        .ok()
        .filter(|_| (1..=MAX_FRAME).contains(&length))
        .ok_or(FrameError::BadLength { length })?;
    let mut body = vec![0; size];
    fill(reader, &mut body).await?;
    Ok(Some(body))
}

/// Fills `buffer` from `reader`; the other side closing first is
/// [`FrameError::Truncated`].
async fn fill<R: AsyncRead + Unpin>(reader: &mut R, buffer: &mut [u8]) -> Result<(), FrameError> {
    reader.read_exact(buffer).await.map_err(|error| {
        if error.kind() == ErrorKind::UnexpectedEof {
            FrameError::Truncated
        } else {
            FrameError::Io(error)
        }
    })?;
    Ok(())
}

/// Writes `body` as one frame and flushes it.
///
/// # Errors
///
/// [`FrameError::Io`], or [`FrameError::BadLength`] for a body larger than
/// [`MAX_FRAME`] or an empty one.
pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    body: &[u8],
) -> Result<(), FrameError> {
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    if !(1..=MAX_FRAME).contains(&length) {
        return Err(FrameError::BadLength { length });
    }
    // One buffer, one write: the header and body never go out apart.
    let frame: Vec<u8> = length.to_be_bytes().iter().chain(body).copied().collect();
    writer.write_all(&frame).await?;
    Ok(writer.flush().await?)
}

/// Reads one frame and decodes it as a `T`, or `None` when the other side
/// closed the connection cleanly between frames.
///
/// # Errors
///
/// As [`read_frame`], and [`FrameError::Malformed`] when the frame isn't a
/// `T`.
pub async fn read_message<T, R>(reader: &mut R) -> Result<Option<T>, FrameError>
where
    T: DeserializeOwned,
    R: AsyncRead + Unpin,
{
    match read_frame(reader).await? {
        Some(body) => serde_json::from_slice(&body)
            .map(Some)
            .map_err(FrameError::Malformed),
        None => Ok(None),
    }
}

/// Encodes `message` and writes it as one frame.
///
/// # Errors
///
/// As [`write_frame`], and [`FrameError::Unwritable`] when `message` can't
/// be encoded.
pub async fn write_message<T, W>(writer: &mut W, message: &T) -> Result<(), FrameError>
where
    T: Serialize + ?Sized,
    W: AsyncWrite + Unpin,
{
    let body = serde_json::to_vec(message).map_err(FrameError::Unwritable)?;
    write_frame(writer, &body).await
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tokio::io::{AsyncWriteExt, duplex};

    use super::{FrameError, MAX_FRAME, read_frame, read_message, write_frame, write_message};

    #[tokio::test]
    async fn a_message_comes_back_as_it_was_written() {
        let (mut client, mut daemon) = duplex(1024);
        let message = json!({"id": 1, "request": {"type": "list_tasks"}});

        write_message(&mut client, &message).await.unwrap();
        let read: Option<Value> = read_message(&mut daemon).await.unwrap();

        assert_eq!(read, Some(message));
    }

    #[tokio::test]
    async fn frames_carry_their_length_big_endian_first() {
        let (mut client, mut daemon) = duplex(1024);

        write_frame(&mut client, b"{}").await.unwrap();
        drop(client);
        let mut raw = Vec::new();
        tokio::io::AsyncReadExt::read_to_end(&mut daemon, &mut raw)
            .await
            .unwrap();

        assert_eq!(raw, [0, 0, 0, 2, b'{', b'}']);
    }

    #[tokio::test]
    async fn a_connection_closed_between_frames_reads_as_the_end() {
        let (client, mut daemon) = duplex(1024);
        drop(client);

        assert_eq!(read_frame(&mut daemon).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_connection_closed_inside_a_frame_is_an_error() {
        for bytes in [&[0, 0][..], &[0, 0, 0, 9, b'{'][..]] {
            let (mut client, mut daemon) = duplex(1024);
            client.write_all(bytes).await.unwrap();
            drop(client);

            let error = read_frame(&mut daemon).await.unwrap_err();
            assert!(matches!(error, FrameError::Truncated), "{error:?}");
        }
    }

    #[tokio::test]
    async fn a_frame_longer_than_the_limit_is_refused_before_it_is_read() {
        let (mut client, mut daemon) = duplex(1024);
        client
            .write_all(&(MAX_FRAME + 1).to_be_bytes())
            .await
            .unwrap();

        let error = read_frame(&mut daemon).await.unwrap_err();
        assert!(
            matches!(error, FrameError::BadLength { length } if length == MAX_FRAME + 1),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn an_empty_frame_is_refused_both_ways() {
        let (mut client, mut daemon) = duplex(1024);
        client.write_all(&[0, 0, 0, 0]).await.unwrap();

        assert!(matches!(
            read_frame(&mut daemon).await.unwrap_err(),
            FrameError::BadLength { length: 0 }
        ));
        assert!(matches!(
            write_frame(&mut client, b"").await.unwrap_err(),
            FrameError::BadLength { length: 0 }
        ));
    }

    #[tokio::test]
    async fn a_frame_that_isnt_the_expected_message_is_malformed() {
        let (mut client, mut daemon) = duplex(1024);
        write_frame(&mut client, b"not json").await.unwrap();

        let error = read_message::<Value, _>(&mut daemon).await.unwrap_err();
        assert!(matches!(error, FrameError::Malformed(_)), "{error:?}");
    }
}
