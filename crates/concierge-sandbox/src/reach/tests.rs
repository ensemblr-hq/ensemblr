//! What each Access level reaches, checked against a real file system.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use concierge_core::{AccessLevel, Grant, Grants};
use tempfile::TempDir;

use super::{BROWSER_CONTROL_HOSTS, Reach, Root, RootKind, Show};
use crate::config::{Config, ServerException};
use crate::lists::ATTACHMENTS;
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::{Places, claude_projects_entry};

struct Fixture {
    _root: TempDir,
    home: PathBuf,
    project: PathBuf,
    folder: PathBuf,
}

impl Fixture {
    fn new(files: &[&str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(root.path()).unwrap().join("home");
        for file in files {
            let path = home.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        for directory in ["project", "folder", "scratch"] {
            fs::create_dir_all(home.join(directory)).unwrap();
        }
        Self {
            project: home.join("project"),
            folder: home.join("folder"),
            home,
            _root: root,
        }
    }

    fn reach(&self, level: AccessLevel, session: Option<&str>) -> Reach {
        self.build(level, session, vec![self.folder.clone()])
    }

    fn reach_with(&self, level: AccessLevel, folders: Vec<PathBuf>) -> Reach {
        self.build(level, None, folders)
    }

    fn build(&self, level: AccessLevel, session: Option<&str>, folders: Vec<PathBuf>) -> Reach {
        Reach::new(level, &self.places(session, folders), &Config::default()).unwrap()
    }

    fn places(&self, session: Option<&str>, folders: Vec<PathBuf>) -> Places {
        Places {
            home: self.home.clone(),
            scratch: self.home.join("scratch"),
            project: Some(self.project.clone()),
            folders,
            private: Vec::new(),
            programs: Vec::new(),
            working_directory: self.project.clone(),
            session: session.map(str::to_owned),
            earlier: vec![self.home.join("left")],
        }
    }

    fn shown(&self, reach: &Reach, relative: &str) -> Show {
        reach.shown().get(&self.home.join(relative))
    }
}

#[test]
fn of_nix_only_the_store_and_the_profiles_are_shown() {
    let home = Fixture::new(&[]);
    let reach = home.reach(AccessLevel::HomeAccess, None);

    assert_eq!(reach.shown().get(Path::new("/nix/store/x")), Show::Read);
    let socket = Path::new("/nix/var/nix/daemon-socket/socket");
    assert_eq!(reach.shown().get(socket), Show::Omit);
}

#[test]
fn claude_code_keeps_its_configuration_and_gets_fresh_records() {
    let home = Fixture::new(&[
        ".claude/settings.json",
        ".claude/history.jsonl",
        ".claude/shell-snapshots/a.sh",
        ".claude/.credentials.json",
        ".claude/plugin-state/x",
    ]);
    let reach = home.reach(AccessLevel::Sandboxed, None);

    let cases = [
        (".claude/settings.json", Show::Read),
        (".claude/history.jsonl", Show::Omit),
        (".claude/shell-snapshots", Show::Empty),
        (".claude/shell-snapshots/a.sh", Show::Omit),
        (".claude/.credentials.json", Show::Write),
        (".claude/plugin-state/x", Show::Write),
        // Missing, so made in the sandbox's own tmpfs.
        (".claude/hooks", Show::Omit),
        (".claude/todos", Show::Omit),
    ];
    for (path, show) in cases {
        assert_eq!(home.shown(&reach, path), show, "{path}");
    }
}

#[test]
fn only_the_working_directorys_entry_and_the_tasks_session_are_writable() {
    let session = "s-1";
    let home = Fixture::new(&[]);
    let entry = |directory: &Path| claude_projects_entry(&home.home, directory);
    let earlier = entry(&home.home);
    let left = entry(&home.home.join("left"));
    for path in [
        entry(&home.project).join("memory/MEMORY.md"),
        earlier.join(format!("{session}.jsonl")),
        earlier.join(format!("{session}/agent.jsonl")),
        earlier.join("someone-else.jsonl"),
        left.join(format!("{session}.jsonl")),
        left.join("memory/MEMORY.md"),
    ] {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    let reach = home.reach(AccessLevel::FolderAccess, Some(session));
    let show = |path: PathBuf| reach.shown().get(&path);

    assert_eq!(show(entry(&home.project)), Show::Write);
    assert_eq!(show(earlier.join(format!("{session}.jsonl"))), Show::Write);
    assert_eq!(show(earlier.join(session)), Show::Write);
    assert_eq!(show(earlier.join("someone-else.jsonl")), Show::Omit);
    // A Project the Task left keeps only its transcript in reach.
    assert_eq!(show(left.join(format!("{session}.jsonl"))), Show::Write);
    assert_eq!(show(left.join("memory/MEMORY.md")), Show::Omit);

    let unsafe_session = home.reach(AccessLevel::FolderAccess, Some("../x"));
    assert_eq!(
        unsafe_session
            .shown()
            .get(&earlier.join(format!("{session}.jsonl"))),
        Show::Omit
    );
}

#[test]
fn a_link_where_the_tasks_session_would_be_is_left_out() {
    let session = "s-1";
    let home = Fixture::new(&[".bashrc", ".ssh/id_ed25519"]);
    let left = claude_projects_entry(&home.home, &home.home.join("left"));
    fs::create_dir_all(&left).unwrap();
    // Planted by another Task of the Project this one left.
    symlink(
        home.home.join(".bashrc"),
        left.join(format!("{session}.jsonl")),
    )
    .unwrap();
    symlink(home.home.join(".ssh"), left.join(session)).unwrap();

    let reach = home.reach(AccessLevel::Sandboxed, Some(session));

    assert_eq!(home.shown(&reach, ".bashrc"), Show::Omit);
    assert_eq!(home.shown(&reach, ".ssh/id_ed25519"), Show::Omit);
}

#[test]
fn the_project_directory_cannot_gain_configuration() {
    let home = Fixture::new(&["project/.claude/settings.json", "project/CLAUDE.md"]);
    let reach = home.reach(AccessLevel::Sandboxed, None);

    assert_eq!(home.shown(&reach, "project/CLAUDE.md"), Show::Write);
    assert_eq!(home.shown(&reach, "project/.claude"), Show::Read);
    assert_eq!(home.shown(&reach, "project/.mcp.json"), Show::Omit);
}

#[test]
fn existing_unlinked_folder_configuration_is_protected_without_splitting_the_folder() {
    let home = Fixture::new(&[
        "folder/.git/hooks/pre-commit",
        "folder/.git/HEAD",
        "elsewhere/.envrc",
    ]);
    symlink(
        home.home.join("elsewhere/.envrc"),
        home.folder.join(".envrc"),
    )
    .unwrap();
    let reach = home.reach(AccessLevel::FolderAccess, None);

    assert_eq!(reach.protected(), [home.folder.join(".git/hooks")]);
    assert_eq!(home.shown(&reach, "folder/.git/hooks"), Show::Write);
    assert!(!reach.shown().has(&home.folder.join(".git/hooks")));
    assert!(!reach.editable().get(&home.folder.join(".git/hooks/x")));
    assert!(reach.editable().get(&home.folder.join(".git/HEAD")));

    let sandboxed = home.reach(AccessLevel::Sandboxed, None);
    assert!(sandboxed.protected().is_empty(), "the Folder isn't shown");
}

#[test]
fn missing_startup_entries_cannot_be_made_at_home_access() {
    let home = Fixture::new(&[".config/app.conf", ".bashrc"]);
    let reach = home.reach(AccessLevel::HomeAccess, None);

    assert_eq!(home.shown(&reach, ".bashrc"), Show::Read);
    assert_eq!(home.shown(&reach, ".config/systemd"), Show::Omit);
    assert_eq!(
        home.shown(&reach, ".config/systemd/user/x.service"),
        Show::Omit
    );
    assert_eq!(home.shown(&reach, ".config/app.conf"), Show::Write);
}

#[test]
fn caches_take_the_sandboxs_writes_in_a_layer_of_its_own_at_every_level() {
    let home = Fixture::new(&[".cargo/registry/src/x/build.rs", ".cache/nix/x"]);
    for level in [AccessLevel::Sandboxed, AccessLevel::HomeAccess] {
        let reach = home.reach(level, None);
        let build = home.home.join(".cargo/registry/src/x/build.rs");

        assert_eq!(reach.shown().get(&build), Show::Cache, "at {level}");
        assert_eq!(home.shown(&reach, ".cache/nix/x"), Show::Cache);
        assert_eq!(home.shown(&reach, ".cargo/bin"), Show::Read);
        assert!(!reach.editable().get(&build), "at {level}");
    }
    let whole = home.reach(AccessLevel::HomeAccess, None);
    assert_eq!(home.shown(&whole, "go"), Show::Omit, "a missing cache");
}

#[test]
fn a_folder_that_is_the_home_directory_keeps_startup_files_read_only() {
    let home = Fixture::new(&[".bashrc", "Documents/report.txt"]);
    let reach = home.reach_with(AccessLevel::FolderAccess, vec![home.home.clone()]);

    assert_eq!(home.shown(&reach, ".bashrc"), Show::Read);
    assert_eq!(home.shown(&reach, ".config/systemd"), Show::Omit);
    assert_eq!(home.shown(&reach, "Documents/report.txt"), Show::Write);
    assert!(!reach.editable().get(&home.home.join(".bashrc")));

    let elsewhere = home.reach(AccessLevel::FolderAccess, None);
    assert_eq!(home.shown(&elsewhere, ".bashrc"), Show::Omit);
}

#[test]
fn a_git_file_is_protected_and_a_git_directory_stays_writable() {
    let home = Fixture::new(&["folder/.git", "project/.git/HEAD"]);
    let reach = home.reach(AccessLevel::FolderAccess, None);

    assert_eq!(reach.protected(), [home.folder.join(".git")]);
    assert!(reach.editable().get(&home.project.join(".git/HEAD")));
}

#[test]
fn the_scratchs_claude_code_settings_and_attachments_are_protected_without_splitting_it() {
    let home = Fixture::new(&["scratch/.mcp.json"]);
    let scratch = home.home.join("scratch");
    fs::create_dir(scratch.join(".claude")).unwrap();
    fs::create_dir(scratch.join(ATTACHMENTS)).unwrap();
    let reach = home.reach(AccessLevel::Sandboxed, None);

    assert_eq!(
        reach.protected(),
        [
            scratch.join(".claude"),
            scratch.join(".mcp.json"),
            scratch.join(ATTACHMENTS)
        ]
    );
    assert!(!reach.shown().has(&scratch.join(".claude")));
    assert!(!reach.editable().get(&scratch.join(".claude/settings.json")));
    assert!(
        !reach
            .editable()
            .get(&scratch.join("attachments/receipt.pdf"))
    );
    assert!(reach.editable().get(&scratch.join("out.txt")));
}

#[test]
fn a_link_in_place_of_the_attachments_is_not_bound_over() {
    let home = Fixture::new(&[]);
    let scratch = home.home.join("scratch");
    symlink(&home.home, scratch.join(ATTACHMENTS)).unwrap();
    let reach = home.reach(AccessLevel::Sandboxed, None);

    assert!(!reach.protected().contains(&scratch.join(ATTACHMENTS)));
}

#[test]
fn browser_control_adds_the_bridge_to_a_folder_access_allowlist_and_nothing_else() {
    let home = Fixture::new(&[]);
    let bridge = BROWSER_CONTROL_HOSTS[0];
    let held: Grants = [Grant::BrowserControl].into_iter().collect();

    let without = home.reach(AccessLevel::FolderAccess, None);
    let with = home
        .reach(AccessLevel::FolderAccess, None)
        .with_grants(held);
    let off = home
        .reach(AccessLevel::FolderAccess, None)
        .with_grants(Grants::NONE);

    assert!(!without.network().allows(bridge));
    assert!(with.network().allows(bridge));
    assert!(with.network().allows("github.com"));
    assert!(!with.network().allows("example.com"));
    assert_eq!(off.network(), without.network());
}

#[test]
fn a_sandboxed_reach_never_gains_the_bridge() {
    let home = Fixture::new(&[]);
    let held: Grants = [Grant::BrowserControl].into_iter().collect();

    let without = home.reach(AccessLevel::Sandboxed, None);
    let with = home.reach(AccessLevel::Sandboxed, None).with_grants(held);

    assert!(!with.network().allows(BROWSER_CONTROL_HOSTS[0]));
    assert_eq!(with.network(), without.network());
}

#[test]
fn every_level_forwards_the_ports_of_every_exception_once_in_order() {
    let home = Fixture::new(&[]);
    let server = |name: &str, ports: &[u16]| ServerException {
        name: name.to_owned(),
        read: Vec::new(),
        write: Vec::new(),
        hosts: Vec::new(),
        ports: ports.to_vec(),
    };
    let config = Config {
        allow: Vec::new(),
        servers: vec![server("mail", &[8080, 2587]), server("notes", &[2587])],
    };
    let places = home.places(None, vec![home.folder.clone()]);

    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        let reach = Reach::new(level, &places, &config).unwrap();
        assert_eq!(reach.ports(), [2587, 8080], "{level}");
    }
    let without = home.reach(AccessLevel::FolderAccess, None);
    assert_eq!(without.ports(), Vec::<u16>::new());
}

#[test]
fn a_level_with_open_network_keeps_it_when_a_grant_is_held() {
    let home = Fixture::new(&[]);
    let held: Grants = [Grant::BrowserControl].into_iter().collect();

    let reach = home.reach(AccessLevel::HomeAccess, None).with_grants(held);

    assert_eq!(reach.network(), &NetworkPolicy::Open);
}

#[test]
fn the_roots_of_a_level_are_what_it_reaches_whole() {
    let home = Fixture::new(&[]);
    let places = home.places(None, vec![home.folder.clone()]);
    let kinds = |level| -> Vec<RootKind> {
        Reach::roots(level, &places)
            .into_iter()
            .map(|root| root.kind)
            .collect()
    };

    assert_eq!(
        kinds(AccessLevel::Sandboxed),
        [RootKind::Scratch, RootKind::Project]
    );
    assert_eq!(
        kinds(AccessLevel::FolderAccess),
        [RootKind::Scratch, RootKind::Project, RootKind::Folder]
    );
    assert_eq!(
        Reach::roots(AccessLevel::FullAccess, &places).last(),
        Some(&Root {
            kind: RootKind::Home,
            path: home.home.clone(),
        })
    );
}

#[test]
fn a_listing_never_shows_secrets_even_at_full_access() {
    let home = Fixture::new(&[".ssh/id_ed25519", "Documents/notes.md"]);
    let places = home.places(None, vec![home.folder.clone()]);

    for level in [AccessLevel::HomeAccess, AccessLevel::FullAccess] {
        let listing = Reach::for_listing(level, &places, &Config::default());
        assert!(
            listing.shows(&home.home.join("Documents/notes.md")),
            "{level}"
        );
        assert!(
            !listing.shows(&home.home.join(".ssh/id_ed25519")),
            "{level}"
        );
    }
    let folder_access = Reach::for_listing(AccessLevel::FolderAccess, &places, &Config::default());
    assert!(folder_access.shows(&home.folder.join("report.pdf")));
    assert!(!folder_access.shows(&home.home.join("Documents/notes.md")));
}

#[test]
fn connectors_hosts_reach_their_port_only_where_the_network_is_an_allowlist() {
    let home = Fixture::new(&[]);
    let linear: HostPattern = "mcp.linear.app".parse().unwrap();
    let hosts = || {
        vec![
            (linear.clone(), 443),
            (linear.clone(), 8443),
            (linear.clone(), 443),
        ]
    };

    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        let reach = home.reach(level, None).with_connectors(hosts(), Vec::new());
        assert_eq!(
            reach.connector_hosts(),
            [(linear.clone(), 443), (linear.clone(), 8443)],
            "{level}"
        );
        assert!(!reach.network().allows("mcp.linear.app"), "{level}");
    }
    let open = home
        .reach(AccessLevel::HomeAccess, None)
        .with_connectors(hosts(), Vec::new());
    assert_eq!(open.connector_hosts(), []);
    assert_eq!(open.network(), &NetworkPolicy::Open);
}

#[test]
fn connectors_ports_join_the_exceptions_ports_once_in_order_at_every_level() {
    let home = Fixture::new(&[]);
    let config = Config {
        allow: Vec::new(),
        servers: vec![ServerException {
            name: "mail".to_owned(),
            read: Vec::new(),
            write: Vec::new(),
            hosts: Vec::new(),
            ports: vec![2587],
        }],
    };
    let places = home.places(None, vec![home.folder.clone()]);

    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        let reach = Reach::new(level, &places, &config)
            .unwrap()
            .with_connectors(Vec::new(), vec![41_000, 2587, 0, 3128, 8080, 41_000]);
        assert_eq!(reach.ports(), [2587, 8080, 41_000], "{level}");
    }
}
