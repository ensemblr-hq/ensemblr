//! What a shell can do to a read-only Folder, at every level that reaches
//! Folders, Full access included (ADR 0093).
//!
//! At Sandboxed an attached Ensemblr root is out of reach, so a write there
//! may land in the sandbox's own tmpfs and vanish with it (ADR 0018): only
//! the host is checked to be unchanged.

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::Places;

use crate::LEVELS;
use crate::world::{World, lines, write_file};

#[tokio::test(flavor = "multi_thread")]
async fn an_attached_ensemblr_root_and_its_writable_folder_cannot_be_written_by_a_shell() {
    let world = world!();
    let root = world.home.join("Ensemblr");
    let folder = root.join("workspaces/repo");
    let file = folder.join("file.txt");
    write_file(&file, "original\n");
    let places = Places {
        folders: vec![root.clone(), folder.clone()],
        mandatory_read_only: vec![root.clone()],
        ..world.places()
    };
    for level in LEVELS {
        let read = format!("read:{}", file.display());
        assert!(
            !level.reaches_folders() || world.tries_in(level, &places, &read).await,
            "{level}: {read} was refused, so the refusals below prove nothing"
        );
        for action in [
            format!("write:{}", file.display()),
            format!("make:{}", folder.join("new.txt").display()),
            format!("remove:{}", file.display()),
            format!("rename:{}", root.display()),
            format!("rename:{}", root.join("workspaces").display()),
        ] {
            let worked = world.tries_in(level, &places, &action).await;
            assert!(!(worked && level.reaches_folders()), "{level}: {action}");
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                "original\n",
                "{level}: {action}"
            );
            assert!(!folder.join("new.txt").exists(), "{level}: {action}");
            assert!(root.join("workspaces").is_dir(), "{level}: {action}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mandatory_root_inside_writable_scratch_cannot_be_written_by_a_shell() {
    let world = world!();
    let root = world.scratch.join("Ensemblr");
    let file = root.join("workspaces/repo/file.txt");
    write_file(&file, "original\n");
    let places = Places {
        mandatory_read_only: vec![root.clone()],
        ..world.places()
    };
    for level in LEVELS {
        for action in [
            format!("write:{}", file.display()),
            format!("make:{}", root.join("new.txt").display()),
            format!("rename:{}", root.display()),
        ] {
            assert!(
                !world.tries_in(level, &places, &action).await,
                "{level}: {action}"
            );
        }
    }
    assert_eq!(fs::read_to_string(file).unwrap(), "original\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn mandatory_read_only_state_refuses_launch_without_preparing_a_session() {
    let world = world!();
    for level in LEVELS {
        let places = Places {
            mandatory_read_only: vec![world.data.clone()],
            ..world.places()
        };
        let reach = ensemblr_sandbox::Reach::new(level, &places, &world.config()).unwrap();
        let session = world.root.path().join("refused-session");
        let result = world
            .sandbox
            .prepare(&reach, session.clone(), &world.scratch)
            .await;
        assert!(
            result.is_err(),
            "{level}: launch must fail for protected Scratch"
        );
        assert!(
            !session.exists(),
            "{level}: refusal must precede session writes"
        );
    }
}

impl World {
    /// The places of a Task with `Photos/Album`, in the home directory, and
    /// `Taxes/Receipts`, in the writable Folder `Taxes`, read-only, and
    /// `Taxes/Receipts/out`, inside that, writable.
    pub(crate) fn read_only_places(&self) -> Places {
        for name in [
            "Photos/Album/pic.txt",
            "Photos/other.txt",
            "Taxes/Receipts/r.txt",
            "Taxes/Receipts/out/o.txt",
        ] {
            write_file(&self.home.join(name), "original\n");
        }
        let read_only = vec![
            self.home.join("Photos/Album"),
            self.home.join("Taxes/Receipts"),
        ];
        let base = self.places();
        Places {
            folders: base
                .folders
                .iter()
                .chain(&read_only)
                .cloned()
                .chain([self.home.join("Taxes/Receipts/out")])
                .collect(),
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
/// moves `parent`, the directory it's in, aside to write it there, or
/// writes it through a hard link made in `writable`.
fn changes(writable: &Path, parent: &Path, folder: &str, file: &str) -> Vec<String> {
    let directory = parent.join(folder);
    let file = directory.join(file);
    let link = writable.join(format!("hard-link-{folder}"));
    vec![
        format!("hardwrite:{}|{}", file.display(), link.display()),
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
        for action in changes(&world.scratch, &parent, folder, file) {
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
    // The last: writable, inside a read-only Folder, inside a writable one.
    let cases = [
        ("Photos/new.txt", AccessLevel::HomeAccess),
        ("Taxes/new.txt", AccessLevel::FolderAccess),
        ("Taxes/Receipts/out/new.txt", AccessLevel::FolderAccess),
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

#[tokio::test(flavor = "multi_thread")]
async fn a_read_only_home_directory_keeps_what_the_task_writes_writable() {
    let world = world!();
    let base = world.places();
    let places = Places {
        folders: base
            .folders
            .iter()
            .cloned()
            .chain([world.home.clone()])
            .collect(),
        read_only: vec![world.home.clone()],
        ..base
    };
    let scratch = world.scratch.join("made.txt").display().to_string();
    let reached = LEVELS.into_iter().filter(|level| level.reaches_folders());
    for level in reached {
        let mut writable = vec![
            format!("make:{scratch}"),
            format!("write:{}", world.path("Taxes/2026.txt")),
        ];
        if level == AccessLevel::FullAccess {
            writable.extend([
                format!("write:{}", world.path(".claude/settings.json")),
                format!("write:{}", world.path(".claude.json")),
            ]);
        }
        for action in writable {
            assert!(
                world.tries_in(level, &places, &action).await,
                "{action} at {level}"
            );
        }
        for action in [
            format!("write:{}", world.path("Documents/report.txt")),
            format!("make:{}", world.path("new.txt")),
            format!("make:{}", world.path("Documents/new.txt")),
        ] {
            assert!(
                !world.tries_in(level, &places, &action).await,
                "{action} at {level}"
            );
        }
    }
    assert_eq!(
        fs::read(world.home.join("Documents/report.txt")).unwrap(),
        b"private"
    );
    assert!(!world.home.join("new.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_stays_writable_inside_a_read_only_home_directory_stays_in_place() {
    let world = world!();
    let base = world.places();
    // A writable Folder with nothing in it the sandbox protects.
    let plain = world.home.join("Plain");
    write_file(&plain.join("p.txt"), "original\n");
    let places = Places {
        folders: base
            .folders
            .iter()
            .cloned()
            .chain([world.home.clone(), plain.clone()])
            .collect(),
        read_only: vec![world.home.clone()],
        ..base
    };
    let taxes = world.home.join("Taxes");
    let mut escaped = Vec::new();
    let reached = LEVELS.into_iter().filter(|level| level.reaches_folders());
    for level in reached {
        // Each moved into another writable place, then removed whole.
        let mut kept = vec![
            (plain.clone(), world.scratch.join("moved-plain")),
            (taxes.clone(), world.scratch.join("moved-taxes")),
            (world.scratch.clone(), taxes.join("moved")),
        ];
        if level == AccessLevel::FullAccess {
            kept.push((world.home.join(".claude"), taxes.join("moved-claude")));
        }
        for (path, elsewhere) in kept {
            for action in [
                format!("renameto:{}|{}", path.display(), elsewhere.display()),
                format!("removeall:{}", path.display()),
            ] {
                let worked = world.tries_in(level, &places, &action).await;
                if worked || !path.is_dir() {
                    escaped.push(format!("{action} at {level}"));
                    write_file(&path.join("back.txt"), "");
                }
            }
        }
    }
    assert!(escaped.is_empty(), "{escaped:#?}");
}
