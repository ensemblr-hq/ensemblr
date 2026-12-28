//! The handshake's bytes, as a daemon of an earlier version wrote them
//! (ADR 0174, phase 19 step 0 §6). Whatever else a version changes, a client
//! and a daemon of any two versions must still read each other's hello and
//! rejection, because that is how each tells the user which side is older.
//! Never edit a recorded line: add one for a new version beside it.
#![expect(
    clippy::unwrap_used,
    reason = "a recorded line that doesn't read fails the test"
)]

use ensemblr_protocol::frame::read_message;
use ensemblr_protocol::handshake::{Hello, HelloReply, PROTOCOL_MISMATCH};

/// A frame: four bytes of big-endian length, then the JSON.
fn framed(json: &str) -> Vec<u8> {
    let mut bytes = u32::try_from(json.len()).unwrap().to_be_bytes().to_vec();
    bytes.extend_from_slice(json.as_bytes());
    bytes
}

#[tokio::test]
async fn a_hello_recorded_at_version_27_still_reads() {
    let recorded = framed(r#"{"protocol":27,"client":"ensemblr-app 0.1.0"}"#);

    let hello: Hello = read_message(&mut recorded.as_slice())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        hello,
        Hello {
            protocol: 27,
            client: "ensemblr-app 0.1.0".to_owned(),
        }
    );
}

#[tokio::test]
async fn a_rejection_recorded_at_version_27_still_reads() {
    let recorded = framed(r#"{"outcome":"rejected","protocol":27,"reason":"protocol_mismatch"}"#);

    let reply: HelloReply = read_message(&mut recorded.as_slice())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        reply,
        HelloReply::Rejected {
            protocol: 27,
            reason: PROTOCOL_MISMATCH.to_owned()
        }
    );
}

#[tokio::test]
async fn a_welcome_recorded_at_version_27_still_reads() {
    let recorded = framed(r#"{"outcome":"welcome","protocol":27,"daemon":"0.1.0"}"#);

    let reply: HelloReply = read_message(&mut recorded.as_slice())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        reply,
        HelloReply::Welcome {
            protocol: 27,
            daemon: "0.1.0".to_owned(),
        }
    );
}

#[tokio::test]
async fn a_hello_from_0_3_5_offering_the_cutover_review_still_reads() {
    let recorded =
        framed(r#"{"protocol":96,"client":"ensemblr-app 0.3.5","offer_cutover_review":true}"#);

    let hello: Hello = read_message(&mut recorded.as_slice())
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        hello,
        Hello {
            protocol: 96,
            client: "ensemblr-app 0.3.5".to_owned(),
        }
    );
}

#[tokio::test]
async fn a_rejection_from_a_future_version_with_new_fields_still_names_its_version() {
    let recorded = framed(
        r#"{"outcome":"rejected","protocol":99,"reason":"protocol_mismatch","daemon":"9.0.0"}"#,
    );

    let reply: HelloReply = read_message(&mut recorded.as_slice())
        .await
        .unwrap()
        .unwrap();

    assert!(matches!(reply, HelloReply::Rejected { protocol: 99, .. }));
}
