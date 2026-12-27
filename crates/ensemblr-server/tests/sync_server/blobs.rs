//! Blobs: files by their hash, streamed through the daemon's client
//! (ADR 0074).

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_event::BlobHash;
use ensemblr_server::{ByteSize, Config};
use ensemblr_sync::wire::{BlobList, ErrorKind};
use serde_json::json;

use crate::support::{Cli as _, TestServer, assert_none, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

/// Writes `bytes` to a new file in the test's directory and answers its
/// path and hash.
fn file(server: &TestServer, name: &str, bytes: &[u8]) -> (PathBuf, BlobHash) {
    let directory = server.files().join("uploads");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(name);
    fs::write(&path, bytes).unwrap();
    (path, BlobHash::of(bytes))
}

/// Every file under `directory`, however deep.
pub(crate) fn files_under(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .flat_map(|entry| {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files_under(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

/// What a blob of at most 4 KiB is charged: one block.
const BLOCK: u64 = 4096;

fn small_limits(config: &mut Config) {
    config.limits.file = ByteSize::bytes(1024);
    config.limits.account = ByteSize::bytes(3 * BLOCK);
}

#[test]
fn a_blob_goes_up_from_one_machine_and_comes_down_on_another() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let bytes = b"the scratch's notes\n".repeat(5000);
    let (path, hash) = file(&server, "notes.txt", &bytes);
    let client = server.client();

    server.run(client.put_blob(&ada, &hash, &path)).unwrap();
    let destination = server.files().join("downloads").join("notes.txt");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    server
        .run(client.get_blob(&bob, &hash, &destination))
        .unwrap();

    assert_eq!(fs::read(&destination).unwrap(), bytes);
    assert_eq!(
        files_under(destination.parent().unwrap()),
        [destination],
        "no temporary file is left beside it"
    );
}

#[test]
fn a_blob_is_kept_beside_the_database_under_its_account() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (path, hash) = file(&server, "a", b"abc");

    server
        .run(server.client().put_blob(&ada, &hash, &path))
        .unwrap();

    let kept = files_under(&server.blobs_dir());
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].ends_with(format!("ba/{hash}")), "{kept:?}");
    assert_eq!(fs::read(&kept[0]).unwrap(), b"abc");
}

#[test]
fn bytes_that_dont_hash_to_the_name_are_refused_and_leave_nothing() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (path, _) = file(&server, "a", b"abc");
    let wrong = BlobHash::of(b"something else");
    let client = server.client();

    let error = server
        .run(client.put_blob(&ada, &wrong, &path))
        .unwrap_err();

    assert_eq!(error.kind(), Some(ErrorKind::InvalidRequest), "{error}");
    assert_none(&files_under(&server.blobs_dir()));
    let missing = server
        .run(client.missing_blobs(
            &ada,
            &BlobList {
                hashes: vec![wrong],
            },
        ))
        .unwrap();
    assert_eq!(missing.hashes, [wrong]);
}

#[test]
fn a_file_over_the_limit_is_too_large_whether_or_not_its_length_is_announced() {
    let server = TestServer::start_with(small_limits);
    let ada = server.machine_token(ADA, machine(1));
    let bytes = vec![7_u8; 2048];
    let (path, hash) = file(&server, "big", &bytes);

    let announced = server
        .run(server.client().put_blob(&ada, &hash, &path))
        .unwrap_err();
    assert_eq!(announced.kind(), Some(ErrorKind::TooLarge), "{announced}");

    let token = server.sign_in(BOB, machine(2));
    let streamed = server.put_streamed(&format!("/v1/blobs/{hash}"), &token, &bytes);
    assert_eq!(streamed.status, 413, "{streamed:?}");
    assert_eq!(streamed.kind(), "too_large");
    assert_none(&files_under(&server.blobs_dir()));
}

#[test]
fn a_file_exactly_at_the_limit_is_kept() {
    let server = TestServer::start_with(small_limits);
    let ada = server.machine_token(ADA, machine(1));
    let (path, hash) = file(&server, "edge", &[1_u8; 1024]);

    server
        .run(server.client().put_blob(&ada, &hash, &path))
        .unwrap();
}

#[test]
fn an_account_over_its_total_is_full_and_every_other_account_keeps_its_own() {
    let server = TestServer::start_with(|config| {
        small_limits(config);
        config.limits.account = ByteSize::bytes(2 * BLOCK);
    });
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let client = server.client();
    let (first, first_hash) = file(&server, "one", &[1_u8; 1024]);
    let (second, second_hash) = file(&server, "two", &[2_u8; 1024]);
    let (third, third_hash) = file(&server, "three", &[3_u8; 100]);

    server
        .run(client.put_blob(&ada, &first_hash, &first))
        .unwrap();
    server
        .run(client.put_blob(&ada, &second_hash, &second))
        .unwrap();
    let full = server
        .run(client.put_blob(&ada, &third_hash, &third))
        .unwrap_err();

    assert_eq!(full.kind(), Some(ErrorKind::AccountFull), "{full}");
    assert_eq!(
        files_under(&server.blobs_dir()).len(),
        2,
        "no file for the refused blob"
    );
    // A blob it holds already still goes up: nothing new is stored.
    server
        .run(client.put_blob(&ada, &first_hash, &first))
        .unwrap();
    // Another Account counts its own bytes.
    server
        .run(client.put_blob(&bob, &first_hash, &first))
        .unwrap();
    server
        .run(client.put_blob(&bob, &third_hash, &third))
        .unwrap();
}

