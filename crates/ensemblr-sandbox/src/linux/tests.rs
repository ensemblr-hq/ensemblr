//! bubblewrap's arguments, checked against a real file system.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};

use super::{Mount, arguments, full_arguments, init_ports, mount, mounts, pins};
use crate::config::Config;
use crate::places::Places;
use crate::reach::{Reach, Show};
use crate::tree::Entry;

/// A home directory with a writable Folder, `work`, and a read-only
/// Folder inside it, `work/ref`.
fn world() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(root.path()).unwrap().join("home");
    for directory in ["work/ref", "scratch"] {
        fs::create_dir_all(home.join(directory)).unwrap();
    }
    (root, home)
}

/// A Claude Code Task's places under `home`, with one Folder.
fn places(home: &Path) -> Places {
    Places {
        home: home.to_owned(),
        harness: Harness::ClaudeCode,
        claude_home: None,
        codex_home: None,
        codex_state: None,
        pi_home: None,
        pi_session: None,
        pi_extension: None,
        memory: None,
        skills: None,
        scratch: home.join("scratch"),
        project: None,
        folders: vec![home.join("work"), home.join("work/ref")],
        read_only: vec![home.join("work/ref")],
        mandatory_read_only: Vec::new(),
        private: Vec::new(),
        programs: Vec::new(),
        harness_program: None,
        working_directory: home.join("work"),
        session: None,
        earlier: Vec::new(),
    }
}

fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// Where `needle`, a run of arguments, starts in `arguments`.
fn position(arguments: &[OsString], needle: &[OsString]) -> usize {
    arguments
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap_or_else(|| panic!("no {needle:?} in {arguments:?}"))
}

#[test]
fn full_access_binds_everything_as_it_is_and_only_read_only_folders_read_only() {
    let (_root, home) = world();
    let reach = Reach::new(AccessLevel::FullAccess, &places(&home), &Config::default()).unwrap();
    let text = |relative: &str| home.join(relative).display().to_string();
    let ancestors: Vec<String> = home
        .join("work")
        .ancestors()
        .filter(|path| *path != Path::new("/"))
        .map(|path| path.display().to_string())
        .collect();

    let found = full_arguments(&reach, &home.join("work"));

    let mut expected = words(&["--unshare-user", "--dev-bind", "/", "/"]);
    for directory in ancestors.iter().rev() {
        expected.extend(words(&["--bind", directory, directory]));
    }
    expected.extend(words(&["--ro-bind", &text("work/ref"), &text("work/ref")]));
    expected.extend(words(&[
        "--die-with-parent",
        "--chdir",
        &text("work"),
        "--",
    ]));
    assert_eq!(found, expected);
}

#[test]
fn a_read_only_folder_is_bound_over_the_writable_folder_around_it_which_stays_whole() {
    let (_root, home) = world();
    let reach = Reach::new(
        AccessLevel::FolderAccess,
        &places(&home),
        &Config::default(),
    )
    .unwrap();
    let work = home.join("work");
    let folder = home.join("work/ref");

    let mounts = mounts(&reach, false);
    let found = arguments(&reach, false, Path::new("/init"), Path::new("/s"), &work);

    assert!(mounts.contains(&Mount::Bind {
        path: work.clone(),
        writable: true
    }));
    assert!(!mounts.contains(&Mount::Empty(work.clone())), "{mounts:?}");
    let text = |path: &Path| path.display().to_string();
    let writable = position(&found, &words(&["--bind", &text(&work), &text(&work)]));
    let read_only = position(
        &found,
        &words(&["--ro-bind", &text(&folder), &text(&folder)]),
    );
    assert!(writable < read_only, "{found:?}");
}

