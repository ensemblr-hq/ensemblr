//! What a Task reaches of a read-only Folder, at every level (ADR 0092).

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use concierge_core::AccessLevel;

use super::Fixture;
use crate::config::Config;
use crate::network::NetworkPolicy;
use crate::places::Places;
use crate::reach::{Reach, Root, RootKind, Show};
use crate::rules::claude_settings;

impl Fixture {
    /// What a Task at `level` reaches with `folders`, of which `read_only`.
    fn read_only_reach(
        &self,
        level: AccessLevel,
        folders: Vec<PathBuf>,
        read_only: Vec<PathBuf>,
    ) -> Option<Reach> {
        Reach::new(
            level,
            &self.read_only_places(folders, read_only),
            &Config::default(),
        )
    }

    fn read_only_places(&self, folders: Vec<PathBuf>, read_only: Vec<PathBuf>) -> Places {
        Places {
            read_only,
            ..self.places(None, folders)
        }
    }
}

const FILES: [&str; 4] = [
    "Photos/Album/pic.txt",
    "Photos/other.txt",
    "folder/ref/notes.txt",
    ".ssh/id_test",
];

#[test]
fn a_read_only_folder_is_shown_read_only_wherever_folders_are_reached() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        let reach = home
            .read_only_reach(level, vec![album.clone()], vec![album.clone()])
            .unwrap();

        assert_eq!(home.shown(&reach, "Photos/Album"), Show::Read, "{level}");
        assert_eq!(home.shown(&reach, "Photos/Album/pic.txt"), Show::Read);
        assert!(!reach.editable().get(&album.join("pic.txt")), "{level}");
        assert!(
            reach
                .protected()
                .iter()
                .all(|path| !path.starts_with(&album))
        );
    }
}

#[test]
fn inside_the_writable_home_directory_the_read_only_folder_wins_and_the_rest_stays_whole() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    let reach = home
        .read_only_reach(
            AccessLevel::HomeAccess,
            vec![album.clone()],
            vec![album.clone()],
        )
        .unwrap();

    assert_eq!(home.shown(&reach, "Photos/Album"), Show::Read);
    assert_eq!(home.shown(&reach, "Photos/other.txt"), Show::Write);
    assert!(reach.editable().get(&home.home.join("Photos/other.txt")));
    // Bound over the writable directory it's in, which isn't split.
    assert_eq!(reach.read_only(), [album]);
}

#[test]
fn inside_a_writable_folder_the_read_only_folder_wins() {
    let home = Fixture::new(&FILES);
    let inner = home.folder.join("ref");
    let reach = home
        .read_only_reach(
            AccessLevel::FolderAccess,
            vec![home.folder.clone(), inner.clone()],
            vec![inner.clone()],
        )
        .unwrap();

    assert_eq!(home.shown(&reach, "folder/ref/notes.txt"), Show::Read);
    assert!(!reach.editable().get(&inner.join("notes.txt")));
    assert_eq!(home.shown(&reach, "folder"), Show::Write);
    assert!(reach.editable().get(&home.folder.join("new.txt")));
    assert_eq!(reach.read_only(), [inner]);
}

#[test]
fn a_writable_folder_inside_a_read_only_one_stays_writable() {
    let home = Fixture::new(&FILES);
    let inner = home.folder.join("ref");
    let reach = home
        .read_only_reach(
            AccessLevel::FolderAccess,
            vec![home.folder.clone(), inner.clone()],
            vec![home.folder.clone()],
        )
        .unwrap();

    assert_eq!(home.shown(&reach, "folder"), Show::Read);
    assert!(!reach.editable().get(&home.folder.join("new.txt")));
    assert_eq!(home.shown(&reach, "folder/ref"), Show::Write);
    assert!(reach.editable().get(&inner.join("notes.txt")));
    // The Folder inside has a rule of its own, so the walk shows it.
    assert_eq!(reach.read_only(), &[] as &[PathBuf]);
}

#[test]
fn a_read_only_folder_through_a_link_is_read_only_where_the_link_leads() {
    let home = Fixture::new(&FILES);
    let link = home.home.join("album-link");
    symlink(home.home.join("Photos/Album"), &link).unwrap();
    let reach = home
        .read_only_reach(AccessLevel::HomeAccess, vec![link.clone()], vec![link])
        .unwrap();

    assert_eq!(home.shown(&reach, "Photos/Album"), Show::Read);
    assert!(
        !reach
            .editable()
            .get(&home.home.join("Photos/Album/pic.txt"))
    );
}

