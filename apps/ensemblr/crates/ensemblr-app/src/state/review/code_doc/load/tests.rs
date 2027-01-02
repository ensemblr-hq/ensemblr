use std::collections::BTreeSet;
use std::sync::Arc;

use ensemblr_client::{FileRef, TextAnswer, TextMeta};
use ensemblr_core::review::ContentHash;
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;
use sha2::Digest as _;

use super::{moved, pictured, read_file, retries};
use crate::model::review::text::Lines;
use crate::model::workspaces::testing::workspace_id;
use crate::state::blobs::Blobs;
use crate::state::fake_daemon::{FakeDaemon, PATIENCE, gate, wait_until};
use crate::state::retry::{RETRY_FIRST, retried};
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};
use crate::ui::chat::view::tests::{connected, fake};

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

/// Returns a file's answer reading `text`.
fn text_answer(text: &str) -> serde_json::Value {
    json!({"ok": {"type": "review", "review": "text", "text": TextAnswer {
        hash: ContentHash::from_bytes([1; 20]),
        text: Some(text.to_owned()),
        bytes: 4,
        lines: 1,
        truncated: false,
        outside: false,
        resolved: None,
    }}})
}

/// Opens `preview` against a fake daemon answering with `answer`, which
/// drops every connection once while the first request that passes `accepts` is
/// answered.
/// `cx` is the test's context. Returns the daemon, its runtime and the document.
fn opened_through_a_drop(
    preview: Preview,
    accepts: impl Fn(&serde_json::Value) -> bool + Clone + Send + Sync + 'static,
    answer: impl Fn(&serde_json::Value) -> Option<serde_json::Value> + Send + Sync + 'static,
    cx: &mut TestAppContext,
) -> (FakeDaemon, tokio::runtime::Runtime, Entity<CodeDoc>) {
    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let first = std::sync::atomic::AtomicBool::new(true);
    let chosen = accepts.clone();
    let fake = fake(Vec::new(), move |request| {
        if chosen(request) && first.swap(false, std::sync::atomic::Ordering::SeqCst) {
            hold();
        }
        answer(request)
    });
    let (app, runtime) = connected(&fake, 0, cx);
    let review = cx.new(|cx| ReviewState::new(app, cx));
    let doc = cx.new(|cx| CodeDoc::new(review, preview, cx));
    wait_until(cx, |_| {
        fake.frames().iter().any(|frame| accepts(&frame["request"]))
    });
    fake.drop_connections();
    release.send(()).unwrap();
    (fake, runtime, doc)
}

#[gpui::test]
fn a_file_read_dropped_with_the_connection_shows_once_it_returns(cx: &mut TestAppContext) {
    let preview = Preview::File {
        workspace: workspace_id(1),
        worktree: None,
        file: FileRef::Workspace {
            path: RepoPath::parse("a.rs").unwrap(),
        },
    };
    let (_fake, _runtime, doc) = opened_through_a_drop(
        preview,
        |request| request["review"] == "read_text",
        |request| (request["review"] == "read_text").then(|| text_answer("fn a")),
        cx,
    );

    wait_until(cx, |cx| {
        doc.read_with(cx, |doc, _| matches!(doc.content(), Content::File { .. }))
    });
}

#[gpui::test]
fn a_conflicts_markers_dropped_with_the_connection_are_read_again(cx: &mut TestAppContext) {
    let path = RepoPath::parse("a.rs").unwrap();
    let side = TextMeta {
        hash: None,
        lines: 0,
        bytes: 0,
        binary: false,
        truncated: false,
    };
    let conflict = ensemblr_client::ConflictDiff {
        kind: ensemblr_client::ConflictKind::InProgress,
        diff: ensemblr_client::FileDiff {
            path: path.clone(),
            status: ensemblr_core::review::ChangeStatus::Modified,
            key: ensemblr_client::DiffKey {
                old: None,
                new: None,
            },
            old: side,
            new: side,
            hunks: Vec::new(),
            lines: None,
            texts: Vec::new(),
        },
        base: None,
        worktree: Some(ContentHash::from_bytes([9; 20])),
    };
    let conflict = json!({"ok": {"type": "review", "review": "conflict", "conflict": conflict}});
    let preview = Preview::Conflict {
        workspace: workspace_id(1),
        path,
    };
    let (_fake, _runtime, doc) = opened_through_a_drop(
        preview,
        |request| request["review"] == "read_text",
        move |request| match request["review"].as_str() {
            Some("read_conflict") => Some(conflict.clone()),
            Some("read_text") => Some(text_answer("<<<<<<< ours")),
            _ => None,
        },
        cx,
    );

    wait_until(cx, |cx| doc.read_with(cx, |doc, _| doc.markers.is_some()));
    doc.update(cx, |doc, cx| {
        assert!(doc.marking.is_some());
        doc.load(cx);
        assert!(doc.marking.is_none());
    });
}

#[gpui::test]
fn the_last_contents_markers_are_not_kept_for_the_next(cx: &mut TestAppContext) {
    let preview = Preview::File {
        workspace: workspace_id(1),
        worktree: None,
        file: FileRef::Workspace {
            path: RepoPath::parse("a.rs").unwrap(),
        },
    };
    let (_fake, _runtime, doc) = opened_through_a_drop(
        preview,
        |request| request["review"] == "read_text",
        |request| (request["review"] == "read_text").then(|| text_answer("fn a")),
        cx,
    );
    wait_until(cx, |cx| {
        doc.read_with(cx, |doc, _| matches!(doc.content(), Content::File { .. }))
    });

    doc.update(cx, |doc, cx| {
        doc.markers = Some(Lines::new("<<<<<<< ours".into()));
        doc.receive(Content::Loading, cx);
        assert!(doc.markers.is_none());
    });
}

