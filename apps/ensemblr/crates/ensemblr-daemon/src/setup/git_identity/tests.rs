//! `gh auth setup-git` and the git identity, on a temp `GIT_CONFIG_GLOBAL`
//! with a fake `gh`: the user's real `~/.gitconfig` is never read or written.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ensemblr_core::paths::Places;

use super::after_sign_in;
use crate::config::Config;

struct World {
    dir: tempfile::TempDir,
    config: Config,
}

impl World {
    /// A fake `gh` whose account has `name` (JSON text) and id 4242.
    fn new(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let body = format!(
            r#"#!/bin/sh
case "$1 $2" in
  "auth setup-git") git config --global credential.https://github.com.helper '!gh auth git-credential' ;;
  "api user") printf '{{"login":"octocat","id":4242,"name":{name}}}' ;;
  *) exit 2 ;;
esac
"#
        );
        std::fs::write(&gh, body).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config =
            Config::new(Places::under(&dir.path().join("dirs"))).without_file_watching();
        config.gh = gh;
        config.git_env = vec![(
            "GIT_CONFIG_GLOBAL".into(),
            dir.path().join("gitconfig").into(),
        )];
        Self { dir, config }
    }

    fn gitconfig(&self) -> PathBuf {
        self.dir.path().join("gitconfig")
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .env("GIT_CONFIG_GLOBAL", self.gitconfig())
            .arg("config")
            .arg("--global")
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }
}

#[tokio::test]
async fn setup_git_runs_and_an_empty_identity_gets_the_accounts() {
    let world = World::new(r#""The Octocat""#);

    after_sign_in(&world.config).await.unwrap();

    assert!(
        world
            .git(&["--get", "credential.https://github.com.helper"])
            .contains("gh auth git-credential")
    );
    assert_eq!(world.git(&["--get", "user.name"]), "The Octocat");
    assert_eq!(
        world.git(&["--get", "user.email"]),
        "4242+octocat@users.noreply.github.com"
    );
}

#[tokio::test]
async fn an_account_without_a_name_uses_its_login() {
    let world = World::new("null");

    after_sign_in(&world.config).await.unwrap();

    assert_eq!(world.git(&["--get", "user.name"]), "octocat");
}

#[tokio::test]
async fn a_value_the_user_had_is_never_overwritten() {
    for set in [["user.name", "Ada"], ["user.email", "ada@example.com"]] {
        let world = World::new(r#""The Octocat""#);
        world.git(&set);

        after_sign_in(&world.config).await.unwrap();

        let (kept, other) = if set[0] == "user.name" {
            ("user.name", "user.email")
        } else {
            ("user.email", "user.name")
        };
        assert_eq!(world.git(&["--get", kept]), set[1]);
        assert_eq!(
            world.git(&["--get", other]),
            "",
            "the other one stays unset"
        );
    }
}

#[tokio::test]
async fn an_identity_in_an_included_file_is_never_overridden() {
    for header in ["include"] {
        let world = World::new(r#""The Octocat""#);
        let included = world.dir.path().join("identity");
        std::fs::write(
            &included,
            "[user]\n\tname = Ada\n\temail = ada@example.com\n",
        )
        .unwrap();
        let path = included.display();
        std::fs::write(world.gitconfig(), format!("[{header}]\n\tpath = {path}\n")).unwrap();

        after_sign_in(&world.config).await.unwrap();

        let config = std::fs::read_to_string(world.gitconfig()).unwrap();
        assert!(!config.contains("noreply"), "{config}");
        assert!(!config.contains("[user]"), "{config}");
    }
}

#[tokio::test]
async fn an_include_if_with_nothing_readable_fails_with_a_note() {
    let world = World::new(r#""The Octocat""#);
    let included = world.dir.path().join("identity");
    std::fs::write(&included, "[user]\n\tname = Ada\n").unwrap();
    let config = format!(
        "[includeIf \"gitdir:/somewhere/else/\"]\n\tpath = {}\n",
        included.display()
    );
    std::fs::write(world.gitconfig(), config).unwrap();

    let problem = after_sign_in(&world.config).await.unwrap_err();

    assert!(problem.contains("includes other files"), "{problem}");
    assert!(
        !std::fs::read_to_string(world.gitconfig())
            .unwrap()
            .contains("noreply")
    );
}

#[tokio::test]
async fn a_failing_setup_git_says_so() {
    let mut world = World::new("null");
    world.config.gh = Path::new("/nonexistent/gh").to_owned();

    let problem = after_sign_in(&world.config).await.unwrap_err();

    assert!(problem.contains("gh"), "{problem}");
}
