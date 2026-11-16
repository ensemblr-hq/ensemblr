//! The preamble and the two Noise messages (ADR 0192), on either side.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::product::Channel;
use snow::params::NoiseParams;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::timeout;

use crate::error::FleetError;
use crate::key::MachineSecret;
use crate::stream::FleetStream;
use crate::{FIRST_BYTES_TIMEOUT, HANDSHAKE_TIMEOUT, MAGIC, PATTERN, WIRE_VERSION};

/// The longest first message a responder reads. IK's is 96 bytes.
const FIRST_MESSAGE_MOST: usize = 256;
/// How much of a mismatched caller's message the responder reads off before it
/// closes, so that closing doesn't reset the connection and lose the answer.
const DRAIN_MOST: usize = 1024;
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

pub(crate) fn params() -> Result<NoiseParams, FleetError> {
    Ok(PATTERN.parse::<NoiseParams>()?)
}

fn preamble(version: u16) -> [u8; 16] {
    let mut out = [0_u8; 16];
    out[..14].copy_from_slice(MAGIC);
    out[14..].copy_from_slice(&version.to_be_bytes());
    out
}

/// The preamble and the Channel's name: what both sides hash into the
/// handshake, so only one Channel's Machines complete one.
fn prologue(version: u16, channel: Channel) -> Vec<u8> {
    let mut out = preamble(version).to_vec();
    out.extend_from_slice(channel.to_string().as_bytes());
    out
}

/// The caller's side: the preamble, then IK's two messages. `theirs` is the
/// member's key from the Fleet list.
///
/// # Errors
///
/// [`FleetError::Closed`] when the Environment hangs up without an answer,
/// which is what it does to a key it doesn't admit; [`FleetError::Version`]
/// when it speaks another wire version; [`FleetError::Noise`] and
/// [`FleetError::Io`] otherwise.
pub async fn connect<S>(
    stream: S,
    ours: &MachineSecret,
    theirs: &MachineKey,
    channel: Channel,
) -> Result<FleetStream<S>, FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    connect_as(stream, ours, theirs, channel, WIRE_VERSION).await
}

/// [`connect`] speaking another wire version, for the version tests.
///
/// # Errors
///
/// As [`connect`].
#[cfg(feature = "test-support")]
pub async fn connect_with_version<S>(
    stream: S,
    ours: &MachineSecret,
    theirs: &MachineKey,
    channel: Channel,
    version: u16,
) -> Result<FleetStream<S>, FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    connect_as(stream, ours, theirs, channel, version).await
}

pub(crate) async fn connect_as<S>(
    mut stream: S,
    ours: &MachineSecret,
    theirs: &MachineKey,
    channel: Channel,
    version: u16,
) -> Result<FleetStream<S>, FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let prologue = prologue(version, channel);
    let mut state = snow::Builder::new(params()?)
        .local_private_key(ours.as_slice())?
        .remote_public_key(&theirs.0)?
        .prologue(&prologue)?
        .build_initiator()?;

    let mut first = [0_u8; FIRST_MESSAGE_MOST];
    // The payload stays empty: IK's first message can be replayed.
    let length = state.write_message(&[], &mut first)?;
    let mut out = Vec::with_capacity(16 + 2 + length);
    out.extend_from_slice(&preamble(version));
    out.extend_from_slice(&frame_length(length)?);
    out.extend_from_slice(sent(&first, length)?);
    stream.write_all(&out).await?;
    stream.flush().await?;

    let mut head = [0_u8; 2];
    read_exact(&mut stream, &mut head).await?;
    let length = usize::from(u16::from_be_bytes(head));
    if length == 0 {
        let mut theirs_version = [0_u8; 2];
        read_exact(&mut stream, &mut theirs_version).await?;
        return Err(FleetError::Version {
            ours: version,
            theirs: u16::from_be_bytes(theirs_version),
        });
    }
    if length > FIRST_MESSAGE_MOST {
        return Err(FleetError::TooLong);
    }
    let mut second = vec![0_u8; length];
    read_exact(&mut stream, &mut second).await?;
    let mut payload = [0_u8; FIRST_MESSAGE_MOST];
    if state.read_message(&second, &mut payload)? != 0 {
        return Err(FleetError::Noise("the answer carries a payload".to_owned()));
    }
    let transport = state.into_stateless_transport_mode()?;
    Ok(FleetStream::new(stream, Arc::new(transport), *theirs))
}