#[test]
fn a_blob_put_twice_is_stored_once() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (path, hash) = file(&server, "a", b"abc");
    let client = server.client();

    server.run(client.put_blob(&ada, &hash, &path)).unwrap();
    server.run(client.put_blob(&ada, &hash, &path)).unwrap();

    assert_eq!(files_under(&server.blobs_dir()).len(), 1);
}

#[test]
fn missing_lists_the_hashes_the_account_lacks_in_the_order_asked_once_each() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (path, held) = file(&server, "a", b"held");
    let (lacked, other) = (BlobHash::of(b"lacked"), BlobHash::of(b"other"));
    let client = server.client();
    server.run(client.put_blob(&ada, &held, &path)).unwrap();

    let missing = server
        .run(client.missing_blobs(
            &ada,
            &BlobList {
                hashes: vec![other, held, lacked, other],
            },
        ))
        .unwrap();

    assert_eq!(missing.hashes, [other, lacked]);
}

#[test]
fn a_blob_whose_file_is_gone_counts_as_missing() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (path, hash) = file(&server, "a", b"abc");
    let client = server.client();
    server.run(client.put_blob(&ada, &hash, &path)).unwrap();
    for kept in files_under(&server.blobs_dir()) {
        fs::remove_file(kept).unwrap();
    }

    let missing = server
        .run(client.missing_blobs(&ada, &BlobList { hashes: vec![hash] }))
        .unwrap();
    assert_eq!(missing.hashes, [hash]);
    // And it can go up again.
    server.run(client.put_blob(&ada, &hash, &path)).unwrap();
    assert_eq!(files_under(&server.blobs_dir()).len(), 1);
}

#[test]
fn another_account_cannot_read_a_blob_and_lacks_it() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let (path, hash) = file(&server, "a", b"abc");
    let client = server.client();
    server.run(client.put_blob(&ada, &hash, &path)).unwrap();
    let destination = server.files().join("stolen");

    let error = server
        .run(client.get_blob(&bob, &hash, &destination))
        .unwrap_err();

    assert_eq!(error.kind(), Some(ErrorKind::NotFound), "{error}");
    assert!(!destination.exists());
    let missing = server
        .run(client.missing_blobs(&bob, &BlobList { hashes: vec![hash] }))
        .unwrap();
    assert_eq!(missing.hashes, [hash]);
}

#[test]
fn a_blob_nobody_stored_is_not_found_and_a_bad_hash_is_invalid() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let token = ada.as_str().to_owned();
    let destination = server.files().join("nothing");

    let error = server
        .run(
            server
                .client()
                .get_blob(&ada, &BlobHash::of(b"?"), &destination),
        )
        .unwrap_err();
    assert_eq!(error.kind(), Some(ErrorKind::NotFound));
    let invalid = server.get("/v1/blobs/not-a-hash", Some(&token));
    assert_eq!((invalid.status, invalid.kind()), (400, "invalid_request"));
    let upper = server.get(&format!("/v1/blobs/{}", "A".repeat(64)), Some(&token));
    assert_eq!(upper.status, 400);
}

#[test]
fn a_blob_needs_a_signed_in_machine() {
    let server = TestServer::start();
    let hash = BlobHash::of(b"abc");
    let answer = server.get(&format!("/v1/blobs/{hash}"), None);
    assert_eq!(answer.status, 401);
    let asked = server.post("/v1/blobs/missing", &json!({ "hashes": [] }));
    assert_eq!(asked.status, 401);
}

#[test]
fn removing_an_account_removes_its_blobs_from_disk() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let (path, hash) = file(&server, "a", b"abc");
    let client = server.client();
    server.run(client.put_blob(&ada, &hash, &path)).unwrap();
    server.run(client.put_blob(&bob, &hash, &path)).unwrap();
    assert_eq!(files_under(&server.blobs_dir()).len(), 2);

    let removed = server.cli(&["accounts", "remove", ADA]);
    assert!(removed.status.success(), "{removed:?}");

    let left = files_under(&server.blobs_dir());
    assert_eq!(left.len(), 1, "{left:?}");
    let destination = server.files().join("kept");
    server
        .run(client.get_blob(&bob, &hash, &destination))
        .unwrap();
}