/// Returns a preview of the worktree file at `path`.
fn file_preview(path: &str) -> Preview {
    Preview::File {
        workspace: workspace_id(1),
        worktree: None,
        file: FileRef::Workspace {
            path: RepoPath::parse(path).unwrap(),
        },
    }
}

#[gpui::test]
fn a_diff_read_dropped_with_the_connection_shows_once_it_returns(cx: &mut TestAppContext) {
    let path = RepoPath::parse("a.rs").unwrap();
    let side = TextMeta {
        hash: None,
        lines: 0,
        bytes: 0,
        binary: false,
        truncated: false,
    };
    let diff = ensemblr_client::FileDiff {
        path: path.clone(),
        status: ensemblr_core::review::ChangeStatus::Modified,
        key: ensemblr_client::DiffKey {
            old: None,
            new: None,
        },
        old: side,
        new: side,
        hunks: Vec::new(),
        lines: None,
        texts: Vec::new(),
    };
    let diff = json!({"ok": {"type": "review", "review": "file_diff", "diff": diff}});
    let preview = Preview::Diff {
        workspace: workspace_id(1),
        worktree: None,
        source: ensemblr_core::review::DiffSource::AllChanges,
        path,
    };
    let (_fake, _runtime, doc) = opened_through_a_drop(
        preview,
        |request| request["review"] == "read_file_diff",
        move |request| (request["review"] == "read_file_diff").then(|| diff.clone()),
        cx,
    );

    wait_until(cx, |cx| {
        doc.read_with(cx, |doc, _| matches!(doc.content(), Content::Diff { .. }))
    });
}

/// Reads `path`, its text `text`, from a fake daemon on another Machine,
/// keeping blobs in `cache`, and drops every connection once while the first
/// blob is asked for. Returns what the read, tried again, brought back.
fn read_remote_through_a_drop(
    path: &'static str,
    text: &'static str,
    cache: &std::path::Path,
) -> Result<super::Read, ensemblr_client::ClientError> {
    let (release, hold) = gate();
    let (asked, first_stat) = std::sync::mpsc::channel();
    let first = std::sync::atomic::AtomicBool::new(true);
    let fake = FakeDaemon::start(move |request| {
        let response = match request["blob"].as_str() {
            Some("stat") => {
                if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
                    let _gone = asked.send(());
                    hold();
                }
                json!({"type": "blob_stat",
                    "hash": format!("{:x}", sha2::Sha256::digest(b"png")),
                    "size": 3, "media_type": "image/png"})
            }
            Some(_) => json!({"type": "blob_chunk", "offset": 0,
                "bytes": ensemblr_client::BlobChunk::new(0, b"png").bytes}),
            None => {
                let mut answer = text_answer(text)["ok"].take();
                answer["text"]["resolved"] = json!(format!("/far/away/{path}"));
                answer
            }
        };
        json!({ "ok": response })
    });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let blobs = Blobs::new(cache.to_owned());
    let dial = ensemblr_client::SocketDial {
        socket: fake.socket().to_owned(),
    };
    let client = runtime
        .block_on(ensemblr_client::Client::dial(
            Arc::new(dial),
            "picture test",
        ))
        .unwrap();
    let reading = runtime.spawn(async move {
        let open = || {
            let file = FileRef::Workspace {
                path: RepoPath::parse(path).unwrap(),
            };
            read_file(&client, workspace_id(1), None, file, &blobs)
        };
        retried(open, RETRY_FIRST, |_| {}).await
    });
    first_stat.recv_timeout(PATIENCE).unwrap();
    fake.drop_connections();
    release.send(()).unwrap();
    runtime.block_on(reading).unwrap()
}

#[test]
fn a_picture_fetch_dropped_with_the_connection_draws_once_it_returns() {
    let cache = tempfile::tempdir().unwrap();
    let read = read_remote_through_a_drop("shot.png", "png", cache.path());

    let Ok(super::Read::File { picture, .. }) = read else {
        panic!("the picture's file wasn't read");
    };
    assert!(matches!(
        picture,
        crate::state::review::code_doc::Picture::Drawn(_)
    ));
}

#[test]
fn a_markdown_image_fetch_dropped_with_the_connection_is_laid_out_once_it_returns() {
    let cache = tempfile::tempdir().unwrap();
    let read = read_remote_through_a_drop("notes.md", "![a](a.png)", cache.path());

    let Ok(super::Read::File {
        root: Some(root), ..
    }) = read
    else {
        panic!("the Markdown file wasn't read");
    };
    assert!(root.join("a.png").exists());
}

#[gpui::test]
fn a_markdown_root_read_dropped_with_the_connection_is_found_once_it_returns(
    cx: &mut TestAppContext,
) {
    let (_fake, _runtime, doc) = opened_through_a_drop(
        file_preview("notes.md"),
        |request| request["review"] == "read_text" && request["text"]["file"]["kind"] == "external",
        move |request| {
            (request["review"] == "read_text").then(|| {
                let mut answer = text_answer("![a](a.png)");
                answer["ok"]["text"]["resolved"] = json!("/far/away/notes.md");
                answer
            })
        },
        cx,
    );

    wait_until(cx, |cx| {
        doc.read_with(cx, |doc, _| {
            matches!(doc.content(), Content::File { root: Some(_), .. })
        })
    });
}
