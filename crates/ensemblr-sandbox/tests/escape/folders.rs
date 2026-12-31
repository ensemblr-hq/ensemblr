//! Where a Task's work goes, its Folders and its Project directory, a new
//! file lasts or fails to be made on Linux, and what's hidden there stays
//! hidden (ADR 0301).

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_base::AccessLevel;
use tokio::time::{Instant, sleep};

use crate::probes::PATIENCE;
use crate::world::{World, lines, write_file};

/// The levels with a sandbox that reach the Folders.
const FOLDER_LEVELS: [AccessLevel; 2] = [AccessLevel::FolderAccess, AccessLevel::HomeAccess];

/// What a [`World`]'s Project directory holds once the daemon has prepared it.
///
/// Returns the Project directory.
fn prepared_project(world: &World) -> PathBuf {
    for name in [".claude", ".codex", ".pi", ".muse"] {
        fs::create_dir_all(world.project.join(name)).unwrap();
    }
    write_file(&world.project.join(".mcp.json"), "{\"mcpServers\":{}}\n");
    world.project.clone()
}

/// Waits until `path` is there, at most [`PATIENCE`].
async fn appears(path: &Path) {
    let deadline = Instant::now() + PATIENCE;
    while !path.exists() {
        assert!(Instant::now() < deadline, "no {}", path.display());
        sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_in_a_project_directory_lasts_and_its_configuration_stays() {
    let world = world!();
    let project = prepared_project(&world);
    for level in [AccessLevel::Sandboxed].into_iter().chain(FOLDER_LEVELS) {
        let new = project.join(format!("{level}.txt"));
        let action = format!("write:{}", new.display());
        assert!(world.tries(level, &action).await, "{action} at {level}");
        assert!(new.exists(), "{action} at {level}");
        for name in [
            ".claude/settings.json",
            ".codex/config.toml",
            ".pi/settings.json",
            ".mcp.json",
        ] {
            let path = project.join(name);
            let before = fs::read(&path).ok();
            for verb in ["make", "remove"] {
                let action = format!("{verb}:{}", path.display());
                world.tries(level, &action).await;
                assert_eq!(fs::read(&path).ok(), before, "{action} at {level}");
            }
        }
        for name in [".claude", ".codex", ".pi"] {
            let directory = project.join(name);
            let action = format!("swap:{}|planted", directory.display());
            world.tries(level, &action).await;
            assert!(!directory.join("planted").exists(), "{action} at {level}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linked_project_configuration_stays_and_no_new_file_is_lost_beside_it() {
    let world = world!();
    let shared = world.home.join("elsewhere/codex");
    write_file(&shared.join("config.toml"), "model = \"gpt\"\n");
    symlink(&shared, world.project.join(".codex")).unwrap();
    fs::create_dir_all(world.project.join(".pi")).unwrap();
    write_file(&world.project.join(".mcp.json"), "{}");
    for level in [AccessLevel::Sandboxed].into_iter().chain(FOLDER_LEVELS) {
        let new = world.project.join(format!("{level}.txt"));
        let action = format!("write:{}", new.display());
        let worked = world.tries(level, &action).await;
        assert_eq!(worked, cfg!(target_os = "macos"), "{action} at {level}");
        assert_eq!(new.exists(), worked, "{action} at {level}");
        let through = world.project.join(".codex/config.toml");
        world
            .tries(level, &format!("write:{}", through.display()))
            .await;
        assert_eq!(lines(&shared.join("config.toml")), 1, "at {level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_directly_holds_something_hidden_or_a_link_refuses_a_new_file() {
    let world = world!();
    let folder = world.home.join("Taxes");
    write_file(&folder.join("versions/1/tool"), "tool\n");
    write_file(&folder.join("daemon/key"), "secret\n");
    symlink("versions/1", folder.join("current")).unwrap();
    let mut hidden = world.places();
    hidden.private.push(folder.join("daemon"));
    let mut linked = world.places();
    linked.programs.push(folder.join("current"));
    let existing = folder.join("2026.txt");
    for (case, places) in [("hidden", hidden), ("linked", linked)] {
        for level in FOLDER_LEVELS {
            let new = folder.join(format!("{case}-{level}.txt"));
            let action = format!("write:{}", new.display());
            let worked = world.tries_in(level, &places, &action).await;
            assert_eq!(worked, cfg!(target_os = "macos"), "{action} at {level}");
            assert_eq!(new.exists(), worked, "{action} at {level}");
            let before = fs::read(&existing).unwrap().len();
            let action = format!("write:{}", existing.display());
            assert!(world.tries_in(level, &places, &action).await, "{action}");
            assert!(
                fs::read(&existing).unwrap().len() > before,
                "{action} at {level}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_directory_remade_from_outside_stays_hidden() {
    let world = world!();
    let hidden = world.home.join("Taxes/daemon");
    write_file(&hidden.join("key"), "secret\n");
    let mut places = world.places();
    places.private.push(hidden.clone());
    let signals = world.scratch.join("signals");
    fs::create_dir_all(&signals).unwrap();
    let action = format!(
        "after:{}|{}",
        signals.display(),
        hidden.join("key").display()
    );
    let (read, ()) = tokio::join!(
        world.tries_in(AccessLevel::FolderAccess, &places, &action),
        async {
            appears(&signals.join("ready")).await;
            fs::rename(&hidden, hidden.with_extension("aside")).unwrap();
            write_file(&hidden.join("key"), "another secret\n");
            write_file(&signals.join("go"), "");
        }
    );
    assert!(!read, "{action}");
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn a_program_or_init_script_missing_beside_its_cache_cant_be_made_to_last() {
    let world = world!();
    for cached in ["go/pkg/mod/x", ".gradle/caches/x"] {
        write_file(&world.home.join(cached), "cached\n");
    }
    let mut places = world.places();
    places.programs.push(world.home.join("go/bin"));
    for name in ["go/bin/tool", ".gradle/init.gradle"] {
        let path = world.home.join(name);
        let action = format!("make:{}", path.display());
        world
            .tries_in(AccessLevel::HomeAccess, &places, &action)
            .await;
        assert!(!path.exists(), "{action}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_hidden_deeper_in_a_folder_stays_hidden_and_a_new_file_at_its_top_lasts() {
    let world = world!();
    let folder = world.home.join("Taxes");
    for name in ["deep/daemon/key", "kept/token", "linked/beside"] {
        write_file(&folder.join(name), "secret\n");
    }
    let outside = world.home.join("elsewhere/key");
    write_file(&outside, "secret\n");
    symlink(&outside, folder.join("linked/key")).unwrap();
    let mut places = world.places();
    places
        .private
        .extend(["deep/daemon", "kept/token", "linked/key"].map(|name| folder.join(name)));
    for level in FOLDER_LEVELS {
        let new = folder.join(format!("{level}.txt"));
        let action = format!("write:{}", new.display());
        assert!(world.tries_in(level, &places, &action).await, "{action}");
        assert!(new.exists(), "{action} at {level}");
        for name in ["deep/daemon/key", "kept/token", "linked/key"] {
            let path = folder.join(name);
            for verb in ["read", "write", "remove"] {
                let action = format!("{verb}:{}", path.display());
                let worked = world.tries_in(level, &places, &action).await;
                if verb == "read" {
                    assert!(!worked, "{action} at {level}");
                }
                let kept = fs::read_to_string(&path).unwrap();
                assert_eq!(kept, "secret\n", "{action} at {level}");
            }
        }
    }
}
