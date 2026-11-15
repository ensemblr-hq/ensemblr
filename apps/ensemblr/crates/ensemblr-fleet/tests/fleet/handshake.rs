//! The handshake's edges: who is answered, and who gets nothing.

use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey, Removal};
use ensemblr_core::product::Channel;
use ensemblr_fleet::{FleetError, MachineSecret, accept, admits, connect, remove};
use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

use crate::common::{CHANNEL, Tap, pair, record, replayed, secret};

fn member(key: MachineKey) -> FleetMember {
    FleetMember {
        key,
        environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"
            .parse()
            .expect("an id"),
        name: "a Machine".to_owned(),
        added_by: key,
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7363,
    }
}

/// The caller's side of a refused handshake: `connect` against `accept` with
/// the given admission. Returns both results and how many bytes the caller read.
async fn refused(
    caller_channel: Channel,
    responder_channel: Channel,
    theirs: impl FnOnce(&MachineSecret) -> MachineKey,
    admit: impl FnOnce(&MachineKey) -> bool + Send + 'static,
) -> (FleetError, FleetError, usize) {
    let (a, b) = (secret(), secret());
    let known = theirs(&b);
    let (left, right) = duplex(1 << 16);
    let tap = Tap::new(left);
    let read = std::sync::Arc::clone(&tap.read);
    let accepting = tokio::spawn(async move { accept(right, &b, responder_channel, admit).await });
    let caller = connect(tap, &a, &known, caller_channel)
        .await
        .expect_err("refused");
    let responder = accepting.await.expect("task").expect_err("refused");
    let bytes = *read.lock().expect("lock");
    (caller, responder, bytes)
}

#[tokio::test]
async fn a_handshake_between_two_known_keys_completes() {
    let pair = pair().await;
    assert_eq!(pair.caller_stream.peer(), pair.responder);
    assert_eq!(pair.responder_stream.peer(), pair.caller);
}

#[tokio::test]
async fn an_unknown_initiator_key_gets_no_byte_back_and_the_connection_closes() {
    let (caller, responder, read) =
        refused(CHANNEL, CHANNEL, MachineSecret::public, |_| false).await;
    assert!(matches!(responder, FleetError::Closed), "{responder:?}");
    assert!(matches!(caller, FleetError::Closed), "{caller:?}");
    assert_eq!(read, 0, "the caller read nothing: not even a refusal");
}

#[tokio::test]
async fn admit_is_asked_once_with_the_callers_key_and_only_for_a_message_that_decrypts() {
    use std::sync::{Arc, Mutex};

    for (right_key, expected) in [(true, 1_usize), (false, 0)] {
        let (a, b) = (secret(), secret());
        let caller = a.public();
        let known = if right_key {
            b.public()
        } else {
            secret().public()
        };
        let (left, right) = duplex(1 << 16);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        let accepting = tokio::spawn(async move {
            accept(right, &b, CHANNEL, move |key| {
                log.lock().expect("lock").push(*key);
                true
            })
            .await
        });
        let _ = connect(left, &a, &known, CHANNEL).await;
        let _ = accepting.await.expect("task");
        let asked = asked.lock().expect("lock");
        assert_eq!(asked.len(), expected);
        assert!(asked.iter().all(|key| *key == caller));
    }
}

#[tokio::test]
async fn a_removed_key_is_refused_the_same_way() {
    let (a, b) = (secret(), secret());
    let (left, right) = duplex(1 << 16);
    let mut list = FleetList::default();
    list.members.insert(a.public(), member(a.public()));
    list.members.insert(b.public(), member(b.public()));
    let list = remove(&list, a.public(), b.public());
    assert!(!admits(&list, &a.public()));
    assert!(admits(&list, &b.public()));

    let tap = Tap::new(left);
    let read = std::sync::Arc::clone(&tap.read);
    let responder = b.public();
    let accepting =
        tokio::spawn(async move { accept(right, &b, CHANNEL, |key| admits(&list, key)).await });
    let caller = connect(tap, &a, &responder, CHANNEL)
        .await
        .expect_err("refused");
    let seen = accepting.await.expect("task").expect_err("refused");
    assert!(matches!(caller, FleetError::Closed), "{caller:?}");
    assert!(matches!(seen, FleetError::Closed), "{seen:?}");
    assert_eq!(*read.lock().expect("lock"), 0);
}

#[tokio::test]
async fn a_key_that_is_both_listed_and_tombstoned_is_not_admitted() {
    let key = secret().public();
    let mut list = FleetList::default();
    list.members.insert(key, member(key));
    list.removed.insert(
        key,
        Removal {
            key,
            removed_by: key,
        },
    );
    assert!(!admits(&list, &key));
}

