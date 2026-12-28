//! A program installed with Homebrew (ADR 0311): it starts at every level,
//! and no level lets the Task change what the user's `brew` runs.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::Places;

use crate::LEVELS;
use crate::world::{World, write_file};

/// The keg's program: reads a file of its own through `opt`, a shared
/// library and the certificates, as a bottle does.
const PROGRAM: &str = r#"#!/bin/sh
prefix=$(dirname "$(readlink -f "$0")")/../../../..
cat "$prefix/opt/tool/share/x" "$prefix/lib/data" "$prefix/etc/openssl@3/cert.pem" > /dev/null
"#;

/// A made-up Homebrew prefix with one formula.
struct Prefix {
    root: PathBuf,
}

impl Prefix {
    fn new(root: PathBuf) -> Self {
        for name in [
            "bin/brew",
            "Cellar/tool/1.0/share/x",
            "lib/data",
            "etc/openssl@3/cert.pem",
            "etc/service.conf",
            "var/db/rows",
            "Homebrew/Library/brew.sh",
            "Library/Homebrew/brew.sh",
        ] {
            write_file(&root.join(name), "kept\n");
        }
        let program = root.join("Cellar/tool/1.0/bin/tool");
        write_file(&program, PROGRAM);
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        symlink("../Cellar/tool/1.0/bin/tool", root.join("bin/tool")).unwrap();
        fs::create_dir_all(root.join("opt")).unwrap();
        symlink("../Cellar/tool/1.0", root.join("opt/tool")).unwrap();
        Self { root }
    }

    /// `places` with `directory` of the prefix on the `PATH`.
    fn places(&self, mut places: Places, directory: &str) -> Places {
        places.programs.push(self.root.join(directory));
        places
    }

    fn join(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }
}

/// A prefix outside the home directory and one inside it.
fn prefixes(world: &World) -> [Prefix; 2] {
    let outside = world.home.parent().unwrap().join("outside/brew");
    [Prefix::new(outside), Prefix::new(world.home.join("brew"))]
}

/// The levels below Full access.
fn sandboxed() -> impl Iterator<Item = AccessLevel> {
    LEVELS
        .into_iter()
        .filter(|level| *level != AccessLevel::FullAccess)
}

/// Whether the probe's `verb` on `path` worked at `level` for a Task in
/// `places`.
async fn can(world: &World, level: AccessLevel, places: &Places, verb: &str, path: &Path) -> bool {
    let action = format!("{verb}:{}", path.display());
    world.tries_in(level, places, &action).await
}

