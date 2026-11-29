//! A diff, its words and texts through the daemon (phase 10 plan §2.2,
//! §2.3): one round trip opens a diff with the texts the client lacks; the
//! display caps; binary files; CRLF under `.gitattributes`; texts by
//! content, gone ones refused; files outside the worktree badged; All
//! files' pages with ignored entries flagged.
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
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_client::{
    Client, ClientError, DirEntryKind, Failure, FileRef, NewWorkspace, ReviewFailure,
    SourceRequest, TextRef,
};
use ensemblr_core::review::{ChangeStatus, ContentHash, DiffSource, Lines};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_daemon::Daemon;
use support::{Fixture, git};

struct World {
    fixture: Fixture,
    daemon: Daemon,
    client: Client,
    workspace: WorkspaceId,
    worktree: PathBuf,
}

async fn world() -> World {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "review test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let summary = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary;
    let worktree = fixture.worktree(&summary);
    World {
        fixture,
        daemon,
        client,
        workspace: summary.id,
        worktree,
    }
}

fn path(text: &str) -> RepoPath {
    RepoPath::parse(text).unwrap()
}

fn refused(result: Result<impl std::fmt::Debug, ClientError>) -> ReviewFailure {
    match result {
        Err(ClientError::Daemon(Failure::Review(failure))) => failure,
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_read_opens_a_diff_with_the_texts_the_client_lacks_and_its_words() {
    let world = world().await;
    fs::write(world.worktree.join("README.md"), "demo two\nmore\n").unwrap();

    let diff = world
        .client
        .read_file_diff(
            world.workspace,
            DiffSource::AllChanges,
            path("README.md"),
            Vec::new(),
        )
        .await
        .unwrap();
    assert_eq!(diff.status, ChangeStatus::Modified);
    assert_eq!(
        diff.lines,
        Some(Lines {
            added: 2,
            removed: 1
        })
    );
    assert_eq!((diff.old.lines, diff.new.lines), (1, 2));
    let texts: Vec<&str> = diff.texts.iter().map(|side| side.text.as_str()).collect();
    assert_eq!(texts, ["demo\n", "demo two\nmore\n"]);
    let (old, new) = (diff.key.old.unwrap(), diff.key.new.unwrap());
    assert_eq!((diff.old.hash, diff.new.hash), (Some(old), Some(new)));

    let again = world
        .client
        .read_file_diff(
            world.workspace,
            DiffSource::AllChanges,
            path("README.md"),
            vec![old, new],
        )
        .await
        .unwrap();
    assert_eq!((again.key, &again.hunks), (diff.key, &diff.hunks));
    assert!(again.texts.is_empty(), "the client has both");

    let words = world
        .client
        .read_words(world.workspace, diff.key, 0..5)
        .await
        .unwrap();
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].new[0].line, 0);
    assert_eq!(
        words[0].new[0].ranges.first(),
        Some(&(4..8)),
        "the words added to the line"
    );

    let text = world
        .client
        .read_text(world.workspace, TextRef::Blob { hash: old })
        .await
        .unwrap();
    assert_eq!(
        (text.text.as_deref(), text.outside),
        (Some("demo\n"), false)
    );
    let gone = ContentHash::from_bytes([9; 20]);
    assert_eq!(
        refused(
            world
                .client
                .read_text(world.workspace, TextRef::Blob { hash: gone })
                .await
        ),
        ReviewFailure::TextGone { hash: gone }
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_file_opens_cut_a_binary_one_has_no_text_and_crlf_follows_gitattributes() {
    let world = world().await;
    let tree = &world.worktree;
    let long: String = (0..25_000).map(|line| line.to_string() + "\n").collect();
    fs::write(tree.join("long.txt"), &long).unwrap();
    fs::write(tree.join("blob.bin"), b"\x00\x01binary").unwrap();
    fs::write(tree.join(".gitattributes"), "*.txt text eol=crlf\n").unwrap();
    fs::write(tree.join("crlf.txt"), "a\r\nb\r\n").unwrap();
    git(tree, &["add", ".gitattributes", "crlf.txt"]);
    git(tree, &["commit", "--quiet", "--message", "crlf"]);

    let read = |name: &str| {
        world.client.read_file_diff(
            world.workspace,
            DiffSource::Uncommitted,
            path(name),
            Vec::new(),
        )
    };
    let cut = read("long.txt").await.unwrap();
    assert_eq!(cut.status, ChangeStatus::Untracked);
    assert!(cut.new.truncated);
    assert_eq!(cut.new.lines, 25_000);
    assert_eq!(cut.texts[0].text.lines().count(), 20_000);
    assert_eq!(
        cut.lines,
        Some(Lines {
            added: 25_000,
            removed: 0
        })
    );

    let binary = read("blob.bin").await.unwrap();
    assert!(binary.new.binary);
    assert_eq!(
        (binary.texts.len(), binary.hunks.len(), binary.lines),
        (0, 0, None)
    );

    let uncommitted = world
        .client
        .subscribe_changes(world.workspace, DiffSource::Uncommitted)
        .await
        .unwrap();
    assert!(
        !uncommitted
            .start()
            .files
            .iter()
            .any(|file| file.path.as_str() == "crlf.txt"),
        "the worktree's CRLF is the blob's LF once converted"
    );
    fs::write(tree.join("crlf.txt"), "a\r\nB\r\n").unwrap();
    let crlf = read("crlf.txt").await.unwrap();
    assert_eq!(
        crlf.lines,
        Some(Lines {
            added: 1,
            removed: 1
        })
    );
    let texts: Vec<&str> = crlf.texts.iter().map(|side| side.text.as_str()).collect();
    assert_eq!(texts, ["a\nb\n", "a\nB\n"]);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn files_outside_the_worktree_are_badged_and_one_that_climbs_out_starts_at_the_root() {
    let world = world().await;
    let outside = world.fixture.temp.path().join("notes.md");
    fs::write(&outside, "outside\n").unwrap();
    symlink(&outside, world.worktree.join("link.md")).unwrap();
    let read = |file: FileRef| {
        world
            .client
            .read_text(world.workspace, TextRef::File { file })
    };

    let absolute = read(FileRef::External {
        path: outside.clone(),
    })
    .await
    .unwrap();
    assert_eq!(
        (absolute.text.as_deref(), absolute.outside),
        (Some("outside\n"), true)
    );
    assert_eq!(absolute.resolved, Some(fs::canonicalize(&outside).unwrap()));

    let linked = read(FileRef::Workspace {
        path: path("link.md"),
    })
    .await
    .unwrap();
    assert!(
        linked.outside,
        "a symbolic link out of the worktree is outside"
    );

    let climbing = read(FileRef::External {
        path: PathBuf::from("../../README.md"),
    })
    .await
    .unwrap();
    assert_eq!(
        (climbing.text.as_deref(), climbing.outside),
        (Some("demo\n"), false)
    );

    assert_eq!(
        refused(
            read(FileRef::Workspace {
                path: path("missing.md")
            })
            .await
        ),
        ReviewFailure::NotAFile {
            path: path("missing.md")
        }
    );
    world.daemon.shutdown().await;
}

/// The daemon confirms regular files and refuses directories, symlinks and oversized batches.
#[tokio::test(flavor = "multi_thread")]
async fn existing_files_names_only_files_inside_the_worktree() {
    let world = world().await;
    let tree = &world.worktree;
    fs::create_dir_all(tree.join("node_modules")).unwrap();
    let outside = &world.fixture.root;
    fs::write(outside.join("outside.md"), "outside").unwrap();
    symlink(outside, tree.join("linked")).unwrap();
    symlink(outside.join("outside.md"), tree.join("linked.md")).unwrap();

    let asked = [
        "README.md",
        "node_modules",
        "missing.md",
        "linked/outside.md",
        "linked.md",
    ]
    .map(path)
    .to_vec();
    assert_eq!(
        world
            .client
            .existing_files(world.workspace, asked)
            .await
            .unwrap(),
        [path("README.md")]
    );
    let child = world
        .client
        .cut_worktree(world.workspace, "Check citations".to_owned())
        .await
        .unwrap()
        .summary;
    let child_file = path("child-only.md");
    fs::write(child.path.unwrap().join(child_file.as_str()), "child").unwrap();
    assert_eq!(
        world
            .client
            .existing_files_in(world.workspace, Some(child.id), vec![child_file.clone()])
            .await
            .unwrap(),
        std::slice::from_ref(&child_file)
    );
    assert_eq!(
        world
            .client
            .existing_files(world.workspace, vec![child_file])
            .await
            .unwrap(),
        []
    );

    assert!(RepoPath::parse("../outside.md").is_err());
    let too_many = vec![path("README.md"); 501];
    assert!(
        world
            .client
            .existing_files(world.workspace, too_many)
            .await
            .is_err()
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ignored_paths_names_only_what_git_leaves_out() {
    let world = world().await;
    let asked = vec![
        path("node_modules/left-pad/index.js"),
        path("secret.txt"),
        path(".env.example"),
        path("README.md"),
        path("src/new.rs"),
    ];

    let ignored = world
        .client
        .ignored_paths(world.workspace, asked)
        .await
        .unwrap();
    assert_eq!(
        ignored,
        [path("node_modules/left-pad/index.js"), path("secret.txt")],
        "an ignored directory's file and an ignored file; never a tracked one"
    );

    let too_many = (0..501).map(|at| path(&format!("f{at}"))).collect();
    assert!(
        world
            .client
            .ignored_paths(world.workspace, too_many)
            .await
            .is_err()
    );
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn all_files_pages_a_directory_and_flags_ignored_and_large_ones() {
    let world = world().await;
    let tree = &world.worktree;
    fs::create_dir_all(tree.join("many")).unwrap();
    for file in 0..2001 {
        fs::write(tree.join(format!("many/{file:04}.txt")), "").unwrap();
    }
    fs::create_dir_all(tree.join("node_modules")).unwrap();
    for package in 0..250 {
        fs::create_dir_all(tree.join(format!("node_modules/p{package:03}"))).unwrap();
    }
    let list = |dir: Option<&str>, offset| {
        world
            .client
            .list_directory(world.workspace, dir.map(path), offset, 500)
    };

    let root = list(None, 0).await.unwrap();
    assert!(
        !root
            .entries
            .iter()
            .any(|entry| entry.path.as_str() == ".git")
    );
    let first_file = root
        .entries
        .iter()
        .position(|entry| entry.kind != DirEntryKind::Directory)
        .unwrap();
    assert!(
        root.entries[first_file..]
            .iter()
            .all(|entry| entry.kind != DirEntryKind::Directory)
    );
    let entry = |name: &str| {
        root.entries
            .iter()
            .find(|entry| entry.path.as_str() == name)
            .unwrap()
    };
    assert!(entry("node_modules").ignored && entry("node_modules").large);
    assert!(!entry("many").ignored && entry("many").large);
    assert!(!entry("README.md").ignored && !entry("README.md").large);

    let page = list(Some("many"), 0).await.unwrap();
    assert_eq!((page.entries.len(), page.more), (500, 1501));
    assert_eq!(page.entries[0].path, path("many/0000.txt"));
    let tail = list(Some("many"), 2000).await.unwrap();
    assert_eq!((tail.entries.len(), tail.more), (1, 0));

    // Creating the Workspace may have copied the root's own packages in.
    let packages = fs::read_dir(tree.join("node_modules")).unwrap().count();
    let ignored = list(Some("node_modules"), 0).await.unwrap();
    // An ignored folder lists 200 entries and no more: the rest isn't a
    // page a client could load, so no "N more" row is promised for it.
    assert!(packages > 200, "the cap must be exercised");
    assert_eq!((ignored.entries.len(), ignored.more), (200, 0));
    assert!(ignored.entries.iter().all(|entry| entry.ignored));

    assert_eq!(
        refused(list(Some("README.md"), 0).await),
        ReviewFailure::NotADirectory {
            path: path("README.md")
        }
    );
    world.daemon.shutdown().await;
}
