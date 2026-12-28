//! Links from the home or a Project into a private system directory, such as
//! `/tmp`, that doesn't hold the home directory.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;
use tempfile::TempDir;

use super::{Fixture, Reach, Show};
use crate::config::Config;
use crate::places::Places;

const BELOW_FULL: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

/// A directory in `/tmp` with empty `files` in it, and its path without
/// links.
fn outside(files: &[&str]) -> (TempDir, PathBuf) {
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let real = fs::canonicalize(root.path()).unwrap();
    for file in files {
        let path = real.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    (root, real)
}

/// A home with empty `files` in it, in `/var/tmp`: apart from what
/// [`outside`] makes, on both systems.
fn home(files: &[&str]) -> Fixture {
    Fixture::new_in(Path::new("/var/tmp"), files)
}

/// Links `from` in `home` to `to`.
fn link(home: &Fixture, from: &str, to: &Path) {
    let from = home.home.join(from);
    fs::create_dir_all(from.parent().unwrap()).unwrap();
    symlink(to, from).unwrap();
}

#[test]
fn a_cache_linked_below_a_private_system_directory_is_still_shown() {
    let home = home(&[]);
    let (_deep, deep) = outside(&["npm/entry"]);
    let (_top, top) = outside(&["entry"]);
    link(&home, ".npm", &deep.join("npm"));
    link(&home, ".cache", &top);

    for level in BELOW_FULL {
        let reach = home.reach(level, None);

        for entry in [deep.join("npm/entry"), top.join("entry")] {
            assert_eq!(reach.shown().get(&entry), Show::Cache, "{entry:?} {level}");
        }
    }
}

#[test]
fn a_cache_linked_to_a_whole_private_system_directory_stays_closed() {
    let home = home(&[]);
    let (_other, other) = outside(&["socket"]);
    link(&home, ".npm", Path::new("/tmp"));

    for level in BELOW_FULL {
        let reach = home.reach(level, None);

        assert!(!reach.shows(&other.join("socket")), "{level}");
    }
}

#[test]
fn a_projects_configuration_linked_into_a_private_system_directory_stays_closed() {
    let home = home(&[]);
    let (_other, other) = outside(&["claude/settings.json"]);
    link(&home, "project/.claude", &other.join("claude"));
    let places = home.places(None, Vec::new());
    let places = Places {
        project: Some(home.project.clone()),
        ..places
    };

    for level in BELOW_FULL {
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        assert!(!reach.shows(&other.join("claude/settings.json")), "{level}");
    }
}

#[test]
fn a_cache_linked_into_a_private_system_directory_opens_no_secret_or_harness_home() {
    let home = home(&[]);
    let (_other, other) = outside(&["ssh/id_ed25519", "ssh/cache/key", "codex/auth.json"]);
    link(&home, ".ssh", &other.join("ssh"));
    link(&home, ".npm", &other.join("ssh/cache"));
    link(&home, ".cache", &other.join("ssh"));
    link(&home, ".gradle/caches", &other.join("codex"));
    let places = Places {
        codex_home: Some(other.join("codex")),
        ..home.places(None, Vec::new())
    };

    for level in BELOW_FULL {
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        for secret in ["ssh/id_ed25519", "ssh/cache/key", "codex/auth.json"] {
            assert!(!reach.shows(&other.join(secret)), "{secret} {level}");
        }
    }
}

/// The deeper cache is covered first, while its parent still shows.
#[test]
fn a_cache_linked_below_another_in_a_secret_is_closed_with_it() {
    let home = home(&[]);
    let (_other, other) = outside(&["ssh/cache/deep/key"]);
    link(&home, ".ssh", &other.join("ssh"));
    link(&home, ".cache", &other.join("ssh/cache/deep"));
    link(&home, ".npm", &other.join("ssh/cache"));

    for level in BELOW_FULL {
        let reach = home.reach(level, None);

        assert!(!reach.shows(&other.join("ssh/cache/deep/key")), "{level}");
    }
}

#[test]
fn a_cache_linked_into_a_harness_home_that_is_a_private_system_directory_stays_closed() {
    let home = home(&[]);
    let (_other, other) = outside(&["npm/entry"]);
    link(&home, ".npm", &other.join("npm"));
    let places = Places {
        codex_home: Some(PathBuf::from("/tmp")),
        ..home.places(None, Vec::new())
    };

    for level in BELOW_FULL {
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        assert!(!reach.shows(&other.join("npm/entry")), "{level}");
    }
}
