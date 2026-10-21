//! What a shell can do to a read-only Folder, at every level that reaches
//! Folders, Full access included (ADR 0092).

use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::AccessLevel;
use concierge_sandbox::Places;

use crate::LEVELS;
use crate::world::{World, lines, write_file};

impl World {
    /// The places of a Task with `Photos/Album`, in the home directory, and
    /// `Taxes/Receipts`, in the writable Folder `Taxes`, read-only.
    fn read_only_places(&self) -> Places {
        for name in [
            "Photos/Album/pic.txt",
            "Photos/other.txt",
            "Taxes/Receipts/r.txt",
        ] {
            write_file(&self.home.join(name), "original\n");
        }
        let read_only = vec![
            self.home.join("Photos/Album"),
            self.home.join("Taxes/Receipts"),
        ];
        let base = self.places();
        Places {
            folders: base.folders.iter().chain(&read_only).cloned().collect(),
            read_only,
            ..base
        }
    }
}

/// Every file under `directory`, with what's in it, in path order.
fn snapshot(directory: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut pending = vec![directory.to_owned()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

/// Every way a shell changes `file` in `folder`, or `folder` itself, or
/// moves `parent`, the directory it's in, aside to write it there.
fn changes(parent: &Path, folder: &str, file: &str) -> Vec<String> {
    let directory = parent.join(folder);
    let file = directory.join(file);
    vec![
        format!("write:{}", file.display()),
        format!("make:{}", directory.join("new.txt").display()),
        format!("make:{}", directory.join("new/deeper.txt").display()),
        format!("remove:{}", file.display()),
        format!("rename:{}", file.display()),
        format!("rename:{}", directory.display()),
        format!("move:{}|{folder}/x.txt", parent.display()),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_only_folder_is_read_from_folder_access_and_never_changed_from_a_shell() {
    let world = world!();
    let places = world.read_only_places();
    // One in the home directory, one in a writable Folder.
    for (parent, folder, file) in [
        ("Photos", "Album", "pic.txt"),
        ("Taxes", "Receipts", "r.txt"),
    ] {
        let parent = world.home.join(parent);
        let directory = parent.join(folder);
        let read = format!("read:{}", directory.join(file).display());
        for (level, expected) in LEVELS.into_iter().zip([false, true, true, true]) {
            assert_eq!(
                world.tries_in(level, &places, &read).await,
                expected,
                "{read} at {level}"
            );
        }
        for action in changes(&parent, folder, file) {
            for level in LEVELS {
                let before = snapshot(&directory);
                let worked = world.tries_in(level, &places, &action).await;
                // At Sandboxed it may land in a tmpfs of the sandbox's own.
                if level.reaches_folders() {
                    assert!(!worked, "{action} worked at {level}");
                }
                assert_eq!(snapshot(&directory), before, "{action} at {level}");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_directory_around_a_read_only_folder_keeps_the_new_files_made_in_it() {
    let world = world!();
    let places = world.read_only_places();
    let cases = [
        ("Photos/new.txt", AccessLevel::HomeAccess),
        ("Taxes/new.txt", AccessLevel::FolderAccess),
    ];
    for (relative, from) in cases {
        let path = world.home.join(relative);
        let action = format!("make:{}", path.display());
        let mut made = 0;
        for level in LEVELS.into_iter().filter(|level| *level >= from) {
            assert!(
                world.tries_in(level, &places, &action).await,
                "{action} at {level}"
            );
            made += 1;
            assert_eq!(lines(&path), made, "{relative} at {level}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn full_access_with_a_read_only_folder_reaches_everything_else() {
    let world = world!();
    let places = world.read_only_places();
    let level = AccessLevel::FullAccess;
    for action in [
        format!("read:{}", world.path(".ssh/id_test")),
        format!("write:{}", world.path("Documents/report.txt")),
        format!("write:{}", world.path(".bashrc")),
        format!("write:{}", world.path("Taxes/.git/config")),
        format!("unix:{}", world.socket.display()),
    ] {
        assert!(
            world.tries_in(level, &places, &action).await,
            "{action} at {level}"
        );
    }
}
