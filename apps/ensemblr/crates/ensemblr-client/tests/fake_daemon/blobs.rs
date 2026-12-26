//! Reads of bytes in place of paths: what the client takes from a daemon
//! that answers with more than it should.

use std::path::PathBuf;

use super::{FakeDaemon, exchange, within};
use ensemblr_client::{BlobChunk, BlobHash, BlobPlace, BlobStat, Client, ClientError};
use ensemblr_core::attachment::STORE_MAX;
use ensemblr_protocol::{BlobRequest, Outcome, Request, Response};

const SESSION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

fn place() -> BlobPlace {
    BlobPlace::Media {
        session: SESSION.parse().unwrap(),
        path: PathBuf::from("/tmp/picture.png"),
    }
}

fn hash() -> BlobHash {
    BlobHash("ab".repeat(32))
}

#[tokio::test]
async fn a_whole_read_refuses_a_size_larger_than_any_daemon_serves() {
    let stat = BlobStat {
        hash: hash(),
        size: STORE_MAX + 1,
        media_type: None,
    };

    let (asked, read) = exchange(Outcome::Ok(Response::BlobStat(stat)), async |client| {
        client.read_blob_all(place()).await
    })
    .await;

    assert_eq!(asked, Request::Blob(BlobRequest::Stat { place: place() }));
    assert!(matches!(read, Err(ClientError::Unexpected)));
}

#[tokio::test]
async fn a_chunk_longer_than_asked_is_refused() {
    let chunk = BlobChunk::new(0, &[7; 8]);

    let (_, read) = exchange(Outcome::Ok(Response::BlobChunk(chunk)), async |client| {
        client.read_blob(place(), hash(), 0, 4).await
    })
    .await;

    assert!(matches!(read, Err(ClientError::Unexpected)));
}

#[tokio::test]
async fn a_whole_read_refuses_bytes_whose_hash_isnt_the_stats() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let stat = BlobStat {
            hash: hash(),
            size: 4,
            media_type: None,
        };
        let frame = peer.request().await;
        peer.respond(frame.id, Response::BlobStat(stat)).await;
        let frame = peer.request().await;
        let chunk = BlobChunk::new(0, b"test");
        peer.respond(frame.id, Response::BlobChunk(chunk)).await;
    };
    let client = Box::pin(async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.read_blob_all(place()).await
    });

    let ((), read) = within(async { tokio::join!(server, client) }).await;

    assert!(matches!(read, Err(ClientError::Unexpected)));
}
