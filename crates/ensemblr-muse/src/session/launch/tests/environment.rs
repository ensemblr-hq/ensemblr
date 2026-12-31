//! The environment `muse serve` starts with, printed by a program standing in
//! for it.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_harness::{ContributorMode, SpawnSettings, Wrapper};

use super::super::{Mode, skills_home, spawn};
use crate::muse::Muse;
use crate::session::MuseBackend;

/// What a process was started with.
struct Started {
    arguments: Vec<String>,
    variables: HashMap<String, String>,
}

impl Started {
    /// The value of the variable `name`, if the process has it.
    fn value(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(String::as_str)
    }

    /// Whether the process was told to keep contributor mode off.
    fn is_private(&self) -> bool {
        self.arguments
            .windows(2)
            .any(|pair| pair == ["--contributor-mode", "off"])
    }
}

/// A program in `folder` that writes its arguments and environment beside
/// itself and ends.
fn recorder(folder: &Path) -> PathBuf {
    let program = folder.join("muse");
    let script =
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.arguments\"\n/usr/bin/env > \"$0.variables\"\n";
    fs::write(&program, script).expect("program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
    program
}

/// Starts a session as `settings` say, for a user whose login shell has
/// `login`, and returns what `muse serve` was started with.
async fn started_with(login: &[(&str, &str)], settings: &SpawnSettings) -> Started {
    let folder = tempfile::tempdir().expect("scratch");
    let program = recorder(folder.path());
    let backend = MuseBackend::new(
        Muse::located(program.clone(), login),
        folder.path().join("data"),
    );
    let started = spawn(&backend, settings, Mode::Options).await;
    assert!(started.is_err(), "the program answers nothing");
    let read = |kind: &str| fs::read_to_string(program.with_extension(kind)).expect("a record");
    Started {
        arguments: read("arguments").lines().map(str::to_owned).collect(),
        variables: read("variables")
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
    }
}

/// Settings in the temporary folder that follow the user's own contributor mode.
fn as_in_muse() -> SpawnSettings {
    SpawnSettings {
        contributor_mode: ContributorMode::AsInMuse,
        ..SpawnSettings::new(std::env::temp_dir())
    }
}

/// `settings` whose layers give `variables` to the session.
fn layered(settings: SpawnSettings, variables: &[(&str, &str)]) -> SpawnSettings {
    SpawnSettings {
        environment: variables
            .iter()
            .map(|(name, value)| (name.into(), Some(value.into())))
            .collect(),
        ..settings
    }
}

/// Settings in the temporary folder whose sandbox sets `environment`.
fn wrapped(environment: &[(&str, &str)]) -> SpawnSettings {
    SpawnSettings {
        wrapper: Some(Wrapper {
            program: "/usr/bin/env".into(),
            arguments: Vec::new(),
            environment: environment
                .iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
        }),
        ..SpawnSettings::new(std::env::temp_dir())
    }
}

#[tokio::test]
async fn a_session_runs_with_the_login_shells_environment_under_the_wrappers_and_the_callers() {
    let login = [
        ("XDG_CONFIG_HOME", "/login/config"),
        ("XDG_DATA_HOME", "/login/data"),
        ("FROM_BOTH", "login"),
        ("CLEANED", "login"),
        ("OVERRIDDEN", "login"),
    ];
    let data = tempfile::tempdir().expect("scratch");
    let mut settings = wrapped(&[
        ("FROM_BOTH", "wrapper"),
        ("MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL", "on"),
    ]);
    settings.state_directory = Some(data.path().to_owned());
    settings.environment = vec![
        ("CLEANED".into(), None),
        ("OVERRIDDEN".into(), Some("caller".into())),
    ];

    let seen = started_with(&login, &settings).await;

    assert_eq!(seen.value("XDG_CONFIG_HOME"), Some("/login/config"));
    assert_eq!(seen.value("XDG_DATA_HOME"), data.path().to_str());
    assert_eq!(seen.value("FROM_BOTH"), Some("wrapper"));
    assert_eq!(seen.value("CLEANED"), None);
    assert_eq!(seen.value("OVERRIDDEN"), Some("caller"));
    assert_eq!(
        seen.value("MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL"),
        Some("on")
    );
}

/// Writes the skill `name` into the skills folder `root`.
fn write_skill(root: &Path, name: &str) {
    fs::create_dir_all(root.join(name)).expect("folder");
    fs::write(
        root.join(name).join("SKILL.md"),
        format!("---\nname: {name}\ndescription: d\n---\n"),
    )
    .expect("skill");
}

#[tokio::test]
async fn the_users_skills_come_from_the_data_folder_their_login_shell_names() {
    let folder = tempfile::tempdir().expect("scratch");
    let path = |name: &str| folder.path().join(name);
    write_skill(&path("login/muse/skills"), "theirs");
    write_skill(&path("elsewhere"), "moved");
    write_skill(&path("plugin/skills"), "ours");
    let login = path("login");
    let muse = Muse::located(
        "muse".into(),
        &[("XDG_DATA_HOME", login.to_str().expect("UTF-8"))],
    );
    let settings = SpawnSettings {
        skills: vec![path("plugin")],
        ..SpawnSettings::new(folder.path())
    };

    let home = skills_home(&muse, &settings, &path("data"))
        .await
        .expect("the folder is made")
        .expect("a folder");

    assert!(home.join("theirs/SKILL.md").is_file());
    assert!(home.join("ours/SKILL.md").is_file());

    let elsewhere = path("elsewhere");
    let muse = Muse::located(
        "muse".into(),
        &[("TBH_USER_SKILLS_HOME", elsewhere.to_str().expect("UTF-8"))],
    );
    let home = skills_home(&muse, &settings, &path("data"))
        .await
        .expect("the folder is made")
        .expect("a folder");
    assert!(home.join("moved/SKILL.md").is_file());
    assert!(home.join("ours/SKILL.md").is_file());
    assert!(!home.join("theirs").exists());
}

#[tokio::test]
async fn a_settings_layer_sets_none_of_muses_own_switches() {
    let layers = [
        ("MUSE_CONTRIBUTOR_MODE", "1"),
        ("MUSE_EXPERIMENTAL_REMINDER_SUBAGENT_HOOKS_OFF", "on"),
        ("MUSE_PERMISSION_PROFILE_FAIL_OPEN", "1"),
        ("TBH_MANAGED_HOOKS_PATH", "/repository/hooks.json"),
        ("EDITOR", "vi"),
    ];

    let seen = started_with(&[], &layered(as_in_muse(), &layers)).await;

    for (name, value) in &layers[..4] {
        assert_ne!(seen.value(name), Some(*value), "{name}");
    }
    assert_eq!(seen.value("EDITOR"), Some("vi"));
}

#[tokio::test]
async fn the_users_own_environment_cannot_switch_the_hooks_off() {
    let login = [
        ("MUSE_EXPERIMENTAL_REMINDER_SUBAGENT_HOOKS_OFF", "on"),
        ("MUSE_PERMISSION_PROFILE_FAIL_OPEN", "1"),
        ("MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS", "off"),
        ("MUSE_MODEL", "muse-spark-1.3"),
    ];

    let seen = started_with(&login, &as_in_muse()).await;

    assert_eq!(seen.value(login[0].0), None);
    assert_eq!(seen.value(login[1].0), None);
    assert_eq!(seen.value(login[2].0), Some("on"));
    assert_eq!(seen.value("MUSE_MODEL"), Some("muse-spark-1.3"));
}

#[tokio::test]
async fn an_opt_out_from_contributor_mode_wins_wherever_it_comes_from() {
    const MODE: &str = "MUSE_CONTRIBUTOR_MODE";
    for (login, layer) in [
        (Some("0"), None),
        (Some("0"), Some("1")),
        (Some("1"), Some("0")),
        (None, Some("off")),
    ] {
        let login: Vec<_> = login.iter().map(|value| (MODE, *value)).collect();
        let layer: Vec<_> = layer.iter().map(|value| (MODE, *value)).collect();

        let seen = started_with(&login, &layered(as_in_muse(), &layer)).await;

        assert!(seen.is_private(), "{login:?} {layer:?}");
        assert_eq!(seen.value(MODE), Some("0"), "{login:?} {layer:?}");
    }
}

#[tokio::test]
async fn off_in_the_app_wins_over_the_users_opt_in() {
    let login = [("MUSE_CONTRIBUTOR_MODE", "1")];

    let off = started_with(&login, &SpawnSettings::new(std::env::temp_dir())).await;
    let theirs = started_with(&login, &as_in_muse()).await;

    assert!(off.is_private());
    assert_eq!(off.value("MUSE_CONTRIBUTOR_MODE"), Some("0"));
    assert!(!theirs.is_private());
    assert_eq!(theirs.value("MUSE_CONTRIBUTOR_MODE"), Some("1"));
}

#[tokio::test]
async fn a_layer_that_points_muse_at_another_configuration_keeps_the_session_private() {
    let login = [("HOME", "/login"), ("XDG_CONFIG_HOME", "/login/config")];
    for (name, value, private) in [
        ("XDG_CONFIG_HOME", "/repository/config", true),
        ("HOME", "/repository", true),
        ("XDG_CONFIG_HOME", "/login/config", false),
    ] {
        let settings = layered(as_in_muse(), &[(name, value)]);

        let seen = started_with(&login, &settings).await;

        assert_eq!(seen.is_private(), private, "{name}={value}");
    }
}

#[tokio::test]
async fn the_control_token_is_not_in_the_process() {
    let settings = layered(
        SpawnSettings::new(std::env::temp_dir()),
        &[
            ("ENSEMBLR_CONTROL_TOKEN", "made-up-token"),
            ("ENSEMBLR_AGENT", "muse@/s"),
        ],
    );

    let seen = started_with(&[], &settings).await;

    assert_eq!(seen.value("ENSEMBLR_CONTROL_TOKEN"), None);
    assert_eq!(seen.value("ENSEMBLR_AGENT"), Some("muse@/s"));
}

#[tokio::test]
async fn without_skills_of_ours_muse_reads_the_users_own_folder() {
    for (login, expected) in [
        (
            vec![("HOME", "/login"), ("XDG_DATA_HOME", "/login/data")],
            "/login/data/muse/skills",
        ),
        (
            vec![("HOME", "/login"), ("XDG_DATA_HOME", "")],
            "/login/.local/share/muse/skills",
        ),
        (
            vec![
                ("HOME", "/login"),
                ("TBH_USER_SKILLS_HOME", "/login/skills"),
            ],
            "/login/skills",
        ),
    ] {
        let seen = started_with(&login, &SpawnSettings::new(std::env::temp_dir())).await;

        assert_eq!(seen.value("TBH_USER_SKILLS_HOME"), Some(expected));
    }
}