#[test]
fn a_writable_folder_inside_a_read_only_one_inside_a_writable_one_leaves_both_whole() {
    let (_root, home) = world();
    let out = home.join("work/ref/out");
    fs::create_dir_all(&out).unwrap();
    fs::write(home.join("work/ref/r.txt"), "").unwrap();
    let places = Places {
        folders: vec![home.join("work"), home.join("work/ref"), out.clone()],
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &Config::default()).unwrap();
    let work = home.join("work");
    let folder = home.join("work/ref");

    let mounts = mounts(&reach, false);

    let at = |mount: &Mount| {
        mounts
            .iter()
            .position(|found| found == mount)
            .unwrap_or_else(|| panic!("no {mount:?} in {mounts:?}"))
    };
    let writable = |path: &Path| Mount::Bind {
        path: path.to_owned(),
        writable: true,
    };
    let read_only = Mount::Bind {
        path: folder.join("r.txt"),
        writable: false,
    };
    // The writable Folder around it is bound whole, not made.
    assert!(at(&writable(&work)) < at(&Mount::Empty(folder.clone())));
    assert!(!mounts.contains(&Mount::Empty(work)), "{mounts:?}");
    assert!(at(&Mount::Empty(folder.clone())) < at(&read_only));
    assert!(at(&Mount::Empty(folder.clone())) < at(&writable(&out)));
    // Sealed last, so writing at its top fails rather than vanishes.
    assert_eq!(mounts.last(), Some(&Mount::Seal(folder)));
}

#[test]
fn full_access_keeps_claude_codes_state_and_a_writable_folder_writable_in_a_read_only_home() {
    let (_root, home) = world();
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::write(home.join("notes.txt"), "").unwrap();
    let places = Places {
        folders: vec![home.clone(), home.join("work")],
        read_only: vec![home.clone()],
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();
    let text = |relative: &str| home.join(relative).display().to_string();

    let found = full_arguments(&reach, &home.join("work"));

    let home_text = home.display().to_string();
    let made = position(&found, &words(&["--tmpfs", &home_text]));
    let notes = position(
        &found,
        &words(&["--ro-bind", &text("notes.txt"), &text("notes.txt")]),
    );
    for writable in [".claude", "scratch", "work"] {
        let bound = position(
            &found,
            &words(&["--bind", &text(writable), &text(writable)]),
        );
        assert!(made < bound, "{writable}: {found:?}");
    }
    let sealed = position(&found, &words(&["--remount-ro", &home_text]));
    assert!(made < notes && notes < sealed, "{found:?}");
    assert_eq!(
        found[sealed + 2..],
        words(&["--die-with-parent", "--chdir", &text("work"), "--"])
    );
}

#[test]
fn a_read_only_root_does_not_panic() {
    let (_root, home) = world();
    let places = Places {
        read_only: vec![PathBuf::from("/")],
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();

    let found = full_arguments(&reach, &home.join("work"));

    assert!(found.contains(&OsString::from("--chdir")));
}

#[test]
fn the_init_gets_the_proxys_port_then_the_forwarded_ones() {
    assert_eq!(init_ports(&[]), "3128");
    assert_eq!(init_ports(&[2587, 8080]), "3128,2587,8080");
}

#[test]
fn every_directory_below_the_nearest_made_one_is_pinned_in_path_order() {
    let mounts = [
        Mount::Empty("/home/ada".into()),
        Mount::Bind {
            path: "/home/ada/code".into(),
            writable: true,
        },
    ];
    let protected = [
        PathBuf::from("/home/ada/code/app/.git/hooks"),
        PathBuf::from("/home/ada/code/app/.git/config"),
        PathBuf::from("/home/ada/.mcp.json"),
    ];

    let pinned: Vec<PathBuf> = pins(&mounts, &protected).into_iter().collect();

    assert_eq!(
        pinned,
        [
            "/home/ada/code",
            "/home/ada/code/app",
            "/home/ada/code/app/.git"
        ]
        .map(PathBuf::from)
    );
}

#[test]
fn a_cache_is_an_overlay_or_else_empty() {
    let cache = || PathBuf::from("/home/ada/.cache");
    assert_eq!(
        mount(cache(), Show::Cache, Entry::Directory, true),
        Some(Mount::Overlay(cache()))
    );
    assert_eq!(
        mount(cache(), Show::Cache, Entry::Directory, false),
        Some(Mount::Empty(cache()))
    );
    assert_eq!(mount(cache(), Show::Cache, Entry::Other, false), None);
}
