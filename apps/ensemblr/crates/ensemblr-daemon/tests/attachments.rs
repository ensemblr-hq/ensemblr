//! The attachment store (phase 8, Builder C): what the composer attaches
//! is stored by content in the worktree's `.context/attachments/` the
//! moment it is attached, or referenced where it is; a Workspace path
//! never leaves the worktree.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_client::{AttachmentProblem, AttachmentSource, ClientError, Failure};
use ensemblr_core::attachment::{Attachment, AttachmentKind, COPY_MAX, STORE_DIR, STORE_MAX};
use support::sessions::{World, fake};

const WEBP: &[u8] = b"RIFF\x24\0\0\0WEBPVP8 rest of the picture";

/// The world's Workspace's worktree.
async fn worktree(world: &World) -> PathBuf {
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let summary = summaries
        .workspaces()
        .iter()
        .find(|summary| summary.id == world.workspace)
        .unwrap()
        .clone();
    world.fixture.worktree(&summary)
}

async fn store(world: &World, source: AttachmentSource) -> Result<Attachment, ClientError> {
    world.client.store_attachment(world.workspace, source).await
}

fn text(text: &str, kind: AttachmentKind, name: &str) -> AttachmentSource {
    AttachmentSource::Text {
        text: text.to_owned(),
        kind,
        name: name.to_owned(),
    }
}

fn external(path: &Path, remove_after: bool) -> AttachmentSource {
    AttachmentSource::External {
        path: path.to_owned(),
        remove_after,
    }
}

