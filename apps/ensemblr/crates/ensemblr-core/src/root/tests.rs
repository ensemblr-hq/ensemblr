use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{ManagedDir, RootListing, RootProblem, RootSource, RootVerdict, places, verdict};
use crate::paths::{Env, Isolation, Platform};
use crate::product::Channel;

const HOME: &str = "/home/u";

/// An empty, writable folder at `path`.
fn empty(path: &str) -> RootListing {
    RootListing {
        path: PathBuf::from(path),
        exists: true,
        is_dir: true,
        writable: true,
        entries: Vec::new(),
        nonempty: Vec::new(),
    }
}

fn judged(listing: &RootListing) -> RootVerdict {
    verdict(listing, Path::new(HOME), &Isolation::Installed)
}

/// Judges a listing under the scratch policy.
fn judged_in_a_scratch_run(listing: &RootListing) -> RootVerdict {
    verdict(
        listing,
        Path::new(HOME),
        &Isolation::scratch(&Env::default()),
    )
}

fn refused(problem: RootProblem) -> RootVerdict {
    RootVerdict::Refused { problem }
}

#[test]
fn an_empty_or_missing_folder_can_be_the_root() {
    let missing = RootListing {
        exists: false,
        is_dir: false,
        ..empty("/home/u/Work/root")
    };

    assert_eq!(judged(&empty("/home/u/Work/root")), RootVerdict::Usable);
    assert_eq!(judged(&missing), RootVerdict::Usable);
}

#[test]
fn concierges_places_are_never_a_root() {
    for path in [
        "/home/u/.config/concierge",
        "/home/u/.local/share/concierge",
        "/home/u/Library/Application Support/Concierge/x",
        "/home/u/Work/../.config/Concierge",
    ] {
        for judged in [judged, judged_in_a_scratch_run] {
            assert_eq!(
                judged(&empty(path)),
                refused(RootProblem::Forbidden),
                "{path}"
            );
        }
    }
}

#[test]
fn the_installed_apps_root_is_usable_to_it_and_forbidden_to_a_scratch_run() {
    for path in [
        "/home/u/Ensemblr",
        "/home/u/Ensemblr/repos",
        "/home/u/ensemblr",
        "/home/u/.config/ensemblr",
        "/home/u/Work/../Ensemblr",
    ] {
        assert_eq!(judged(&empty(path)), RootVerdict::Usable, "{path}");
        assert_eq!(
            judged_in_a_scratch_run(&empty(path)),
            refused(RootProblem::Forbidden),
            "{path}"
        );
    }
    assert_eq!(
        judged_in_a_scratch_run(&empty("/home/u/Ensemblr-old")),
        RootVerdict::Usable
    );
}

#[test]
fn each_problem_refuses_in_its_order() {
    let file = RootListing {
        is_dir: false,
        ..empty("/home/u/notes.txt")
    };
    let locked = RootListing {
        writable: false,
        ..empty("/srv/root")
    };
    let crowded = RootListing {
        entries: ["repos", ".DS_Store", "photos", "taxes.pdf"]
            .map(str::to_owned)
            .to_vec(),
        ..empty("/home/u/Documents")
    };

    assert_eq!(judged(&empty("Work/root")), refused(RootProblem::Relative));
    assert_eq!(judged(&file), refused(RootProblem::NotADirectory));
    assert_eq!(judged(&locked), refused(RootProblem::NotWritable));
    assert_eq!(
        judged(&crowded),
        refused(RootProblem::UnmanagedContent { entries: 2 })
    );
}

#[test]
fn a_root_used_before_is_usable_and_says_what_it_holds() {
    let used = RootListing {
        entries: ["repos", "workspaces", "worktrees", "archived-contexts"]
            .map(str::to_owned)
            .to_vec(),
        nonempty: vec![
            ManagedDir::Worktrees,
            ManagedDir::Workspaces,
            ManagedDir::Repos,
        ],
        ..empty("/home/u/Old-root")
    };

    assert_eq!(
        judged(&used),
        RootVerdict::Shared {
            dirs: vec![
                ManagedDir::Repos,
                ManagedDir::Workspaces,
                ManagedDir::Worktrees
            ]
        }
    );
}

fn env(root: Option<&str>, dirs: Option<&str>) -> Env {
    Env {
        home: Some(OsString::from(HOME)),
        xdg_runtime_dir: Some(OsString::from("/run/user/1000")),
        root: root.map(OsString::from),
        dirs: dirs.map(OsString::from),
        ..Env::default()
    }
}

#[test]
fn the_environment_beats_the_stored_root_which_beats_the_default() {
    let stored = Path::new("/home/u/Work/root");
    let root_of = |env: &Env, stored| {
        let (places, source) = places(env, Platform::Linux, Channel::Release, stored).unwrap();
        (places.root, source)
    };

    assert_eq!(
        root_of(&env(None, None), None),
        (PathBuf::from("/home/u/Ensemblr"), RootSource::Default)
    );
    assert_eq!(
        root_of(&env(None, None), Some(stored)),
        (stored.to_owned(), RootSource::Stored)
    );
    assert_eq!(
        root_of(&env(Some("/srv/root"), None), Some(stored)),
        (PathBuf::from("/srv/root"), RootSource::Environment)
    );
    assert_eq!(
        root_of(&env(None, Some("/tmp/t")), Some(stored)),
        (PathBuf::from("/tmp/t/root"), RootSource::Environment)
    );
    assert_eq!(
        root_of(&env(Some(""), None), Some(stored)).1,
        RootSource::Stored,
        "an empty variable is unset"
    );
}