#[test]
fn sandboxed_shows_no_folder_and_a_path_that_isnt_a_folder_adds_nothing() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    let sandboxed = home
        .read_only_reach(
            AccessLevel::Sandboxed,
            vec![album.clone()],
            vec![album.clone()],
        )
        .unwrap();
    let stray = home
        .read_only_reach(AccessLevel::FolderAccess, Vec::new(), vec![album])
        .unwrap();

    assert_eq!(home.shown(&sandboxed, "Photos/Album"), Show::Omit);
    assert_eq!(home.shown(&stray, "Photos/Album"), Show::Omit);
}

#[test]
fn full_access_has_no_sandbox_without_a_read_only_folder_that_exists() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    let missing = home.home.join("Photos/Gone");

    assert!(
        home.read_only_reach(AccessLevel::FullAccess, vec![album], Vec::new())
            .is_none()
    );
    assert!(
        home.read_only_reach(
            AccessLevel::FullAccess,
            vec![missing.clone()],
            vec![missing]
        )
        .is_none()
    );
}

#[test]
fn full_access_with_a_read_only_folder_keeps_everything_else_as_it_is() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    let reach = home
        .read_only_reach(
            AccessLevel::FullAccess,
            vec![album.clone()],
            vec![album.clone()],
        )
        .unwrap()
        .with_connectors(vec![("mail.example".parse().unwrap(), 993)], vec![8080]);

    assert_eq!(reach.level(), AccessLevel::FullAccess);
    assert_eq!(reach.network(), &NetworkPolicy::Open);
    assert_eq!(reach.ports(), &[] as &[u16]);
    assert_eq!(reach.connector_hosts().len(), 0);
    assert!(reach.protected().is_empty() && reach.exceptions().is_empty());
    assert_eq!(home.shown(&reach, ".ssh/id_test"), Show::Write);
    assert!(reach.editable().get(&home.home.join(".ssh/id_test")));
    assert_eq!(home.shown(&reach, "Photos/Album/pic.txt"), Show::Read);
    assert!(!reach.editable().get(&album.join("pic.txt")));
    assert_eq!(reach.read_only(), [album]);
}

/// Whether one of `deny` keeps `tool` from `path`: a rule on it or on a
/// directory above it.
fn covers(deny: &[&str], tool: &str, path: &std::path::Path) -> bool {
    path.ancestors()
        .any(|directory| deny.contains(&format!("{tool}(/{}/**)", directory.display()).as_str()))
}

#[test]
fn claude_code_may_read_a_read_only_folder_but_never_edit_it() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    for level in [
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let reach = home
            .read_only_reach(level, vec![album.clone()], vec![album.clone()])
            .unwrap();

        let settings = claude_settings(&reach);
        let deny: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|rule| rule.as_str())
            .collect();

        assert!(covers(&deny, "Edit", &album), "{level}: {deny:?}");
        assert!(!covers(&deny, "Read", &album), "{level}: {deny:?}");
        if level != AccessLevel::FolderAccess {
            // The Folder alone, not the directory around it.
            let edit = format!("Edit(/{}/**)", album.display());
            assert!(deny.contains(&edit.as_str()), "{level}: {deny:?}");
            assert!(!covers(&deny, "Edit", &home.home.join("Photos")), "{level}");
        }
        if level == AccessLevel::FullAccess {
            // Nothing else is kept from Full access.
            assert_eq!(deny, [format!("Edit(/{}/**)", album.display())]);
        }
    }
}

#[test]
fn read_only_folders_are_still_roots_and_listed() {
    let home = Fixture::new(&FILES);
    let album = home.home.join("Photos/Album");
    let places = home.read_only_places(vec![album.clone()], vec![album.clone()]);

    for level in [AccessLevel::FolderAccess, AccessLevel::FullAccess] {
        assert!(
            Reach::roots(level, &places).contains(&Root {
                kind: RootKind::Folder,
                path: album.clone(),
            }),
            "{level}"
        );
        let listing = Reach::for_listing(level, &places, &Config::default());
        assert!(listing.shows(&album.join("pic.txt")), "{level}");
    }
}
