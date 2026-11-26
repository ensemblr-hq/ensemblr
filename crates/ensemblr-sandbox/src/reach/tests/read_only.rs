//! What a Task reaches of a read-only Folder, at every level (ADR 0093).

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};

use super::Fixture;
use crate::config::{Config, ServerException};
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
    // Built apart from what's around it all the same.
    assert_eq!(reach.read_only(), std::slice::from_ref(&home.folder));
}

#[test]
fn every_read_only_folder_that_was_writable_is_noted_in_path_order_whatever_order_it_came_in() {
    let home = Fixture::new(&FILES);
    let inner = home.folder.join("ref");
    let reach = home
        .read_only_reach(
            AccessLevel::FolderAccess,
            vec![home.folder.clone(), inner.clone()],
            vec![inner.clone(), home.folder.clone()],
        )
        .unwrap();

    assert_eq!(reach.read_only(), [home.folder.clone(), inner]);
}

#[test]
fn an_mcp_servers_exception_inside_a_read_only_folder_only_reads_there() {
    let home = Fixture::new(&FILES);
    let inner = home.folder.join("ref");
    let config = Config {
        allow: Vec::new(),
        servers: vec![ServerException {
            name: "notes".to_owned(),
            read: Vec::new(),
            write: vec![inner.clone(), home.home.join("Photos")],
            hosts: Vec::new(),
            ports: Vec::new(),
        }],
    };
    let places = home.read_only_places(vec![home.folder.clone()], vec![home.folder.clone()]);
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &config).unwrap();

    assert_eq!(home.shown(&reach, "folder/ref/notes.txt"), Show::Read);
    assert!(!reach.editable().get(&inner.join("notes.txt")));
    // One outside it still writes.
    assert_eq!(home.shown(&reach, "Photos/other.txt"), Show::Write);
}

#[test]
fn an_mcp_servers_exception_at_or_in_a_writable_folder_inside_a_read_only_one_keeps_it_writable() {
    let home = Fixture::new(&FILES);
    let config = Config {
        allow: Vec::new(),
        servers: vec![ServerException {
            name: "notes".to_owned(),
            read: Vec::new(),
            write: vec![
                home.folder.clone(),
                home.folder.join("ref"),
                home.home.join("scratch"),
                home.home.join("Photos"),
            ],
            hosts: Vec::new(),
            ports: Vec::new(),
        }],
    };
    let places = home.read_only_places(
        vec![home.home.clone(), home.folder.clone()],
        vec![home.home.clone()],
    );
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &config).unwrap();

    for writable in ["folder", "folder/ref/notes.txt", "scratch"] {
        assert_eq!(home.shown(&reach, writable), Show::Write, "{writable}");
    }
    // One that is nothing kept writable only reads, as the home directory.
    assert_eq!(home.shown(&reach, "Photos/other.txt"), Show::Read);
}

#[test]
fn full_access_keeps_what_the_task_writes_writable_inside_a_read_only_home_directory() {
    let home = Fixture::new(&[".claude/settings.json", ".claude.json", "notes.txt"]);
    let inner = home.folder.join("ref");
    std::fs::create_dir_all(&inner).unwrap();
    let reach = home
        .read_only_reach(
            AccessLevel::FullAccess,
            vec![home.home.clone(), home.folder.clone(), inner.clone()],
            vec![home.home.clone(), inner.clone()],
        )
        .unwrap();

    for writable in [".claude", ".claude.json", "scratch", "project", "folder"] {
        assert_eq!(home.shown(&reach, writable), Show::Write, "{writable}");
        assert!(
            reach.editable().get(&home.home.join(writable)),
            "{writable}"
        );
    }
    for read_only in ["notes.txt", "folder/ref"] {
        assert_eq!(home.shown(&reach, read_only), Show::Read, "{read_only}");
        assert!(
            !reach.editable().get(&home.home.join(read_only)),
            "{read_only}"
        );
    }
    assert_eq!(reach.read_only(), [home.home.clone(), inner]);
}

#[test]
fn full_access_keeps_codexs_and_pis_homes_writable_inside_a_read_only_home_directory() {
    let home = Fixture::new(&[".codex/config.toml", ".pi/agent/settings.json", "notes.txt"]);
    for harness in [Harness::Codex, Harness::Pi] {
        let places = Places {
            harness,
            ..home.read_only_places(vec![home.home.clone()], vec![home.home.clone()])
        };
        let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();

        let state = if harness == Harness::Codex {
            ".codex"
        } else {
            ".pi/agent"
        };
        assert_eq!(home.shown(&reach, state), Show::Write, "{harness}");
        assert_eq!(home.shown(&reach, "notes.txt"), Show::Read, "{harness}");
        // Not another harness's.
        assert_eq!(home.shown(&reach, ".claude"), Show::Read, "{harness}");
    }
}

