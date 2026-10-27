use ensemblr_crypto::AccountKey;
use ensemblr_event::BlobHash;

use super::{SealName as _, open_file, seal_file};
use crate::sync::port::SyncProblem;

#[test]
fn a_file_goes_up_sealed_under_its_own_key_and_comes_back_whole() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("part");
    std::fs::write(&file, b"a bundle's chunk").unwrap();
    let key = AccountKey::from_bytes([3; 32]);

    let staged = seal_file(&file, &key, 1024).unwrap();
    let again = seal_file(&file, &key, 1024).unwrap();

    assert_eq!(staged.blob.hash, BlobHash::of(b"a bundle's chunk"));
    assert_eq!(staged.blob.size, 16);
    // The same file is the same blob on the server, named by what was sealed.
    assert_eq!(staged.blob, again.blob);
    assert_ne!(staged.blob.seal_name(), staged.blob.hash);
    let sealed = std::fs::read(staged.file.path()).unwrap();
    assert!(!sealed.windows(6).any(|window| window == b"bundle"));
    let out = dir.path().join("restored/part");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    open_file(
        staged.file.path(),
        &staged.blob,
        &staged.blob.seal.unwrap(),
        &out,
    )
    .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), b"a bundle's chunk");
}

#[test]
fn a_file_over_the_servers_limit_is_refused_before_it_goes_up() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("part");
    std::fs::write(&file, [7_u8; 101]).unwrap();
    let key = AccountKey::from_bytes([3; 32]);

    let refused = seal_file(&file, &key, 100);

    assert!(matches!(
        refused,
        Err(SyncProblem::TooLarge {
            size: 101,
            limit: 100
        })
    ));
    std::fs::write(&file, [7_u8; 100]).unwrap();
    assert!(seal_file(&file, &key, 100).is_ok());
}

#[test]
fn a_blob_that_isnt_the_file_its_event_names_isnt_written() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("part");
    std::fs::write(&file, b"one").unwrap();
    let staged = seal_file(&file, &AccountKey::from_bytes([3; 32]), 1024).unwrap();
    let mut other = staged.blob;
    other.hash = BlobHash::of(b"two");
    let out = dir.path().join("out");

    let refused = open_file(staged.file.path(), &other, &staged.blob.seal.unwrap(), &out);

    assert!(matches!(refused, Err(SyncProblem::Refused(_))));
    assert!(!out.exists());
}

mod against_a_server {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::time::Duration;

    use ensemblr_core::paths::Places;
    use ensemblr_core::{AccountId, EmailAddress, WorkspaceId};
    use ensemblr_crypto::{AccountKey, CollaboratorKeyPair};
    use ensemblr_server::testing::{TestServer, machine};
    use ensemblr_sync::wire::{App, MachineToken};
    use uuid::Uuid;

    use crate::config::Config;
    use crate::sync::account::AccountFile;
    use crate::sync::engine::{Engine, Session};
    use crate::sync::port::{Claim, Holder, SyncPort};

    const ADA: &str = "ada@example.com";

    /// An engine signed in to `server` as Machine `n`, with Ada's key.
    fn engine(server: &TestServer, n: u128, dir: &std::path::Path) -> Engine {
        let token = server.sign_in_as(ADA, machine(n), App::Ensemblr);
        let engine = Engine::new(&Config::new(Places::under(dir)));
        let key = AccountKey::from_bytes([9; 32]);
        let session = Session {
            client: server.client(),
            token: MachineToken::new(token.clone()),
            file: AccountFile {
                server: format!("http://{}", server.address()),
                email: EmailAddress::parse(ADA).unwrap(),
                account: AccountId::from_uuid(Uuid::nil()),
                machine: machine(n),
                token,
                key: key.to_base64(),
            },
            pair: CollaboratorKeyPair::of(&key),
            key,
            max_file: AtomicU64::new(1024),
            checked: AtomicBool::new(true),
        };
        engine.with(|inner| inner.session = Some(Arc::new(session)));
        engine
    }

    #[test]
    fn a_file_goes_up_sealed_and_comes_down_whole_and_a_lease_is_one_machines() {
        let server = TestServer::start();
        let dir = tempfile::tempdir().unwrap();
        let (mac, desk) = (
            engine(&server, 1, dir.path()),
            engine(&server, 2, dir.path()),
        );
        let file = dir.path().join("chunk");
        std::fs::write(&file, b"part of a bundle").unwrap();
        let workspace = WorkspaceId::from_uuid(Uuid::from_u128(0x3e5e));
        let runtime = tokio::runtime::Runtime::new().unwrap();

        runtime.block_on(async {
            assert_eq!(mac.max_file(), 1008);
            let blobs = mac.upload(&[file.as_path()]).await.unwrap();
            let again = mac.upload(&[file.as_path()]).await.unwrap();
            assert_eq!(blobs, again);
            let down = dir.path().join("down/chunk");
            desk.download(&blobs[0], &down).await.unwrap();
            assert_eq!(std::fs::read(&down).unwrap(), b"part of a bundle");

            let Claim::Granted {
                lease,
                cut_off: None,
            } = mac.claim(workspace).await.unwrap()
            else {
                panic!("the Mac didn't get a free lease");
            };
            assert_eq!(
                desk.claim(workspace).await.unwrap(),
                Claim::Taken {
                    holder: Holder {
                        machine: machine(1),
                        name: format!("machine {}", machine(1)),
                        email: None,
                    }
                }
            );
            assert!(matches!(
                mac.renew(workspace, lease).await.unwrap(),
                Claim::Granted { .. }
            ));
            mac.release(workspace, lease).await.unwrap();
            assert!(matches!(
                desk.claim(workspace).await.unwrap(),
                Claim::Granted { cut_off: None, .. }
            ));
            assert_eq!(mac.renew(workspace, lease).await.unwrap(), Claim::Lost);
            assert!(matches!(
                mac.round(Duration::from_secs(5)).await,
                Err(crate::sync::port::SyncProblem::NotSignedIn)
            ));
        });
    }
}
