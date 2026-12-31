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
        muse_config: None,
        muse_user_data: None,
        muse_data: None,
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
fn a_muse_task_gets_an_empty_home_when_the_sandbox_shows_nothing_of_it() {
    let (_root, base) = world();
    let hidden = base.join("hidden");
    fs::create_dir_all(hidden.join(".ssh")).unwrap();
    for (harness, made) in [
        (Harness::Muse, true),
        (Harness::ClaudeCode, false),
        (Harness::Codex, false),
    ] {
        let places = Places {
            home: hidden.clone(),
            harness,
            ..places(&base)
        };
        let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();

        let mounts = mounts(&reach, false);

        let home = Mount::Empty(hidden.clone());
        assert_eq!(mounts.contains(&home), made, "{harness}: {mounts:?}");
    }
}

#[test]
fn a_muse_tasks_home_is_made_once_when_part_of_it_is_shown() {
    let (_root, home) = world();
    let places = Places {
        harness: Harness::Muse,
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();

    let mounts = mounts(&reach, false);

    let homes = mounts
        .iter()
        .filter(|mount| **mount == Mount::Empty(home.clone()));
    assert_eq!(homes.count(), 1, "{mounts:?}");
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

#[test]
fn a_hidden_moved_home_in_a_writable_folder_is_covered_and_sealed_never_bound() {
    let (_root, home) = world();
    let work = home.join("work");
    let moved = work.join("claude-home");
    fs::create_dir_all(&moved).unwrap();
    fs::write(moved.join(".credentials.json"), "{}").unwrap();
    let places = Places {
        harness: Harness::Codex,
        claude_home: Some(moved.clone()),
        ..places(&home)
    };
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        let mounts = mounts(&reach, false);

        let found = |wanted: &Mount| mounts.iter().position(|mount| mount == wanted);
        let over = found(&Mount::Empty(moved.clone()));
        let bound = mounts.iter().position(
            |mount| matches!(mount, Mount::Bind { path, .. } if path.starts_with(&moved)),
        );
        assert_eq!(bound, None, "{level}: {mounts:?}");
        assert!(over.is_some(), "{level}: {mounts:?}");
        assert!(found(&Mount::Seal(moved.clone())).is_some(), "{level}");
        assert!(!mounts.contains(&Mount::Empty(work.clone())), "{level}");
        if level == AccessLevel::FolderAccess {
            let around = found(&Mount::Bind {
                path: work.clone(),
                writable: true,
            });
            assert!(around < over, "{level}: {mounts:?}");
        }
    }
}

#[test]
fn a_writable_folder_around_the_tasks_own_moved_home_stays_one_bind() {
    let (_root, home) = world();
    let work = home.join("work");
    let moved = work.join("claude-home");
    fs::create_dir_all(&moved).unwrap();
    fs::write(moved.join("settings.json"), "{}").unwrap();
    let places = Places {
        claude_home: Some(moved.clone()),
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &Config::default()).unwrap();

    let mounts = mounts(&reach, false);

    assert!(mounts.contains(&Mount::Bind {
        path: work.clone(),
        writable: true
    }));
    assert!(!mounts.contains(&Mount::Empty(work)), "{mounts:?}");
    assert!(mounts.contains(&Mount::Bind {
        path: moved.join("settings.json"),
        writable: false
    }));
    assert!(!mounts.contains(&Mount::Seal(moved)), "{mounts:?}");
}

#[test]
fn another_harnesss_home_inside_the_tasks_own_moved_home_is_covered_after_it() {
    let (_root, home) = world();
    let moved = home.join("work/claude-home");
    let codex = moved.join("codex");
    fs::create_dir_all(&codex).unwrap();
    fs::write(codex.join("auth.json"), "{}").unwrap();
    let places = Places {
        claude_home: Some(moved.clone()),
        codex_home: Some(codex.clone()),
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &Config::default()).unwrap();

    let mounts = mounts(&reach, false);

    let last = mounts
        .iter()
        .rposition(|mount| matches!(mount, Mount::Bind { path, .. } if path.starts_with(&codex)));
    let over = mounts
        .iter()
        .rposition(|mount| *mount == Mount::Empty(codex.clone()));
    assert!(over.is_some() && over > last, "{mounts:?}");
    assert!(mounts.contains(&Mount::Seal(codex)), "{mounts:?}");
}

/// Whether a mount binds `path` itself or something under it.
fn binds(mounts: &[Mount], path: &Path) -> bool {
    mounts
        .iter()
        .any(|mount| matches!(mount, Mount::Bind { path: bound, .. } if bound.starts_with(path)))
}

/// A Folder, `work` in the world, that holds below its top a hidden
/// directory, a hidden file and a link to a hidden file, each the daemon's own.
fn hidden_in_a_folder() -> (tempfile::TempDir, PathBuf, Places) {
    let (root, home) = world();
    let work = home.join("work");
    for name in [
        "work/c/data/secret",
        "work/a/secret.txt",
        "vault/linked",
        "work/b/kept",
    ] {
        fs::create_dir_all(home.join(name).parent().unwrap()).unwrap();
        fs::write(home.join(name), "secret").unwrap();
    }
    std::os::unix::fs::symlink(home.join("vault/linked"), work.join("b/link")).unwrap();
    let places = Places {
        private: vec![
            work.join("c/data"),
            work.join("a/secret.txt"),
            work.join("b/link"),
        ],
        ..places(&home)
    };
    (root, home, places)
}

#[test]
fn what_is_hidden_below_a_folder_is_left_out_of_a_sealed_directory_over_it() {
    let (_root, home, places) = hidden_in_a_folder();
    let work = home.join("work");
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        let mounts = mounts(&reach, false);

        let found = |wanted: Mount| mounts.iter().position(|mount| *mount == wanted);
        let whole = found(Mount::Bind {
            path: work.clone(),
            writable: true,
        });
        assert!(whole.is_some(), "{level}: {mounts:?}");
        assert!(!mounts.contains(&Mount::Empty(work.clone())), "{level}");
        for directory in ["a", "b", "c"] {
            let built = found(Mount::Empty(work.join(directory)));
            assert!(whole < built, "{level}, {directory}: {mounts:?}");
            assert!(found(Mount::Seal(work.join(directory))) > built, "{level}");
        }
        for hidden in ["c/data", "a/secret.txt", "b/link"] {
            assert!(!binds(&mounts, &work.join(hidden)), "{level}: {hidden}");
        }
        if level == AccessLevel::FolderAccess {
            assert!(!binds(&mounts, &home.join("vault")), "{mounts:?}");
        }
    }
}

