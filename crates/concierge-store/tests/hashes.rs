//! The hashes of files this Machine has read stay on this Machine (ADR 0074).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::path::{Path, PathBuf};

use common::{store, task_id};
use concierge_event::{BlobHash, Event, TaskEvent};
use concierge_store::{KnownHash, Store};

fn known(path: &str, size: u64, mtime_nanos: i64, content: &str) -> KnownHash {
    KnownHash {
        path: PathBuf::from(path),
        size,
        mtime_nanos,
        hash: BlobHash::of(content.as_bytes()),
    }
}

fn paths(store: &Store, directory: &str) -> Vec<String> {
    store
        .reader()
        .unwrap()
        .known_hashes_under(Path::new(directory))
        .unwrap()
        .into_iter()
        .map(|known| known.path.to_str().unwrap().to_owned())
        .collect()
}

#[test]
fn remembered_hashes_are_read_back_under_their_directory() {
    let (_directory, mut store, _) = store();
    let a = known("/scratch/1/a.md", 3, 1_700_000_000_123_456_789, "a");
    let b = known("/scratch/1/sub/b.md", 5, -42, "b");
    store
        .remember_hashes(&[b.clone(), a.clone(), known("/scratch/2/c.md", 1, 1, "c")])
        .unwrap();

    let found = store
        .reader()
        .unwrap()
        .known_hashes_under(Path::new("/scratch/1"))
        .unwrap();

    assert_eq!(found, [a, b]);
}

#[test]
fn remembering_a_file_again_replaces_what_was_known_of_it() {
    let (_directory, mut store, _) = store();
    store
        .remember_hashes(&[known("/scratch/1/a.md", 3, 10, "old")])
        .unwrap();
    let newer = known("/scratch/1/a.md", 4, 20, "new");
    store.remember_hashes(std::slice::from_ref(&newer)).unwrap();

    let found = store
        .reader()
        .unwrap()
        .known_hashes_under(Path::new("/scratch/1"))
        .unwrap();

    assert_eq!(found, [newer]);
}

#[test]
fn a_directory_is_not_a_prefix_of_its_neighbours() {
    let (_directory, mut store, _) = store();
    store
        .remember_hashes(&[
            known("/scratch/1/a.md", 1, 1, "a"),
            known("/scratch/10/b.md", 1, 1, "b"),
            known("/scratch/1.bak/c.md", 1, 1, "c"),
            known("/scratch/1", 1, 1, "d"),
        ])
        .unwrap();

    assert_eq!(
        paths(&store, "/scratch/1"),
        ["/scratch/1", "/scratch/1/a.md"]
    );
    assert_eq!(paths(&store, "/scratch/1/"), paths(&store, "/scratch/1"));
    assert_eq!(paths(&store, "/scratch/10"), ["/scratch/10/b.md"]);
    assert_eq!(paths(&store, "/nowhere"), Vec::<String>::new());
}

#[test]
fn the_root_has_everything_under_it() {
    let (_directory, mut store, _) = store();
    store
        .remember_hashes(&[
            known("/a.md", 1, 1, "a"),
            known("/scratch/1/b.md", 1, 1, "b"),
        ])
        .unwrap();

    assert_eq!(paths(&store, "/"), ["/a.md", "/scratch/1/b.md"]);
}

#[test]
fn forgetting_a_directory_forgets_what_is_under_it_and_nothing_else() {
    let (_directory, mut store, _) = store();
    store
        .remember_hashes(&[
            known("/scratch/1/a.md", 1, 1, "a"),
            known("/scratch/1/sub/b.md", 1, 1, "b"),
            known("/scratch/10/c.md", 1, 1, "c"),
            known("/scratch/2/d.md", 1, 1, "d"),
        ])
        .unwrap();

    store.forget_hashes_under(Path::new("/scratch/1")).unwrap();

    assert_eq!(paths(&store, "/"), ["/scratch/10/c.md", "/scratch/2/d.md"]);
}

#[test]
fn the_cache_outlives_a_rebuild_of_the_projections_and_a_reopened_store() {
    let (directory, mut store, clock) = store();
    store
        .remember_hashes(&[known("/scratch/1/a.md", 1, 1, "a")])
        .unwrap();
    store
        .append(Event::Task(TaskEvent::Archived { task: task_id(1) }))
        .unwrap();

    store.rebuild_projections().unwrap();
    drop(store);
    let reopened = Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();

    assert_eq!(paths(&reopened, "/scratch"), ["/scratch/1/a.md"]);
}