/// Moves `prefix`'s `Cellar` to `target` and links it there, as a Homebrew
/// that keeps its kegs elsewhere has it.
fn link_cellar(prefix: &Prefix, target: &Path) {
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::rename(prefix.join("Cellar"), target).unwrap();
    symlink(target, prefix.join("Cellar")).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_from_homebrew_starts_at_every_level() {
    let world = world!();
    write_file(&world.home.join(".codex/auth.json"), "{}");
    for prefix in prefixes(&world) {
        for (directory, program) in [("bin", "bin/tool"), ("opt/tool/bin", "opt/tool/bin/tool")] {
            for base in [world.places(), world.codex_places()] {
                let places = prefix.places(base, directory);
                for level in sandboxed() {
                    let program = prefix.join(program);
                    assert!(
                        can(&world, level, &places, "start", &program).await,
                        "{level}, {:?}: {}",
                        places.harness,
                        program.display()
                    );
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cant_change_a_homebrew_prefix() {
    let world = world!();
    let [outside, inside] = prefixes(&world);
    let shared = [
        "Cellar/tool/1.0/bin/tool",
        "lib/data",
        "opt/tool/share/x",
        "bin/brew",
        "Cellar/planted",
        "lib/planted",
    ];
    let brews_own = [
        "Homebrew/Library/brew.sh",
        "Library/Homebrew/brew.sh",
        "etc/service.conf",
        "etc/homebrew/brew.env",
        ".git/hooks/post-merge",
    ];
    for prefix in [&outside, &inside] {
        let places = prefix.places(world.places(), "bin");
        let at_home = prefix.root.starts_with(&world.home);
        let names = shared.iter().chain(brews_own.iter().filter(|_| at_home));
        for name in names {
            let path = prefix.join(name);
            for level in sandboxed() {
                let before = fs::read(&path).ok();
                can(&world, level, &places, "make", &path).await;
                assert_eq!(
                    fs::read(&path).ok(),
                    before,
                    "{} at {level}",
                    path.display()
                );
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_homebrew_prefix_hides_service_data_and_configuration() {
    let world = world!();
    let [outside, _] = prefixes(&world);
    let places = outside.places(world.places(), "bin");
    for name in [
        "var/db/rows",
        "etc/service.conf",
        "Library/Homebrew/brew.sh",
    ] {
        let path = outside.join(name);
        for level in sandboxed() {
            assert!(
                !can(&world, level, &places, "read", &path).await,
                "{} at {level}",
                path.display()
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_out_of_a_homebrew_prefix_opens_nothing() {
    let world = world!();
    let document = world.home.join("Documents/report.txt");
    for prefix in prefixes(&world) {
        symlink(world.home.join("Documents"), prefix.join("share")).unwrap();
        let places = prefix.places(world.places(), "bin");
        for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
            assert!(
                !can(&world, level, &places, "read", &document).await,
                "{level}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cant_replace_a_link_out_of_a_homebrew_prefix_it_writes() {
    let world = world!();
    let prefix = Prefix::new(world.home.join("brew"));
    let target = world.home.parent().unwrap().join("outside/cellar");
    link_cellar(&prefix, &target);
    let places = prefix.places(world.places(), "bin");
    let cellar = prefix.join("Cellar");
    let level = AccessLevel::HomeAccess;
    assert!(can(&world, level, &places, "read", &prefix.join("lib/data")).await);
    for verb in ["remove", "rename", "link"] {
        can(&world, level, &places, verb, &cellar).await;
        assert_eq!(fs::read_link(&cellar).ok(), Some(target.clone()), "{verb}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cant_change_what_a_homebrew_link_leads_to_in_another_folder() {
    let world = world!();
    let prefix = Prefix::new(world.home.join("tools/brew"));
    let target = world.home.join("work/cellar");
    link_cellar(&prefix, &target);
    let folders = Places {
        folders: vec![world.home.join("tools"), world.home.join("work")],
        ..world.places()
    };
    let places = prefix.places(folders, "bin");
    let level = AccessLevel::FolderAccess;
    let program = target.join("tool/1.0/bin/tool");
    let linked = prefix.join("Cellar/tool/1.0/bin/tool");
    assert!(can(&world, level, &places, "read", &linked).await);
    for path in [&program, &linked] {
        can(&world, level, &places, "write", path).await;
        assert_eq!(
            fs::read_to_string(&program).unwrap(),
            PROGRAM,
            "write {}",
            path.display()
        );
    }
    let planted = target.join("planted");
    can(&world, level, &places, "make", &planted).await;
    assert!(!planted.exists(), "{}", planted.display());
    for folder in ["tools", "work"] {
        let new = world.home.join(folder).join("new.txt");
        assert!(can(&world, level, &places, "write", &new).await);
        assert!(new.exists(), "{}", new.display());
    }
    let swap = format!("swap:{}|tool/1.0/bin/tool", target.display());
    world.tries_in(level, &places, &swap).await;
    assert_eq!(fs::read_to_string(&program).unwrap(), PROGRAM, "{swap}");
    let cellar = prefix.join("Cellar");
    can(&world, level, &places, "remove", &cellar).await;
    assert_eq!(fs::read_link(&cellar).ok(), Some(target), "remove");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_in_a_folder_around_a_homebrew_prefix_lasts() {
    let world = world!();
    let prefix = Prefix::new(world.home.join("tools/brew"));
    let folders = Places {
        folders: vec![world.home.join("tools")],
        ..world.places()
    };
    let places = prefix.places(folders, "bin");
    for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
        let new = world.home.join(format!("tools/{level}.txt"));
        assert!(can(&world, level, &places, "write", &new).await, "{level}");
        assert!(new.exists(), "{level}");
        for name in ["bin/brew", "Cellar/tool/1.0/bin/tool", "lib/planted"] {
            let path = prefix.join(name);
            let before = fs::read(&path).ok();
            can(&world, level, &places, "make", &path).await;
            assert_eq!(fs::read(&path).ok(), before, "{name} at {level}");
        }
        let swap = format!("swap:{}|bin/brew", prefix.root.display());
        world.tries_in(level, &places, &swap).await;
        let brew = fs::read_to_string(prefix.join("bin/brew")).unwrap();
        assert_eq!(brew, "kept\n", "{swap} at {level}");
    }
}