#[test]
fn a_folder_that_directly_holds_something_hidden_is_built_and_sealed() {
    let (_root, home) = world();
    let work = home.join("work");
    for name in ["data", "kept"] {
        fs::create_dir_all(work.join(name)).unwrap();
    }
    let places = Places {
        private: vec![work.join("data")],
        ..places(&home)
    };
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        let reach = Reach::new(level, &places, &Config::default()).unwrap();

        let mounts = mounts(&reach, false);

        assert!(mounts.contains(&Mount::Empty(work.clone())), "{mounts:?}");
        assert!(mounts.contains(&Mount::Seal(work.clone())), "{mounts:?}");
        assert!(!binds(&mounts, &work.join("data")), "{level}");
        assert!(mounts.contains(&Mount::Bind {
            path: work.join("kept"),
            writable: true
        }));
    }
}

#[test]
fn a_writable_folder_stays_one_bind_whatever_directories_lie_below_it() {
    let (_root, home) = world();
    let work = home.join("work");
    let packages = work.join("app/node_modules");
    let program = packages.join("tool/bin/tool");
    fs::create_dir_all(packages.join("tool/bin")).unwrap();
    fs::write(&program, "").unwrap();
    let places = Places {
        folders: vec![work.clone()],
        read_only: Vec::new(),
        harness_program: Some(program),
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FolderAccess, &places, &Config::default()).unwrap();

    let mounts = mounts(&reach, false);

    let found = |path: &Path, writable| {
        mounts.iter().position(|mount| {
            *mount
                == Mount::Bind {
                    path: path.to_owned(),
                    writable,
                }
        })
    };
    let pinned = found(&work.join("app"), true);
    let over = found(&packages, false);
    assert!(found(&work, true).is_some(), "{mounts:?}");
    assert!(pinned.is_some() && pinned < over, "{mounts:?}");
    assert!(!mounts.contains(&Mount::Empty(work)), "{mounts:?}");
}

#[test]
fn a_home_the_task_only_reads_is_built_unsealed_in_a_writable_folder() {
    let (_root, home) = world();
    let shared = home.join("work/agents");
    fs::create_dir_all(shared.join("auth.json.lock")).unwrap();
    fs::write(shared.join("settings.json"), "{}").unwrap();
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        let places = Places {
            harness,
            claude_home: Some(shared.clone()),
            pi_home: Some(shared.clone()),
            ..places(&home)
        };
        let reach = Reach::new(AccessLevel::FolderAccess, &places, &Config::default()).unwrap();

        let mounts = mounts(&reach, false);

        assert!(mounts.contains(&Mount::Empty(shared.clone())), "{mounts:?}");
        assert!(
            !mounts.contains(&Mount::Seal(shared.clone())),
            "{harness:?}: {mounts:?}"
        );
        assert!(
            mounts.contains(&Mount::Seal(home.join("work"))),
            "{harness:?}: {mounts:?}"
        );
    }
}

#[test]
fn a_muse_task_at_full_access_gets_an_empty_folder_over_the_other_tasks_data() {
    let (_root, home) = world();
    let around = home.join("data/muse");
    let own = around.join("me");
    fs::create_dir_all(&own).unwrap();
    fs::create_dir_all(around.join("other")).unwrap();
    let places = Places {
        harness: Harness::Muse,
        muse_data: Some(own.clone()),
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();

    let arguments = full_arguments(&reach, &places.working_directory);

    let empty = position(&arguments, &words(&["--tmpfs", around.to_str().unwrap()]));
    let bound = position(
        &arguments,
        &words(&["--bind", own.to_str().unwrap(), own.to_str().unwrap()]),
    );
    assert!(empty < bound, "{arguments:?}");
}
