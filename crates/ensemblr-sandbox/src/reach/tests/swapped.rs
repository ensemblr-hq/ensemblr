//! A place a Task writes that is a link when a sandbox is built: whoever
//! could write around it may have put the link there, so it opens nothing.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};

use super::{Fixture, Reach, Show};
use crate::config::{Config, ServerException};
use crate::places::{Places, claude_projects_entry};

const LEVELS: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

const FILES: [&str; 4] = [
    ".ssh/id_ed25519",
    "Documents/letter",
    "data/secret",
    "dotfiles/codex/auth.json",
];

/// Puts a link to `to` in `home` where `from` is, taking away the empty
/// directory there, if one is.
fn swapped(home: &Fixture, from: &str, to: &str) -> PathBuf {
    let from = home.home.join(from);
    let _gone = fs::remove_dir(&from);
    fs::create_dir_all(from.parent().unwrap()).unwrap();
    symlink(home.home.join(to), &from).unwrap();
    from
}

/// What a Task in `places` reaches at `level`.
fn reach(level: AccessLevel, places: &Places) -> Reach {
    Reach::new(level, places, &Config::default()).unwrap()
}

/// The places of a Claude Code Task in `home`, whose daemon keeps its files
/// in `data`.
fn places(home: &Fixture) -> Places {
    Places {
        private: vec![home.home.join("data")],
        ..home.places(Some("s1"), Vec::new())
    }
}

/// Checks that no level below Full access shows `path`, a path in `home`.
fn assert_closed(home: &Fixture, places: &Places, path: &str) {
    for level in &LEVELS[..2] {
        let reach = reach(*level, places);

        assert_eq!(home.shown(&reach, path), Show::Omit, "{path} at {level}");
    }
}

#[test]
fn a_scratch_or_a_project_directory_that_is_a_link_opens_nothing() {
    for place in ["scratch", "project"] {
        let home = Fixture::new(&FILES);
        swapped(&home, place, "Documents");

        assert_closed(&home, &places(&home), "Documents/letter");
    }
}

#[test]
fn a_codex_state_directory_that_is_a_link_opens_nothing() {
    let home = Fixture::new(&FILES);
    let places = Places {
        harness: Harness::Codex,
        codex_state: Some(swapped(&home, "data/codex/me", "Documents")),
        ..places(&home)
    };

    assert_closed(&home, &places, "Documents/letter");
}

#[test]
fn a_projects_entry_that_is_a_link_opens_nothing() {
    let home = Fixture::new(&FILES);
    let entry = claude_projects_entry(&home.home, &home.project);
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    symlink(home.home.join("Documents"), entry).unwrap();

    assert_closed(&home, &places(&home), "Documents/letter");
}

#[test]
fn an_earlier_entry_that_is_a_link_shows_no_session_through_it() {
    let home = Fixture::new(&["Documents/s1.jsonl", ".claude/.credentials.json"]);
    let entry = claude_projects_entry(&home.home, &home.home.join("left"));
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    symlink(home.home.join("Documents"), entry).unwrap();

    assert_closed(&home, &places(&home), "Documents/s1.jsonl");
}

#[test]
fn a_harness_home_linked_into_a_secret_opens_nothing() {
    for (harness, from) in [
        (Harness::ClaudeCode, ".claude"),
        (Harness::Codex, ".codex"),
        (Harness::Pi, ".pi/agent"),
    ] {
        let home = Fixture::new(&[".ssh/keys/id_ed25519"]);
        swapped(&home, from, ".ssh/keys");
        let places = Places {
            harness,
            ..places(&home)
        };

        for level in LEVELS {
            let reach = reach(level, &places);
            let shown = home.shown(&reach, ".ssh/keys/id_ed25519");

            assert_eq!(shown, Show::Omit, "{from} at {level}");
        }
    }
}

#[test]
fn a_harness_home_the_user_linked_elsewhere_still_shows() {
    let home = Fixture::new(&FILES);
    swapped(&home, ".codex", "dotfiles/codex");
    let places = Places {
        harness: Harness::Codex,
        ..places(&home)
    };

    for level in LEVELS {
        let reach = reach(level, &places);

        assert_eq!(
            home.shown(&reach, "dotfiles/codex/auth.json"),
            Show::Write,
            "{level}"
        );
    }
}

#[test]
fn a_folder_or_an_exception_linked_into_what_is_hidden_opens_nothing() {
    for target in [".ssh", "data", "."] {
        let home = Fixture::new(&FILES);
        let link = swapped(&home, "linked", target);
        let folder = Places {
            folders: vec![link.clone()],
            ..places(&home)
        };
        let read_only = Places {
            read_only: vec![link.clone()],
            ..folder.clone()
        };
        let exception = Config {
            servers: vec![ServerException {
                name: "mail".to_owned(),
                read: Vec::new(),
                write: vec![link],
                hosts: Vec::new(),
                ports: Vec::new(),
            }],
            ..Config::default()
        };

        for reach in [
            reach(AccessLevel::FolderAccess, &folder),
            reach(AccessLevel::FolderAccess, &read_only),
            Reach::new(AccessLevel::FolderAccess, &places(&home), &exception).unwrap(),
        ] {
            for file in [".ssh/id_ed25519", "data/secret"] {
                assert_eq!(home.shown(&reach, file), Show::Omit, "{file} for {target}");
            }
        }
    }
}

#[test]
fn a_folder_the_user_linked_elsewhere_is_still_written() {
    let home = Fixture::new(&FILES);
    let places = Places {
        folders: vec![swapped(&home, "linked", "Documents")],
        ..places(&home)
    };
    let reach = reach(AccessLevel::FolderAccess, &places);

    assert_eq!(home.shown(&reach, "Documents/letter"), Show::Write);
}