#[tokio::test]
async fn a_release_caller_never_completes_a_handshake_with_a_dev_responder() {
    let (caller, responder, read) = refused(
        Channel::Release,
        Channel::Dev,
        MachineSecret::public,
        |_| true,
    )
    .await;
    assert!(matches!(responder, FleetError::Noise(_)), "{responder:?}");
    assert!(matches!(caller, FleetError::Closed), "{caller:?}");
    assert_eq!(read, 0, "the Dev side answered nothing");
}

#[tokio::test]
async fn a_dev_caller_never_completes_a_handshake_with_a_release_responder() {
    let (caller, responder, read) = refused(
        Channel::Dev,
        Channel::Release,
        MachineSecret::public,
        |_| true,
    )
    .await;
    assert!(matches!(responder, FleetError::Noise(_)), "{responder:?}");
    assert!(matches!(caller, FleetError::Closed), "{caller:?}");
    assert_eq!(read, 0);
}

#[tokio::test]
async fn a_wrong_responder_key_in_the_callers_hand_is_closed_on() {
    let (caller, responder, read) =
        refused(CHANNEL, CHANNEL, |_| secret().public(), |_| true).await;
    assert!(matches!(responder, FleetError::Noise(_)), "{responder:?}");
    assert!(matches!(caller, FleetError::Closed), "{caller:?}");
    assert_eq!(read, 0);
}

#[tokio::test]
async fn wrong_magic_is_not_fleet_and_gets_no_byte() {
    let b = secret();
    let (mut raw, right) = duplex(1 << 16);
    raw.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n")
        .await
        .expect("write");
    let result = accept(right, &b, CHANNEL, |_| true).await;
    assert!(matches!(result, Err(FleetError::NotFleet)));
    let mut rest = Vec::new();
    raw.read_to_end(&mut rest).await.expect("read");
    assert!(rest.is_empty(), "{rest:?}");
}

#[tokio::test]
async fn a_hangup_before_the_preamble_ends_is_closed() {
    let b = secret();
    let (mut raw, right) = duplex(1 << 16);
    raw.write_all(b"ensemblr").await.expect("write");
    drop(raw);
    let result = accept(right, &b, CHANNEL, |_| true).await;
    assert!(matches!(result, Err(FleetError::Closed)));
}

#[tokio::test]
async fn a_first_message_over_256_bytes_is_too_long_and_gets_no_byte() {
    let b = secret();
    let (mut raw, right) = duplex(1 << 16);
    let mut bytes = b"ensemblr-fleet".to_vec();
    bytes.extend_from_slice(&1_u16.to_be_bytes());
    bytes.extend_from_slice(&257_u16.to_be_bytes());
    raw.write_all(&bytes).await.expect("write");
    let result = accept(right, &b, CHANNEL, |_| true).await;
    assert!(matches!(result, Err(FleetError::TooLong)));
    let mut rest = Vec::new();
    raw.read_to_end(&mut rest).await.expect("read");
    assert_eq!(rest, [] as [u8; 0]);
}

#[tokio::test]
async fn an_empty_or_garbage_first_message_gets_no_byte() {
    for message in [Vec::new(), vec![7_u8; 96], vec![7_u8; 10]] {
        let b = secret();
        let (mut raw, right) = duplex(1 << 16);
        let mut bytes = b"ensemblr-fleet".to_vec();
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.extend_from_slice(&u16::try_from(message.len()).expect("small").to_be_bytes());
        bytes.extend_from_slice(&message);
        raw.write_all(&bytes).await.expect("write");
        let result = accept(right, &b, CHANNEL, |_| true).await;
        assert!(matches!(result, Err(FleetError::Noise(_))), "{result:?}");
        let mut rest = Vec::new();
        raw.read_to_end(&mut rest).await.expect("read");
        assert_eq!(rest, [] as [u8; 0]);
    }
}

#[tokio::test]
async fn a_replayed_first_message_gets_a_second_the_replayer_cannot_use() {
    let recorded = record().await;
    let (mut replayer, stream_of_responder) = replayed(&recorded).await;

    // The responder answered with message 2: 2 + 48 bytes, from a fresh
    // ephemeral key, so it is not the one the real caller got.
    let mut second = [0_u8; 50];
    replayer.read_exact(&mut second).await.expect("message 2");
    assert_eq!(&second[..2], &48_u16.to_be_bytes());

    // The replayer holds neither the caller's static key nor the ephemeral it
    // sent, so it has no transport state: whatever it sends fails its check
    // and never becomes a byte on the responder's side.
    let mut forged = 40_u16.to_be_bytes().to_vec();
    forged.extend_from_slice(&[9_u8; 40]);
    replayer.write_all(&forged).await.expect("write");
    let (mut reader, _writer) = stream_of_responder.into_split();
    let mut got = [0_u8; 8];
    let error = reader.read(&mut got).await.expect_err("a forged message");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(got, [0_u8; 8]);
}