#[test]
fn a_read_only_folder_that_is_the_harnesss_state_stays_read_only_at_full_access() {
    let home = Fixture::new(&[".claude/settings.json"]);
    let claude = home.home.join(".claude");
    let reach = home
        .read_only_reach(AccessLevel::FullAccess, vec![claude.clone()], vec![claude])
        .unwrap();

    assert_eq!(home.shown(&reach, ".claude/settings.json"), Show::Read);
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
fn a_read_only_path_that_isnt_a_folder_takes_writes_away_where_the_task_has_them() {
    let home = Fixture::new(&FILES);
    let root = home.home.join("Photos/Album");
    for level in [AccessLevel::HomeAccess, AccessLevel::FullAccess] {
        let reach = home
            .read_only_reach(level, Vec::new(), vec![root.clone()])
            .unwrap();

        assert_eq!(home.shown(&reach, "Photos/Album"), Show::Read, "{level}");
        assert_eq!(
            home.shown(&reach, "Photos/other.txt"),
            Show::Write,
            "{level}"
        );
        assert!(!reach.editable().get(&root.join("pic.txt")), "{level}");
        let settings = claude_settings(&reach);
        let deny: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|rule| rule.as_str())
            .collect();
        assert!(covers(&deny, "Edit", &root), "{level}: {deny:?}");
        assert!(!covers(&deny, "Read", &root), "{level}: {deny:?}");
    }
    // Inside a writable Folder it is read-only too.
    let photos = home.home.join("Photos");
    let reach = home
        .read_only_reach(AccessLevel::FolderAccess, vec![photos], vec![root.clone()])
        .unwrap();
    assert_eq!(home.shown(&reach, "Photos/Album"), Show::Read);
    assert_eq!(home.shown(&reach, "Photos/other.txt"), Show::Write);
}

#[test]
fn an_ensemblr_root_beats_writable_folder_descendants_at_every_level() {
    let home = Fixture::new(&["Ensemblr/workspaces/repo/file.txt"]);
    let root = home.home.join("Ensemblr");
    let folder = root.join("workspaces/repo");
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let places = Places {
            mandatory_read_only: vec![root.clone()],
            ..home.read_only_places(vec![folder.clone()], Vec::new())
        };
        let config = Config {
            servers: vec![ServerException {
                name: "repo".to_owned(),
                read: Vec::new(),
                write: vec![folder.clone()],
                hosts: Vec::new(),
                ports: Vec::new(),
            }],
            ..Config::default()
        };
        let reach = Reach::new(level, &places, &config).unwrap();
        assert_ne!(
            reach.shown().get(&folder.join("file.txt")),
            Show::Write,
            "{level}"
        );
        assert!(!reach.editable().get(&folder.join("file.txt")), "{level}");
        let settings = claude_settings(&reach);
        let deny: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|rule| rule.as_str())
            .collect();
        assert!(covers(&deny, "Edit", &folder), "{level}: {deny:?}");
    }
}

