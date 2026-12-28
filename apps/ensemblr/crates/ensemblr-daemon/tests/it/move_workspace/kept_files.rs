//! A Move back, and the ignored files the first computer's archive kept.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use ensemblr_client::move_workspace::{FinishedArrival, MoveError, finish_pending, move_workspace};
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::WorkspaceSummary;

use super::KEEP_GOING;
use super::world::Pair;
use crate::support::{archive_folder, git, git_out};

/// Writes each `(name, contents)` under `folder`, making its folders.
fn write_all(folder: &Path, files: &[(&str, &str)]) {
    for (name, contents) in files {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }
}

/// Sets the Unix mode of `file` to `mode`.
fn set_mode(file: &Path, mode: u32) {
    fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
}

/// Where a Workspace that left stands: its id, and the archive the source
/// kept of it.
struct Away {
    /// The Workspace.
    workspace: WorkspaceId,
    /// The source's archive folder.
    archive: PathBuf,
}

/// Moves a Workspace with ignored files of its own from `pair`'s source to
/// its target, where `.context/.env` is then removed and `.env.both` is
/// committed with other bytes.
async fn moved_away(pair: &Pair) -> Away {
    let (source, target) = (&pair.source, &pair.target);
    let (summary, _session, _follow) = pair.worked(false).await;
    pair.share_origin();
    write_all(
        &source.fixture.root,
        &[(".env", "CHECKOUT=1\n"), (".env.checkout", "ONLY=1\n")],
    );
    write_all(
        &source.fixture.worktree(&summary),
        &[
            (".env", "EDITED=1\n"),
            (".env.both", "OURS=1\n"),
            (".env.locked", "LOCKED=1\n"),
            (".context/.env", "STALE=1\n"),
        ],
    );
    let there = move_workspace(
        &source.client,
        summary.id,
        &target.client,
        target.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await
    .unwrap();
    target.ready(there.id).await;
    let away = target.fixture.worktree(&there);
    fs::remove_file(away.join(".context/.env")).unwrap();
    write_all(&away, &[(".env.both", "THEIRS=1\n")]);
    git(&away, &["add", "--force", ".env.both"]);
    git(&away, &["commit", "--quiet", "-m", "Track a file A keeps"]);
    Away {
        workspace: summary.id,
        archive: archive_folder(&source.fixture),
    }
}

/// The archive refs of `pair`'s source Project.
fn archive_refs(pair: &Pair) -> String {
    let root = &pair.source.fixture.root;
    git_out(root, &["for-each-ref", "refs/ensemblr/archived"])
}

/// Moves `away`'s Workspace back while one of its kept files can't be read:
/// the commit fails, and the source keeps the archive whole. Then the file is
/// readable again and the Move is finished, answering the Workspace.
async fn moved_back_after_a_failed_commit(pair: &Pair, away: &Away) -> WorkspaceSummary {
    let (source, target) = (&pair.source, &pair.target);
    set_mode(&away.archive.join("files/.env.locked"), 0o000);
    let unfinished = move_workspace(
        &target.client,
        away.workspace,
        &source.client,
        source.environment,
        &KEEP_GOING,
        |_| {},
    )
    .await;

    assert!(
        matches!(unfinished, Err(MoveError::Unfinished { .. })),
        "{unfinished:?}"
    );
    for kept in ["files/.env", "files/.env.both", "files/.env.locked"] {
        assert!(away.archive.join(kept).exists(), "{kept} left the archive");
    }
    assert_ne!(archive_refs(pair), "");
    assert!(source.find(away.workspace, false).await.is_none());

    set_mode(&away.archive.join("files/.env.locked"), 0o644);
    let finished = finish_pending(&target.client, target.environment, &source.client)
        .await
        .unwrap();
    let [FinishedArrival::Committed(back)] = finished.as_slice() else {
        panic!("expected a committed arrival, got {finished:?}");
    };
    back.as_ref().clone()
}

/// A to B to A: what A's archive kept comes back and wins over A's checkout,
/// what B brought stays, and `.context/` is B's. A kept file that can't be
/// placed fails the commit with the archive whole, and the commit repeated
/// after it places nothing twice.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_back_puts_the_kept_files_back() {
    let pair = Pair::new("").await;
    let away = moved_away(&pair).await;
    assert_ne!(archive_refs(&pair), "");

    let back = moved_back_after_a_failed_commit(&pair, &away).await;

    assert_eq!(back.lifecycle, Lifecycle::Live);
    let here = pair.source.fixture.worktree(&back);
    let read = |name: &str| fs::read_to_string(here.join(name)).ok();
    assert_eq!(read(".env").as_deref(), Some("EDITED=1\n"));
    assert_eq!(read(".env.locked").as_deref(), Some("LOCKED=1\n"));
    assert_eq!(read(".env.checkout").as_deref(), Some("ONLY=1\n"));
    assert_eq!(read(".env.both").as_deref(), Some("THEIRS=1\n"));
    assert_eq!(
        read(".context/kept-at-archive/.env.both").as_deref(),
        Some("OURS=1\n")
    );
    assert!(!here.join(".context/kept-at-archive-2").exists());
    assert!(!here.join(".context/kept-at-archive/.env").exists());
    assert_eq!(read(".context/.env"), None);
    assert_eq!(read(".context/notes.md").as_deref(), Some("a note\n"));
    assert!(!away.archive.exists(), "the old archive is left");
    assert_eq!(archive_refs(&pair), "");
    pair.source.shutdown().await;
    pair.target.shutdown().await;
}