/// The Environment's side. `admit` is asked once, with the caller's key,
/// before anything is written back: when it says no, nothing is.
///
/// # Errors
///
/// [`FleetError::Timeout`] when the caller is silent for
/// [`HANDSHAKE_TIMEOUT`]; [`FleetError::NotFleet`] when the preamble isn't
/// ours; [`FleetError::Version`] after answering a caller of another wire
/// version; [`FleetError::Closed`] when the caller's key isn't admitted or it
/// hangs up; [`FleetError::Noise`] when its first message doesn't decrypt,
/// which is what another Channel's or another responder's caller sends. In
/// each of those the caller got no byte, except after a version mismatch.
pub async fn accept<S>(
    stream: S,
    ours: &MachineSecret,
    channel: Channel,
    admit: impl FnOnce(&MachineKey) -> bool,
) -> Result<(MachineKey, FleetStream<S>), FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    accept_as(stream, ours, channel, admit, WIRE_VERSION).await
}

/// [`accept`] speaking another wire version, for the version tests.
///
/// # Errors
///
/// As [`accept`].
#[cfg(feature = "test-support")]
pub async fn accept_with_version<S>(
    stream: S,
    ours: &MachineSecret,
    channel: Channel,
    admit: impl FnOnce(&MachineKey) -> bool,
    version: u16,
) -> Result<(MachineKey, FleetStream<S>), FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    accept_as(stream, ours, channel, admit, version).await
}

pub(crate) async fn accept_as<S>(
    stream: S,
    ours: &MachineSecret,
    channel: Channel,
    admit: impl FnOnce(&MachineKey) -> bool,
    version: u16,
) -> Result<(MachineKey, FleetStream<S>), FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    timeout(
        HANDSHAKE_TIMEOUT,
        accept_inner(stream, ours, channel, admit, version),
    )
    .await
    .map_err(|_| FleetError::Timeout)?
}

async fn accept_inner<S>(
    mut stream: S,
    ours: &MachineSecret,
    channel: Channel,
    admit: impl FnOnce(&MachineKey) -> bool,
    version: u16,
) -> Result<(MachineKey, FleetStream<S>), FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let first = timeout(FIRST_BYTES_TIMEOUT, read_first(&mut stream, version))
        .await
        .map_err(|_| FleetError::Timeout)??;
    let (mut state, key) = open_first(ours, channel, version, &first)?;
    if !admit(&key) {
        return Err(FleetError::Closed);
    }

    let mut second = [0_u8; FIRST_MESSAGE_MOST];
    let written = state.write_message(&[], &mut second)?;
    let mut out = Vec::with_capacity(2 + written);
    out.extend_from_slice(&frame_length(written)?);
    out.extend_from_slice(sent(&second, written)?);
    stream.write_all(&out).await?;
    stream.flush().await?;
    let transport = state.into_stateless_transport_mode()?;
    Ok((key, FleetStream::new(stream, Arc::new(transport), key)))
}

/// The caller's preamble and first message, checked for ours and its length.
async fn read_first<S>(stream: &mut S, version: u16) -> Result<Vec<u8>, FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let mut head = [0_u8; 16];
    read_exact(stream, &mut head).await?;
    let (magic, rest) = head.split_at(14);
    if magic != MAGIC {
        return Err(FleetError::NotFleet);
    }
    let theirs = u16::from_be_bytes([
        rest.first().copied().unwrap_or(0),
        rest.get(1).copied().unwrap_or(0),
    ]);
    if theirs != version {
        answer_version(stream, version).await?;
        return Err(FleetError::Version {
            ours: version,
            theirs,
        });
    }

    let mut length = [0_u8; 2];
    read_exact(stream, &mut length).await?;
    let length = usize::from(u16::from_be_bytes(length));
    if length > FIRST_MESSAGE_MOST {
        return Err(FleetError::TooLong);
    }
    let mut first = vec![0_u8; length];
    read_exact(stream, &mut first).await?;
    Ok(first)
}