/// The names in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_bytes_and_name_are_stored_once() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let outside = world.fixture.temp.path().join("notes.txt");
    fs::write(&outside, "hello\n").unwrap();

    let first = store(&world, text("hello\n", AttachmentKind::Text, "notes"))
        .await
        .unwrap();
    let again = store(&world, text("hello\n", AttachmentKind::Text, "notes"))
        .await
        .unwrap();
    let dropped = store(&world, external(&outside, false)).await.unwrap();

    assert_eq!(first, again);
    assert_eq!((first.name.as_str(), first.bytes), ("notes.txt", 6));
    assert_eq!(first.preview.as_deref(), Some("hello"));
    assert_eq!(dropped.path, first.path);
    assert!(first.path.starts_with(STORE_DIR), "{first:?}");
    let sha = first.path.parent().unwrap();
    assert_eq!(names(&worktree.join(sha)), ["notes.txt"]);
    assert_eq!(
        names(&worktree.join(STORE_DIR)).len(),
        1,
        "a temporary file stayed"
    );
    assert_eq!(fs::read(worktree.join(&first.path)).unwrap(), b"hello\n");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_panes_with_the_same_bytes_stay_two_attachments() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let selection = "cargo test\n\nok: 12 passed\nmore\n";

    let run = store(
        &world,
        text(selection, AttachmentKind::TerminalSelection, "Run · dev"),
    )
    .await
    .unwrap();
    let shell = store(
        &world,
        text(selection, AttachmentKind::TerminalSelection, "Shell · 2"),
    )
    .await
    .unwrap();

    assert_ne!(run.path, shell.path);
    assert_eq!(run.path.parent(), shell.path.parent());
    assert_eq!(
        (run.name.as_str(), shell.name.as_str()),
        ("Run · dev.txt", "Shell · 2.txt")
    );
    assert_eq!(run.kind, AttachmentKind::TerminalSelection);
    assert_eq!(run.preview.as_deref(), Some("cargo test\nok: 12 passed"));
    for attachment in [&run, &shell] {
        assert_eq!(
            fs::read_to_string(worktree.join(&attachment.path)).unwrap(),
            selection
        );
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mislabelled_picture_is_stored_as_its_bytes() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let pasted = world.fixture.temp.path().join("shot.gif");
    fs::write(&pasted, WEBP).unwrap();

    let picture = store(&world, external(&pasted, true)).await.unwrap();

    assert_eq!(
        (picture.kind, picture.name.as_str()),
        (AttachmentKind::Image, "shot.webp")
    );
    assert!(picture.path.starts_with(STORE_DIR), "{picture:?}");
    assert_eq!(fs::read(worktree.join(&picture.path)).unwrap(), WEBP);
    assert!(!pasted.exists(), "the app's temporary file stayed");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_big_file_from_outside_is_referenced_not_copied() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let big = world.fixture.temp.path().join("dump.bin");
    fs::File::create(&big)
        .unwrap()
        .set_len(COPY_MAX + 1)
        .unwrap();
    let pasted = world.fixture.temp.path().join("huge.png");
    fs::File::create(&pasted)
        .unwrap()
        .set_len(STORE_MAX + 1)
        .unwrap();

    let referenced = store(&world, external(&big, false)).await.unwrap();
    let refused = store(&world, external(&pasted, true)).await;

    assert_eq!(referenced.path, big);
    assert_eq!(
        (referenced.kind, referenced.name.as_str(), referenced.bytes),
        (AttachmentKind::File, "dump.bin", COPY_MAX + 1)
    );
    assert!(!worktree.join(STORE_DIR).exists(), "it was copied");
    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Attachment {
                problem: AttachmentProblem::TooLarge { bytes, cap: STORE_MAX }
            })) if bytes == STORE_MAX + 1
        ),
        "{refused:?}"
    );
    assert!(!pasted.exists(), "the app's temporary file stayed");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_dropped_from_the_worktree_is_referenced_where_it_is() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    fs::create_dir_all(worktree.join("src")).unwrap();
    fs::write(worktree.join("src/lib.rs"), "pub fn run() {}\n").unwrap();

    let dropped = store(&world, external(&worktree.join("src/lib.rs"), false))
        .await
        .unwrap();

    assert_eq!(dropped.path, Path::new("src/lib.rs"));
    assert_eq!(dropped.kind, AttachmentKind::File);
    assert!(!worktree.join(STORE_DIR).exists(), "it was copied");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_path_that_leaves_the_worktree_is_refused() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let outside = world.fixture.temp.path().join("secret.txt");
    fs::write(&outside, "secret\n").unwrap();
    std::os::unix::fs::symlink(&outside, worktree.join("escape")).unwrap();
    fs::create_dir_all(worktree.join("docs")).unwrap();
    let leaving = pathdiff(&outside, &worktree);

    let file = world
        .client
        .attach_path(world.workspace, "README.md")
        .await
        .unwrap();
    let folder = world
        .client
        .attach_path(world.workspace, "docs")
        .await
        .unwrap();
    let up = world.client.attach_path(world.workspace, leaving).await;
    let linked = world.client.attach_path(world.workspace, "escape").await;
    let missing = world.client.attach_path(world.workspace, "gone.md").await;

    assert_eq!(
        (file.kind, file.path.as_path(), file.bytes),
        (AttachmentKind::File, Path::new("README.md"), 5)
    );
    assert_eq!(
        (folder.kind, folder.path.as_path(), folder.bytes),
        (AttachmentKind::Folder, Path::new("docs"), 0)
    );
    for refused in [up, linked] {
        assert!(
            matches!(
                &refused,
                Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "path"
            ),
            "{refused:?}"
        );
    }
    assert!(
        matches!(
            missing,
            Err(ClientError::Daemon(Failure::Attachment {
                problem: AttachmentProblem::Unreadable { .. }
            }))
        ),
        "{missing:?}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn text_claiming_to_be_an_issue_a_pull_request_a_session_or_a_terminal_is_refused() {
    let world = World::new(fake(50.0), None).await;
    for kind in [
        AttachmentKind::LinearIssue,
        AttachmentKind::GithubIssue,
        AttachmentKind::PullRequest,
        AttachmentKind::Session,
        AttachmentKind::Terminal,
    ] {
        let refused = store(&world, text("https://example.com", kind, "PR #1")).await;
        assert!(
            matches!(
                &refused,
                Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "kind"
            ),
            "{kind:?}: {refused:?}"
        );
    }
    world.shutdown().await;
}

/// `to` relative to `from`, through `..`: both are under one temporary
/// directory.
fn pathdiff(to: &Path, from: &Path) -> PathBuf {
    let base = to.parent().unwrap();
    let depth = from.strip_prefix(base).unwrap().components().count();
    let mut path: PathBuf = std::iter::repeat_n("..", depth).collect();
    path.push(to.file_name().unwrap());
    path
}
