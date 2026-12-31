//! The environment `muse serve` starts with, printed by a program standing in
//! for it.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_harness::{SpawnSettings, Wrapper};
use tokio::io::AsyncReadExt;

use super::super::{skills_home, start_process};
use crate::muse::Muse;
use crate::session::MuseBackend;

/// A program in `folder` that prints its environment, whatever it is told.
fn printer(folder: &Path) -> PathBuf {
    let program = folder.join("muse");
    fs::write(&program, "#!/bin/sh\nexec /usr/bin/env\n").expect("program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
    program
}

/// The variables a process gets when the user's login shell has `login` and the
/// session's `settings` name the rest.
async fn started_with(login: &[(&str, &str)], settings: &SpawnSettings) -> HashMap<String, String> {
    let folder = tempfile::tempdir().expect("scratch");
    let backend = MuseBackend::new(
        Muse::located(printer(folder.path()), login),
        folder.path().join("data"),
    );
    let (_process, mut stdout, _) =
        start_process(&backend, settings, Path::new("/private"), None, &[])
            .await
            .expect("the program runs");
    let mut printed = String::new();
    stdout
        .read_to_string(&mut printed)
        .await
        .expect("its environment");
    printed
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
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
    let mut settings = wrapped(&[
        ("FROM_BOTH", "wrapper"),
        ("MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL", "on"),
    ]);
    settings.environment = vec![
        ("CLEANED".into(), None),
        ("OVERRIDDEN".into(), Some("caller".into())),
    ];

    let seen = started_with(&login, &settings).await;

    let value = |name: &str| seen.get(name).map(String::as_str);
    assert_eq!(value("XDG_CONFIG_HOME"), Some("/login/config"));
    assert_eq!(value("XDG_DATA_HOME"), Some("/private"));
    assert_eq!(value("FROM_BOTH"), Some("wrapper"));
    assert_eq!(value("CLEANED"), None);
    assert_eq!(value("OVERRIDDEN"), Some("caller"));
    assert_eq!(
        value("MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL"),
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
}