/// Sends `head` and then `body` of an upload to the server, and answers
/// the server's whole reply once it closes the connection.
fn raw_upload(server: &TestServer, head: &str, body: &[u8]) -> String {
    let mut stream = TcpStream::connect(server.address()).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

#[test]
fn an_upload_that_announces_no_length_is_read_only_as_far_as_the_account_has_room() {
    let server = TestServer::start_with(|config| {
        small_limits(config);
        config.upload_stall = Duration::from_secs(60);
    });
    let ada = server.machine_token(ADA, machine(1));
    for n in 1_u8..=3 {
        let (path, hash) = file(&server, &format!("blob{n}"), &[n; 1024]);
        server
            .run(server.client().put_blob(&ada, &hash, &path))
            .unwrap();
    }
    let token = server.sign_in(ADA, machine(2));
    let hash = BlobHash::of(b"more");
    let head = format!(
        "PUT /v1/blobs/{hash} HTTP/1.1\r\nHost: sync\r\nConnection: close\r\n\
         Authorization: Bearer {token}\r\nTransfer-Encoding: chunked\r\n\r\n"
    );

    // One chunk and then nothing: the Account has no room for even that.
    let reply = raw_upload(&server, &head, b"4\r\nmore\r\n");

    assert!(reply.contains("account_full"), "{reply}");
    assert_eq!(files_under(&server.blobs_dir()).len(), 3);
}

#[test]
fn an_upload_that_stalls_is_given_up_on_and_leaves_no_file() {
    let server = TestServer::start_with(|config| {
        config.upload_stall = Duration::from_millis(300);
    });
    let token = server.sign_in(ADA, machine(1));
    let hash = BlobHash::of(b"abcdef");
    let head = format!(
        "PUT /v1/blobs/{hash} HTTP/1.1\r\nHost: sync\r\nConnection: close\r\n\
         Authorization: Bearer {token}\r\nContent-Length: 6\r\n\r\n"
    );

    // Half the bytes, and then nothing.
    let reply = raw_upload(&server, &head, b"abc");

    assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
    assert!(reply.contains("stalled"), "{reply}");
    assert_none(&files_under(&server.blobs_dir()));
}

#[test]
fn nine_stalled_large_event_bodies_in_a_row_leave_the_server_able_to_take_a_push() {
    let server = TestServer::start_with(|config| {
        config.upload_stall = Duration::from_millis(300);
    });
    let token = server.sign_in(ADA, machine(1));
    let head = format!(
        "POST /v1/events HTTP/1.1\r\nHost: sync\r\nConnection: close\r\n\
         Authorization: Bearer {token}\r\nContent-Type: application/json\r\n\
         Content-Length: 2097152\r\n\r\n"
    );

    for _ in 0..9 {
        let reply = raw_upload(&server, &head, b"{\"events\":");
        assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
        assert!(reply.contains("stalled"), "{reply}");
    }

    // A leaked permit would hang this push.
    // The Machine is signed in already: a second sign-in is refused.
    let machine_token = ensemblr_sync::wire::MachineToken::new(token);
    let batch = ensemblr_sync::wire::EventBatch { events: Vec::new() };
    server
        .run(server.client().push_events(&machine_token, &batch))
        .unwrap();
}

#[test]
fn a_blob_whose_file_is_gone_can_be_uploaded_again_with_its_account_at_the_limit() {
    let server = TestServer::start_with(small_limits);
    let ada = server.machine_token(ADA, machine(1));
    let client = server.client();
    let blobs: Vec<_> = (1_u8..=3)
        .map(|n| file(&server, &format!("blob{n}"), &[n; 1024]))
        .collect();
    for (path, hash) in &blobs {
        server.run(client.put_blob(&ada, hash, path)).unwrap();
    }
    for kept in files_under(&server.blobs_dir()) {
        fs::remove_file(kept).unwrap();
    }

    let (path, hash) = &blobs[0];
    server.run(client.put_blob(&ada, hash, path)).unwrap();

    assert_eq!(files_under(&server.blobs_dir()).len(), 1);
}

#[test]
fn files_left_by_an_upload_the_server_died_in_are_removed_when_it_starts() {
    let mut server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (path, hash) = file(&server, "a", b"abc");
    server
        .run(server.client().put_blob(&ada, &hash, &path))
        .unwrap();
    let kept = files_under(&server.blobs_dir()).remove(0);
    let leftover = kept.with_file_name(format!(".{hash}.0123456789abcdef.part"));
    fs::write(&leftover, b"ab").unwrap();

    server.restart_with(|_| {});

    assert!(!leftover.exists());
    assert!(kept.exists());
    let destination = server.files().join("again");
    server
        .run(server.client().get_blob(&ada, &hash, &destination))
        .unwrap();
}

#[test]
fn the_server_says_how_big_a_file_it_keeps() {
    let server = TestServer::start_with(small_limits);

    let info = server.run(server.client().server_info()).unwrap();

    assert_eq!(info.max_file, Some(1024));
}
