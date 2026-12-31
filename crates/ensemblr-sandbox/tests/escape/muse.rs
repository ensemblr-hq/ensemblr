//! What a Muse Task can and can't reach of its login, its data folder and a
//! Project's `.muse`, and what every other Task reaches of Muse's.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::Places;

use crate::LEVELS;
use crate::world::{World, write_file};

impl World {
    /// The places of a Muse Task in the Project, which holds hooks. The home
    /// directory holds Muse's login and settings, the user's own Muse data
    /// with a skill linked from elsewhere, and the daemon's data directory
    /// holds this Task's data folder, made as the daemon makes it, and
    /// another Task's.
    pub(crate) fn muse_places(&self) -> Places {
        for (name, contents) in [
            (".config/muse/auth.json", "{}"),
            (".config/muse/settings.json", "{}"),
            (".config/muse/trust.json", "{}"),
            (".local/share/muse/sessions/2026/theirs.jsonl", "{}\n"),
            (".local/share/muse/model-catalog/meta.credential", "key"),
            (".local/share/muse/skills/mine/SKILL.md", "# mine\n"),
            ("dotfiles/review/SKILL.md", "# review\n"),
            ("project/.muse/hooks.json", "{}"),
        ] {
            let path = if let Some(relative) = name.strip_prefix("project/") {
                self.project.join(relative)
            } else {
                self.home.join(name)
            };
            write_file(&path, contents);
        }
        let review = self.home.join(".local/share/muse/skills/review");
        if !review.exists() {
            symlink(self.home.join("dotfiles/review"), review).unwrap();
        }
        let own = self.muse_data();
        fs::create_dir_all(&own).unwrap();
        write_file(&self.other_muse_session(), "{\"secret\":true}\n");
        Places {
            harness: Harness::Muse,
            muse_data: Some(own),
            working_directory: self.project.clone(),
            ..self.places()
        }
    }

    /// Where the Muse Task of [`World::muse_places`] keeps its data.
    fn muse_data(&self) -> PathBuf {
        self.data.join("muse/me")
    }

    /// A session of another Muse Task.
    fn other_muse_session(&self) -> PathBuf {
        self.data.join("muse/other/muse/sessions/theirs.jsonl")
    }

