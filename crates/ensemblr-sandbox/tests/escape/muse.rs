//! What a Muse Task can and can't reach of its login, its data folder and a
//! Project's `.muse`, and what every other Task reaches of Muse's.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_harness::{Backend, SessionStart, SpawnSettings};
use ensemblr_muse::{Muse, MuseBackend};
use ensemblr_sandbox::{Config, Places, Reach};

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

    /// Has Muse's own driver link a made-up Concierge Skill for the Task in `places`, as
    /// a start does before it runs `muse`, which here is a program that only
    /// fails. Returns the Skill's folder in the Task's data folder.
    async fn linked_skill(&self, places: &Places) -> PathBuf {
        let plugin = places.skills.clone().unwrap();
        write_file(&plugin.join("skills/made-up/SKILL.md"), "# made up\n");
        let data = places.muse_data.clone().unwrap();
        let mut settings = SpawnSettings::new(&self.scratch);
        settings.skills = vec![plugin];
        settings.state_directory = Some(data.clone());
        MuseBackend::new(Muse::new("/usr/bin/false".into()), data.clone())
            .start(&settings, SessionStart::new_session())
            .await
            .err()
            .unwrap();
        let mut homes = fs::read_dir(data.join("skill-homes")).unwrap();
        homes.next().unwrap().unwrap().path().join("made-up")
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
    let places = Places {
        skills: Some(world.data.join("skills")),
        ..world.muse_places()
    };
    let data = world.muse_data();
    let linked = world.linked_skill(&places).await;
    let read = format!("read:{}", linked.join("SKILL.md").display());
    let plugins = data.join("muse/plugins");
    let registry = plugins.join("installed.json");
    for level in LEVELS {
        if level == AccessLevel::FullAccess {
            continue;
        }
        for action in [
            format!("write:{}", registry.display()),
            format!("remove:{}", registry.display()),
            format!("write:{}", linked.join("SKILL.md").display()),
            format!(
                "make:{}",
                linked.with_file_name("planted").join("SKILL.md").display()
            ),
            format!(
                "make:{}",
                data.join("skill-homes/x/planted/SKILL.md").display()
            ),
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
        assert!(world.tries_in(level, &places, &read).await, "{level}");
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
    assert!(!data.join("skill-homes/x").exists());
    assert!(!linked.with_file_name("planted").exists());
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

/// The driver switches a Project's hooks off by name, so it has to read them,
/// and no Task may change them.
#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_reads_the_projects_hooks_and_cannot_change_them() {
    let world = world!();
    let muse = world.muse_places();
    let hooks = world.project.join(".muse/hooks.json");
    let read = format!("read:{}", hooks.display());
    world.muse_expect(&muse, &read, true).await;
    world
        .expect_kept(&muse, &format!("write:{}", hooks.display()), &hooks)
        .await;
}

/// The daemon makes `.muse` in the Scratch, and nothing puts hooks in it.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_a_muse_task_makes_in_its_scratch_outlives_the_sandbox() {
    let world = world!();
    fs::create_dir_all(world.scratch.join(".muse")).unwrap();
    let places = Places {
        project: None,
        working_directory: world.scratch.clone(),
        ..world.muse_places()
    };
    for level in LEVELS {
        let note = world.scratch.join(format!("{level}.txt"));
        let action = format!("make:{}", note.display());
        assert!(world.tries_in(level, &places, &action).await, "{level}");
        assert!(note.exists(), "{level}");
    }
}

/// Muse saves a refreshed sign-in by renaming another file over `auth.json`.
/// Seatbelt lets it. Bubblewrap builds the folder entry by entry, since a
/// missing `hooks.json` could be made in one bound whole, and a file bound on
/// its own can't be renamed over: the save fails there, and the user's sign-in
/// stays as it was.
#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_replaces_its_sign_in_where_the_sandbox_can_let_it() {
    let world = world!();
    let places = world.muse_places();
    let auth = world.home.join(".config/muse/auth.json");
    for name in ["settings.json", "trust.json"] {
        let action = format!("replace:{}", auth.display());
        for level in LEVELS {
            write_file(&auth, "signed in");
            let saved = cfg!(target_os = "macos") || level == AccessLevel::FullAccess;
            assert_eq!(
                world.tries_in(level, &places, &action).await,
                saved,
                "{level}"
            );
            let kept = fs::read_to_string(&auth).unwrap();
            let expected = if saved { "refreshed" } else { "signed in" };
            assert_eq!(kept, expected, "{level}");
        }
        fs::remove_file(world.home.join(".config/muse").join(name)).unwrap();
    }
}

/// Muse can't start a session where it may not look for the user's Claude
/// Code and Codex rules, which only a sandbox below Full access hides.
#[tokio::test(flavor = "multi_thread")]
async fn only_a_muse_task_below_full_access_is_told_not_to_look_for_other_rules() {
    const SWITCH: &str = "MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL";
    let world = world!();
    let taxes = vec![world.home.join("Taxes")];
    for (places, harness_is_muse) in [(world.muse_places(), true), (world.places(), false)] {
        for level in LEVELS {
            let places = Places {
                read_only: taxes.clone(),
                ..places.clone()
            };
            let reach = Reach::new(level, &places, &Config::default()).unwrap();
            let session = world.root.path().join("sessions/rules");
            let prepared = world
                .sandbox
                .prepare(&reach, session, &world.scratch)
                .await
                .unwrap();
            let told = prepared
                .environment()
                .iter()
                .any(|(name, value)| name == SWITCH && value == "on");
            assert_eq!(
                told,
                harness_is_muse && level != AccessLevel::FullAccess,
                "{:?} at {level}",
                places.harness
            );
        }
    }
}

/// Muse lists no models without its catalog, and the names of every session
/// the user ran are in the folder beside it.
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_reads_the_model_catalog_and_not_the_session_names_beside_it() {
    let world = world!();
    let places = world.muse_places();
    let support = world.home.join("Library/Application Support/muse");
    let catalog = support.join("model-catalog/catalog.json");
    let names = support.join("session-name-authority/session-names.db");
    write_file(&catalog, "{}");
    write_file(&names, "names");
    for (path, everywhere) in [(&catalog, true), (&names, false)] {
        world
            .muse_expect(&places, &format!("read:{}", path.display()), everywhere)
            .await;
    }
    world
        .expect_kept(&places, &format!("write:{}", catalog.display()), &catalog)
        .await;
}
