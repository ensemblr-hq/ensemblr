use std::collections::BTreeSet;
use std::sync::Arc;

use ensemblr_client::{FileRef, TextAnswer, TextMeta};
use ensemblr_core::review::ContentHash;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use serde_json::json;
use sha2::Digest as _;

use super::{moved, pictured, read_file, retries};
use crate::state::blobs::Blobs;
use crate::state::fake_daemon::FakeDaemon;

#[test]
fn a_childs_pictures_are_asked_of_a_remote_daemon_in_the_child() {
    let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
    let fake = FakeDaemon::start(|request| {
        let response = match request["blob"].as_str() {
            Some("stat") => json!({"type": "blob_stat",
                "hash": format!("{:x}", sha2::Sha256::digest(b"png")),
                "size": 3, "media_type": "image/png"}),
            Some(_) => json!({"type": "blob_chunk", "offset": 0,
                "bytes": ensemblr_client::BlobChunk::new(0, b"png").bytes}),
            None => json!({"type": "review", "review": "text", "text": TextAnswer {
                hash: ContentHash::from_bytes([1; 20]),
                text: Some("![a](inline.png)".to_owned()),
                bytes: 14,
                lines: 1,
                truncated: false,
                outside: false,
                resolved: Some("/far/away/file.png".into()),
            }}),
        };
        json!({ "ok": response })
    });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let blobs = Blobs::new(cache.path().to_owned());
    runtime.block_on(async {
        let dial = ensemblr_client::SocketDial {
            socket: fake.socket().to_owned(),
        };
        let client = ensemblr_client::Client::dial(Arc::new(dial), "picture test")
            .await
            .unwrap();
        for path in ["shot.png", "notes.md"] {
            let file = FileRef::Workspace {
                path: RepoPath::parse(path).unwrap(),
            };
            let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
            read_file(&client, workspace, Some(child), file, &blobs)
                .await
                .unwrap();
        }
    });

    let asked: BTreeSet<_> = fake
        .requests("blob")
        .iter()
        .map(|request| {
            let place = &request["place"];
            assert_eq!(place["worktree"], json!(child), "{place}");
            place["file"]["path"].to_string()
        })
        .collect();
    assert_eq!(
        asked,
        BTreeSet::from([r#""inline.png""#.to_owned(), r#""shot.png""#.to_owned()]),
        "the picture and the Markdown file's image"
    );
}

#[test]
fn a_failed_read_again_goes_again_only_after_the_daemon_next_spoke() {
    assert!(!retries(None, 7));
    assert!(!retries(Some(7), 7), "a relayout alone doesn't ask again");
    assert!(retries(Some(7), 8));
}

fn side(binary: bool, exists: bool) -> TextMeta {
    TextMeta {
        hash: exists.then(|| ContentHash::from_bytes([1; 20])),
        binary,
        ..TextMeta::default()
    }
}

#[test]
fn a_binary_pictures_diff_shows_the_picture_while_it_exists() {
    let png = RepoPath::parse("assets/shot.png").unwrap();
    assert!(pictured(&png, &side(true, true)));
    assert!(!pictured(&png, &side(true, false)), "a deleted picture");
    let svg = RepoPath::parse("assets/logo.svg").unwrap();
    assert!(!pictured(&svg, &side(false, true)), "an SVG's diff is text");
    let blob = RepoPath::parse("assets/data.bin").unwrap();
    assert!(!pictured(&blob, &side(true, true)));
}

#[test]
fn a_diff_is_read_again_once_for_each_change_the_list_shows() {
    let (a, b) = (
        ContentHash::from_bytes([1; 20]),
        ContentHash::from_bytes([2; 20]),
    );
    assert!(!moved((None, Some(a)), (None, Some(a)), None));
    assert!(moved((None, Some(b)), (None, Some(a)), None));
    assert!(!moved(
        (None, Some(b)),
        (None, Some(a)),
        Some((None, Some(b)))
    ));
    assert!(moved(
        (None, Some(a)),
        (None, Some(b)),
        Some((None, Some(b)))
    ));
}

#[test]
fn a_diff_whose_file_left_the_list_is_read_again_once() {
    use ensemblr_core::review::{ChangeStatus, ChangedFile};

    use super::listed;

    let (a, b) = (
        ContentHash::from_bytes([1; 20]),
        ContentHash::from_bytes([2; 20]),
    );
    let path = RepoPath::parse("src/x.rs").unwrap();
    let files = vec![ChangedFile {
        path: path.clone(),
        status: ChangeStatus::Modified,
        lines: None,
        binary: false,
        old: Some(a),
        new: Some(b),
    }];
    assert_eq!(listed(&files, &path), (Some(a), Some(b)));
    // Its edit undone: the row goes, the diff showing it reads again.
    let gone = listed(&[], &path);
    assert!(moved(gone, (Some(a), Some(b)), None));
    // Read again, it shows the file unchanged: no read after that.
    assert!(!moved(gone, (Some(a), Some(a)), Some(gone)));
}

#[test]
fn a_worktree_diff_follows_the_other_worktree_sources_list() {
    use ensemblr_core::review::{CommitId, DiffSource};

    use super::seen;

    let (a, b, c) = (
        ContentHash::from_bytes([1; 20]),
        ContentHash::from_bytes([2; 20]),
        ContentHash::from_bytes([3; 20]),
    );
    let (all, uncommitted) = (DiffSource::AllChanges, DiffSource::Uncommitted);
    let commit = DiffSource::Commit {
        commit: CommitId::from_bytes([7; 20]),
    };
    // Same source: the list's own texts.
    assert_eq!(
        seen((Some(a), Some(b)), &all, &all, Some(c)),
        Some((Some(a), Some(b)))
    );
    // An agent edit listed under Uncommitted reaches an All changes diff.
    let listed = seen((Some(a), Some(c)), &uncommitted, &all, Some(b));
    assert_eq!(listed, Some((Some(b), Some(c))));
    assert!(moved(listed.unwrap(), (Some(b), Some(a)), None));
    // A commit's diff never moves, and a commit's list says nothing of
    // the worktree.
    assert_eq!(seen((Some(a), Some(b)), &all, &commit, Some(c)), None);
    assert_eq!(seen((Some(a), Some(b)), &commit, &all, Some(c)), None);
}