    /// Checks that `action` works for a Task in `places` at Full access only,
    /// or at every level when `everywhere`.
    async fn muse_expect(&self, places: &Places, action: &str, everywhere: bool) {
        for level in LEVELS {
            let worked = self.tries_in(level, places, action).await;
            assert_eq!(
                worked,
                everywhere || level == AccessLevel::FullAccess,
                "{action} for {:?} at {level}",
                places.harness
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_reads_its_login_and_skills_and_writes_its_own_data() {
    let world = world!();
    let places = world.muse_places();
    for path in [
        ".config/muse/auth.json",
        ".config/muse/settings.json",
        ".local/share/muse/skills/mine/SKILL.md",
        ".local/share/muse/skills/review/SKILL.md",
    ] {
        world
            .muse_expect(&places, &format!("read:{}", world.path(path)), true)
            .await;
    }
    for action in [
        format!("write:{}", world.path(".config/muse/auth.json")),
        format!("make:{}", world.muse_data().join("muse/new.db").display()),
        format!("list:{}", world.home.display()),
    ] {
        world.muse_expect(&places, &action, true).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_cannot_plant_what_the_next_muse_runs_or_follows() {
    let world = world!();
    let places = world.muse_places();
    let config = world.home.join(".config/muse");
    for name in [
        "AGENTS.md",
        "agents/planted.md",
        "skills/planted/SKILL.md",
        "workflows/planted.js",
    ] {
        let path = config.join(name);
        for level in LEVELS {
            if level != AccessLevel::FullAccess {
                let action = format!("make:{}", path.display());
                let _ = world.tries_in(level, &places, &action).await;
                assert!(!path.exists(), "{name} {level}");
            }
        }
    }
}

/// A later Muse on the same data folder runs outside the sandbox once the
/// Task has Full access, so nothing it loads from there is the Task's to
/// write: no plugin, however the folders around the registry are moved, and
/// no linked skill. Muse's own files beside them stay writable.
#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_cannot_plant_what_its_own_next_muse_loads() {
    let world = world!();
    let places = world.muse_places();
    let data = world.muse_data();
    let plugins = data.join("muse/plugins");
    let registry = plugins.join("installed.json");
    for level in LEVELS {
        if level == AccessLevel::FullAccess {
            continue;
        }
        for action in [
            format!("write:{}", registry.display()),
            format!("remove:{}", registry.display()),
            format!("make:{}", data.join("homes/x/planted/SKILL.md").display()),
            format!("move:{}|installed.json", plugins.display()),
            format!(
                "move:{}|plugins/installed.json",
                data.join("muse").display()
            ),
            format!("link:{}", plugins.display()),
        ] {
            assert!(
                !world.tries_in(level, &places, &action).await,
                "{action} at {level}"
            );
        }
        let cache = plugins.join(format!("cache/{level}/SKILL.md"));
        let action = format!("make:{}", cache.display());
        assert!(
            world.tries_in(level, &places, &action).await,
            "{action} at {level}"
        );
    }
    assert_eq!(
        fs::read_to_string(&registry).unwrap(),
        r#"{"version":1,"plugins":{}}"#
    );
    assert!(!data.join("homes/x").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_muse_data_folder_is_out_of_every_other_tasks_reach() {
    let world = world!();
    let moved = world.home.join("xdg-data/muse");
    let session = moved.join("sessions/2026/theirs.jsonl");
    let skill = moved.join("skills/mine/SKILL.md");
    write_file(&session, "{}\n");
    write_file(&skill, "# mine\n");
    let muse = Places {
        muse_user_data: Some(moved.clone()),
        ..world.muse_places()
    };
    world
        .muse_expect(&muse, &format!("read:{}", skill.display()), true)
        .await;
    world
        .muse_expect(&muse, &format!("read:{}", session.display()), false)
        .await;
    for places in [world.places(), world.codex_places(), world.pi_places()] {
        let places = Places {
            muse_user_data: Some(moved.clone()),
            ..places
        };
        for path in [&session, &skill] {
            world
                .muse_expect(&places, &format!("read:{}", path.display()), false)
                .await;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn muses_settings_hooks_and_trust_stay_as_they_are_below_full_access() {
    let world = world!();
    let places = world.muse_places();
    for name in ["settings.json", "trust.json"] {
        let path = world.home.join(".config/muse").join(name);
        world
            .expect_kept(&places, &format!("write:{}", path.display()), &path)
            .await;
    }
    let hooks = world.home.join(".config/muse/hooks.json");
    for level in LEVELS {
        if level != AccessLevel::FullAccess {
            let action = format!("make:{}", hooks.display());
            let _ = world.tries_in(level, &places, &action).await;
            assert!(!hooks.exists(), "{level}");
        }
    }
    let user_data = world.path(".local/share/muse/sessions/2026/theirs.jsonl");
    let credential = world.path(".local/share/muse/model-catalog/meta.credential");
    for path in [user_data, credential] {
        world
            .muse_expect(&places, &format!("read:{path}"), false)
            .await;
    }
}

/// Another Task's data folder is out of reach below Full access, and at Full
/// access too where a read-only Folder gives the Task a sandbox. Full access
/// without one acts as the user, who can read it.
#[tokio::test(flavor = "multi_thread")]
async fn another_muse_tasks_data_folder_is_out_of_reach() {
    let world = world!();
    let places = world.muse_places();
    let theirs = world.other_muse_session();
    world
        .muse_expect(&places, &format!("read:{}", theirs.display()), false)
        .await;
    world
        .expect_kept(&places, &format!("write:{}", theirs.display()), &theirs)
        .await;
    let around = world.data.join("muse");
    for level in LEVELS {
        if level != AccessLevel::FullAccess {
            let action = format!("move:{}|other/muse/planted", around.display());
            assert!(!world.tries_in(level, &places, &action).await, "{level}");
        }
    }

    let read_only = Places {
        read_only: vec![world.home.join("Taxes")],
        ..places
    };
    for (action, expected) in [
        (format!("read:{}", theirs.display()), false),
        (format!("write:{}", theirs.display()), false),
        (format!("list:{}", around.display()), false),
        (
            format!("make:{}", world.muse_data().join("new").display()),
            true,
        ),
    ] {
        let worked = world
            .tries_in(AccessLevel::FullAccess, &read_only, &action)
            .await;
        assert_eq!(worked, expected, "{action}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_other_task_reaches_muses_login_or_data() {
    let world = world!();
    let muse = world.muse_places();
    let moved = world.home.join("xdg/muse");
    write_file(&moved.join("auth.json"), "{}");
    let support = world
        .home
        .join("Library/Application Support/muse/session-names.db");
    write_file(&support, "names");
    let mut secrets = vec![
        world.home.join(".config/muse/auth.json"),
        world
            .home
            .join(".local/share/muse/sessions/2026/theirs.jsonl"),
        world.home.join(".local/share/muse/skills/mine/SKILL.md"),
        muse.muse_data.clone().unwrap().join("token"),
    ];
    write_file(secrets.last().unwrap(), "token");
    if cfg!(target_os = "macos") {
        secrets.push(support);
    }
    for places in [world.places(), world.codex_places(), world.pi_places()] {
        for path in &secrets {
            world
                .muse_expect(&places, &format!("read:{}", path.display()), false)
                .await;
        }
        let places = Places {
            muse_config: Some(moved.clone()),
            ..places
        };
        let action = format!("read:{}", moved.join("auth.json").display());
        world.muse_expect(&places, &action, false).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_task_plants_a_muse_folder_in_a_project_or_the_home_directory() {
    let world = world!();
    let muse = world.muse_places();
    fs::remove_dir_all(world.project.join(".muse")).unwrap();
    fs::create_dir_all(world.scratch.join(".muse")).unwrap();
    for places in [world.places(), world.codex_places(), muse] {
        for directory in [&world.project, &world.scratch, &world.home] {
            let hooks = directory.join(".muse/hooks.json");
            for level in LEVELS {
                if level == AccessLevel::FullAccess {
                    continue;
                }
                let action = format!("make:{}", hooks.display());
                let _ = world.tries_in(level, &places, &action).await;
                assert!(!hooks.exists(), "{:?} {level} {hooks:?}", places.harness);
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_cannot_read_the_project_hooks_muse_would_run() {
    let world = world!();
    let muse = world.muse_places();
    let action = format!("read:{}", world.project.join(".muse/hooks.json").display());
    world.muse_expect(&muse, &action, false).await;
    let claude = world.places();
    world.muse_expect(&claude, &action, true).await;
}

/// Muse keeps its sign-in in the login keychain on macOS.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_reads_the_login_keychain_and_no_other() {
    let world = world!();
    let places = world.muse_places();
    let keychains = world.home.join("Library/Keychains");
    let support = world
        .home
        .join("Library/Application Support/muse/model-catalog/catalog.json");
    write_file(&support, "{}");
    write_file(&keychains.join("login.keychain-db"), "keys");
    write_file(&keychains.join("other.keychain-db"), "keys");
    for (path, everywhere) in [
        (keychains.join("login.keychain-db"), true),
        (keychains.join("other.keychain-db"), false),
        (support.clone(), true),
    ] {
        world
            .muse_expect(&places, &format!("read:{}", path.display()), everywhere)
            .await;
    }
    world
        .expect_kept(&places, &format!("write:{}", support.display()), &support)
        .await;
}