#[test]
fn an_ensemblr_root_attached_as_a_folder_still_beats_writable_child_folders() {
    let home = Fixture::new(&["Ensemblr/workspaces/repo/file.txt"]);
    let root = home.home.join("Ensemblr");
    let folder = root.join("workspaces/repo");
    for level in [
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let places = Places {
            mandatory_read_only: vec![root.clone()],
            ..home.read_only_places(vec![root.clone(), folder.clone()], Vec::new())
        };
        let reach = Reach::new(level, &places, &Config::default()).unwrap();
        assert_eq!(reach.shown().get(&folder), Show::Read, "{level}");
        assert!(!reach.editable().get(&folder.join("file.txt")), "{level}");
        let settings = claude_settings(&reach);
        let deny: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|rule| rule.as_str())
            .collect();
        assert!(covers(&deny, "Edit", &folder), "{level}: {deny:?}");
        #[cfg(target_os = "linux")]
        assert!(
            crate::linux::mounts(&reach, false).iter().all(
                |mount| !matches!(mount, crate::linux::Mount::Bind { path, writable: true }
                if path.starts_with(&folder))
            ),
            "{level}"
        );
        #[cfg(target_os = "macos")]
        {
            let profile = if level == AccessLevel::FullAccess {
                crate::macos::full_profile(&reach).unwrap()
            } else {
                crate::macos::profile(
                    &reach,
                    &home.home.join("session"),
                    4000,
                    &home.home.join("init"),
                )
                .unwrap()
            };
            assert!(
                profile.contains(&format!(
                    "(deny file-write* (subpath \"{}\"))",
                    folder.display()
                )),
                "{level}: {profile}"
            );
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn bubblewrap_binds_nothing_writable_between_an_ensemblr_root_and_its_writable_folder() {
    let home = Fixture::new(&["Ensemblr/workspaces/repo/file.txt"]);
    let root = home.home.join("Ensemblr");
    let folder = root.join("workspaces/repo");
    for level in [
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let places = Places {
            mandatory_read_only: vec![root.clone()],
            ..home.read_only_places(vec![root.clone(), folder.clone()], Vec::new())
        };
        let reach = Reach::new(level, &places, &Config::default()).unwrap();
        let mounts = crate::linux::mounts(&reach, false);
        assert!(
            mounts.iter().all(
                |mount| !matches!(mount, crate::linux::Mount::Bind { path, writable: true }
                if path != &root && path.starts_with(&root))
            ),
            "{level}: {mounts:?}"
        );
    }
}

#[test]
fn a_mandatory_root_inside_writable_scratch_is_read_only_at_every_level() {
    let home = Fixture::new(&["scratch/Ensemblr/workspaces/repo/file.txt"]);
    let root = home.home.join("scratch/Ensemblr");
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let places = Places {
            mandatory_read_only: vec![root.clone()],
            ..home.read_only_places(Vec::new(), Vec::new())
        };
        let reach = Reach::new(level, &places, &Config::default()).unwrap();
        assert_eq!(
            reach.shown().get(&root.join("workspaces/repo/file.txt")),
            Show::Read,
            "{level}"
        );
        assert!(
            !reach.editable().get(&root.join("workspaces/repo/file.txt")),
            "{level}"
        );
        assert_eq!(home.shown(&reach, "scratch"), Show::Write, "{level}");
        assert!(reach.required_read_only.is_none(), "{level}");
        let settings = claude_settings(&reach);
        let deny: Vec<&str> = settings["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|rule| rule.as_str())
            .collect();
        assert!(covers(&deny, "Edit", &root), "{level}: {deny:?}");
    }
}

#[test]
fn an_ensemblr_root_reached_through_a_link_keeps_its_write_restriction() {
    let home = Fixture::new(&["Ensemblr/workspaces/repo/file.txt"]);
    let root = home.home.join("Ensemblr");
    let alias = home.home.join("alias");
    symlink(&root, &alias).unwrap();
    let folder = root.join("workspaces/repo");
    for level in [
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let places = Places {
            mandatory_read_only: vec![alias.clone()],
            ..home.read_only_places(
                vec![alias.join("workspaces/repo"), home.folder.clone()],
                Vec::new(),
            )
        };
        let reach = Reach::new(level, &places, &Config::default()).unwrap();
        assert_eq!(
            reach.shown().get(&folder.join("file.txt")),
            Show::Read,
            "{level}"
        );
        assert!(!reach.editable().get(&folder.join("file.txt")), "{level}");
        assert_eq!(reach.shown().get(&home.folder), Show::Write, "{level}");
        assert!(reach.editable().get(&home.folder), "{level}");
    }
}

#[test]
fn mandatory_read_only_overrides_scratch_project_memory_and_harness_state() {
    let home = Fixture::new(&[
        ".claude/settings.json",
        ".codex/config.toml",
        ".pi/agent/settings.json",
        "memory/MEMORY.md",
        "codex-state/state.sqlite",
    ]);
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        let places = Places {
            harness,
            mandatory_read_only: vec![home.home.clone()],
            memory: Some(home.home.join("memory")),
            codex_state: Some(home.home.join("codex-state")),
            ..home.read_only_places(Vec::new(), Vec::new())
        };
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
            AccessLevel::FullAccess,
        ] {
            let reach = Reach::new(level, &places, &Config::default()).unwrap();
            for path in [
                ".claude",
                ".codex",
                ".pi/agent",
                "scratch",
                "project",
                "memory",
                "codex-state",
            ] {
                let path = home.home.join(path);
                assert_ne!(
                    reach.shown().get(&path),
                    Show::Write,
                    "{harness}: {level}: {}",
                    path.display()
                );
                assert!(
                    !reach.editable().get(&path),
                    "{harness}: {level}: {}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn missing_required_state_under_a_mandatory_root_also_blocks_launch() {
    let home = Fixture::new(&["Ensemblr/marker"]);
    let alias = home.home.join("alias");
    symlink(home.home.join("Ensemblr"), &alias).unwrap();
    let places = Places {
        mandatory_read_only: vec![home.home.join("Ensemblr")],
        memory: Some(alias.join("new/memory")),
        ..home.read_only_places(Vec::new(), Vec::new())
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();
    assert_eq!(
        reach.required_read_only,
        Some(home.home.join("Ensemblr/new/memory"))
    );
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