/// Reads the caller's first message into a responder, and names the key it
/// came from.
fn open_first(
    ours: &MachineSecret,
    channel: Channel,
    version: u16,
    first: &[u8],
) -> Result<(snow::HandshakeState, MachineKey), FleetError> {
    let prologue = prologue(version, channel);
    let mut state = snow::Builder::new(params()?)
        .local_private_key(ours.as_slice())?
        .prologue(&prologue)?
        .build_responder()?;
    let mut payload = [0_u8; FIRST_MESSAGE_MOST];
    if state.read_message(first, &mut payload)? != 0 {
        return Err(FleetError::Noise(
            "the first message carries a payload".to_owned(),
        ));
    }
    let key = state
        .get_remote_static()
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .map(MachineKey)
        .ok_or_else(|| FleetError::Noise("the first message names no key".to_owned()))?;
    Ok((state, key))
}

/// The first `length` bytes `write_message` filled.
fn sent(buf: &[u8], length: usize) -> Result<&[u8], FleetError> {
    buf.get(..length).ok_or(FleetError::TooLong)
}

/// `0x0000` and this side's version, then a close that lets the caller read
/// them: its first message is still in flight, and closing with unread bytes
/// can reset the connection before the answer arrives.
async fn answer_version<S>(stream: &mut S, version: u16) -> Result<(), FleetError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let mut out = [0_u8; 4];
    out[2..].copy_from_slice(&version.to_be_bytes());
    stream.write_all(&out).await?;
    stream.flush().await?;
    stream.shutdown().await?;
    let drain = async {
        let mut sink = [0_u8; 256];
        let mut total = 0;
        while total < DRAIN_MOST {
            match stream.read(&mut sink).await {
                Ok(n) if n > 0 => total += n,
                _ => break,
            }
        }
    };
    // Best effort: the answer is out whatever this ends with.
    let _ = timeout(DRAIN_TIMEOUT, drain).await;
    Ok(())
}

fn frame_length(length: usize) -> Result<[u8; 2], FleetError> {
    u16::try_from(length)
        .map(u16::to_be_bytes)
        .map_err(|_| FleetError::TooLong)
}

