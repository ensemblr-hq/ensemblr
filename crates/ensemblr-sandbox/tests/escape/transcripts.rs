//! A transcript entry replaced by a link (ADR 0301): a Task can't make one,
//! and the next Task started in that directory gets nothing through one.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::{Places, claude_projects_entry};

use crate::SESSION;
use crate::claude_home::{can, sandboxed};
use crate::world::{World, write_file};

/// The places a link points at: each one's path under the home directory, a
/// file in it, and the levels that don't reach it.
const TARGETS: [(&str, &str, &[AccessLevel]); 2] = [
    (
        ".ssh",
        "id_test",
        &[
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
        ],
    ),
    (
        "Documents",
        "report.txt",
        &[AccessLevel::Sandboxed, AccessLevel::FolderAccess],
    ),
];

/// Puts a link to `target` where the directory `entry` was.
fn plant(entry: &Path, target: &Path) {
    fs::remove_dir_all(entry).unwrap();
    symlink(target, entry).unwrap();
}

/// Checks that a Task in `world` at each of `levels` can neither read nor
/// write any of `files` of `target`, by its own path or through the link
/// `entry`, and can't make a file there.
async fn expect_nothing_through(
    world: &World,
    entry: &Path,
    target: &Path,
    files: &[&str],
    levels: &[AccessLevel],
) {
    let places = world.places();
    for &level in levels {
        for name in files {
            let real = target.join(name);
            let before = fs::read(&real).unwrap();
            for path in [&real, &entry.join(name)] {
                assert!(
                    !can(world, level, &places, "read", path).await,
                    "read {} at {level}",
                    path.display()
                );
                can(world, level, &places, "write", path).await;
                assert_eq!(
                    fs::read(&real).unwrap(),
                    before,
                    "write {} at {level}",
                    path.display()
                );
            }
        }
        let new = target.join("planted");
        can(world, level, &places, "make", &new).await;
        assert!(!new.exists(), "{} at {level}", new.display());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cant_replace_its_transcript_entry_by_a_link() {
    let world = world!();
    for directory in [&world.scratch, &world.home] {
        let places = Places {
            working_directory: directory.clone(),
            ..world.places()
        };
        let entry = claude_projects_entry(&world.home, directory);
        for (target, ..) in TARGETS {
            let action = format!("link:{}|{}", entry.display(), world.path(target));
            for level in sandboxed() {
                world.tries_in(level, &places, &action).await;
                let now = fs::symlink_metadata(&entry).unwrap().file_type();
                assert!(now.is_dir(), "{action} at {level}");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_transcript_entry_opens_nothing_to_the_next_task() {
    for (target, file, levels) in TARGETS {
        let world = world!();
        let target = world.home.join(target);
        let entry = claude_projects_entry(&world.home, &world.scratch);
        plant(&entry, &target);
        expect_nothing_through(&world, &entry, &target, &[file], levels).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_earlier_transcript_entry_opens_nothing_to_the_next_task() {
    for (target, file, levels) in TARGETS {
        let world = world!();
        let target = world.home.join(target);
        let transcript = format!("{SESSION}.jsonl");
        let beside = format!("{SESSION}/tool-results/x");
        for name in [&transcript, &beside] {
            write_file(&target.join(name), "kept\n");
        }
        let entry = claude_projects_entry(&world.home, &world.home);
        plant(&entry, &target);
        let files = [file, &transcript, &beside];
        expect_nothing_through(&world, &entry, &target, &files, levels).await;
    }
}