/// Reads exactly `buf`; a stream that ends first is a hang-up, not an error.
async fn read_exact<S: AsyncRead + Unpin>(
    stream: &mut S,
    buf: &mut [u8],
) -> Result<(), FleetError> {
    match stream.read_exact(buf).await {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Err(FleetError::Closed),
        Err(error) => Err(FleetError::Io(error)),
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::duplex;

    use super::*;

    const CHANNEL: Channel = Channel::Dev;

    fn secret() -> MachineSecret {
        MachineSecret::generate().expect("a key")
    }

    /// A caller of wire version `caller` against a responder of `responder`.
    async fn versions(caller: u16, responder: u16) -> (FleetError, FleetError) {
        let (a, b) = (secret(), secret());
        let known = b.public();
        let (left, right) = duplex(1 << 16);
        let accepting =
            tokio::spawn(async move { accept_as(right, &b, CHANNEL, |_| true, responder).await });
        let caller = connect_as(left, &a, &known, CHANNEL, caller)
            .await
            .expect_err("refused");
        let responder = accepting.await.expect("task").expect_err("refused");
        (caller, responder)
    }

    #[tokio::test]
    async fn a_mismatched_version_names_the_older_side_on_both_ends() {
        let (caller, responder) = versions(1, 2).await;
        assert!(
            matches!(caller, FleetError::Version { ours: 1, theirs: 2 }),
            "{caller:?}"
        );
        assert!(
            matches!(responder, FleetError::Version { ours: 2, theirs: 1 }),
            "{responder:?}"
        );

        let (caller, responder) = versions(3, 2).await;
        assert!(
            matches!(caller, FleetError::Version { ours: 3, theirs: 2 }),
            "{caller:?}"
        );
        assert!(
            matches!(responder, FleetError::Version { ours: 2, theirs: 3 }),
            "{responder:?}"
        );
    }

    #[tokio::test]
    async fn the_version_answer_is_a_zero_length_then_the_version_and_nothing_else() {
        let b = secret();
        let (mut raw, right) = duplex(1 << 16);
        let mut bytes = preamble(7).to_vec();
        bytes.extend_from_slice(&[0xAA; 98]);
        raw.write_all(&bytes).await.expect("write");
        let result = accept_as(right, &b, CHANNEL, |_| true, 2).await;
        assert!(matches!(
            result,
            Err(FleetError::Version { ours: 2, theirs: 7 })
        ));
        let mut answer = Vec::new();
        raw.read_to_end(&mut answer).await.expect("read");
        assert_eq!(
            answer,
            [0, 0, 0, 2],
            "0x0000, then the version: a Noise message is never empty"
        );
    }

    #[tokio::test]
    async fn the_same_version_gets_no_answer_before_the_handshake_message() {
        // Matching versions: nothing is written for the preamble itself.
        let b = secret();
        let (mut raw, right) = duplex(1 << 16);
        raw.write_all(&preamble(WIRE_VERSION)).await.expect("write");
        let accepting = tokio::spawn(async move { accept(right, &b, CHANNEL, |_| true).await });
        tokio::task::yield_now().await;
        drop(raw);
        assert!(matches!(
            accepting.await.expect("task"),
            Err(FleetError::Closed)
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn silence_after_the_preamble_times_out_at_the_first_bytes_timeout() {
        let b = secret();
        let (mut raw, right) = duplex(1 << 16);
        raw.write_all(&preamble(WIRE_VERSION)).await.expect("write");
        let started = tokio::time::Instant::now();
        let result = accept(right, &b, CHANNEL, |_| true).await;
        assert!(
            matches!(result, Err(FleetError::Timeout)),
            "{:?}",
            result.err()
        );
        assert_eq!(started.elapsed(), FIRST_BYTES_TIMEOUT);
        drop(raw);
    }

    #[tokio::test(start_paused = true)]
    async fn silence_before_the_preamble_times_out_too() {
        let b = secret();
        let (_raw, right) = duplex(1 << 16);
        let result = accept(right, &b, CHANNEL, |_| true).await;
        assert!(matches!(result, Err(FleetError::Timeout)));
    }

    #[tokio::test]
    async fn the_prologue_is_the_preamble_and_the_channels_name() {
        assert_eq!(
            prologue(1, Channel::Release),
            b"ensemblr-fleet\x00\x01release"
        );
        assert_eq!(prologue(1, Channel::Dev), b"ensemblr-fleet\x00\x01dev");
        assert_ne!(prologue(1, Channel::Dev), prologue(2, Channel::Dev));
    }

    #[cfg(feature = "test-support")]
    #[tokio::test]
    async fn the_test_support_functions_speak_the_version_they_are_given() {
        let (a, b) = (secret(), secret());
        let known = b.public();
        let (left, right) = duplex(1 << 16);
        let accepting =
            tokio::spawn(async move { accept_with_version(right, &b, CHANNEL, |_| true, 2).await });
        let caller = connect_with_version(left, &a, &known, CHANNEL, 1).await;
        assert!(matches!(
            caller,
            Err(FleetError::Version { ours: 1, theirs: 2 })
        ));
        assert!(matches!(
            accepting.await.expect("task"),
            Err(FleetError::Version { ours: 2, theirs: 1 })
        ));
    }
}
