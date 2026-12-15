//! GitLab avatars through the public request surface, with the fake `glab`
//! answering the API (ADR 0246).

#[allow(dead_code, reason = "support is shared across test binaries")]
mod support;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ensemblr_core::forge::Forge;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{SettingsRequest, SettingsResponse};
use ensemblr_protocol::{Failure, Request, Response};
use support::Fixture;

/// The project's own picture, as the fake `glab` prints it.
const PROJECT_PICTURE: &str = "GIF89a project";

/// The group's picture, as the fake `glab` prints it.
const GROUP_PICTURE: &str = "GIF89a group";

/// A Project with a picture of its own, in a group that has one too.
const WITH_OWN: &str = r#"{"avatar_url":"https://127.0.0.1:1/uploads/p.png","namespace":{"kind":"group","full_path":"g/sub","avatar_url":"https://127.0.0.1:1/uploads/g.png"}}"#;

/// A Project without a picture, in a group that has one.
const WITH_GROUP: &str = r#"{"avatar_url":null,"namespace":{"kind":"group","full_path":"g/sub","avatar_url":"https://127.0.0.1:1/uploads/g.png"}}"#;

/// A Project with a picture of its own, in a group without one.
const OWN_ONLY: &str = r#"{"avatar_url":"https://127.0.0.1:1/uploads/p.png","namespace":{"kind":"group","full_path":"g/sub","avatar_url":null}}"#;

/// A Project and its group without pictures.
const WITH_NONE: &str =
    r#"{"avatar_url":null,"namespace":{"kind":"group","full_path":"g/sub","avatar_url":null}}"#;

/// The group `g/sub`, which has a picture.
const GROUP: &str = r#"{"avatar_url":"https://127.0.0.1:1/uploads/g.png"}"#;

/// Asks for the avatar of the Project `g/sub/p` on gitlab.com.
async fn project_avatar(daemon: &InProcess) -> Option<PathBuf> {
    ask(
        daemon,
        SettingsRequest::ForgeProjectAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            path: "g/sub/p".to_owned(),
        },
    )
    .await
}

/// Sends `request` and unwraps the `GhAvatar` it is answered with.
async fn ask(daemon: &InProcess, request: SettingsRequest) -> Option<PathBuf> {
    match daemon.request(Request::Settings(request)).await {
        Ok(Response::Settings(SettingsResponse::GhAvatar { path })) => path,
        other => panic!("not an avatar answer: {other:?}"),
    }
}

/// Asks for the avatar of the owner `g/sub` on gitlab.com.
async fn group_avatar(daemon: &InProcess) -> Option<PathBuf> {
    ask(
        daemon,
        SettingsRequest::ForgeAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            owner: "g/sub".to_owned(),
        },
    )
    .await
}

/// How many files the GitLab avatar cache holds.
fn cached_files(fixture: &Fixture) -> usize {
    std::fs::read_dir(fixture.places.data_dir.join("cache/avatars/gitlab"))
        .map_or(0, Iterator::count)
}

/// How many `api` calls the fake `glab` has logged.
fn api_calls(fixture: &Fixture) -> usize {
    std::fs::read_to_string(fixture.glab.join("log"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("api "))
        .count()
}

/// Makes `path`'s file look `hours` old.
fn age(path: &std::path::Path, hours: u64) {
    let aged = std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(SystemTime::now() - Duration::from_secs(hours * 3600)));
    assert!(aged.is_ok(), "{aged:?}");
}

#[tokio::test]
async fn a_project_shows_its_own_picture_read_through_glab() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();

    let path = project_avatar(&daemon).await.unwrap();

    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .starts_with(PROJECT_PICTURE)
    );
    daemon.close();
}

#[tokio::test]
async fn a_project_without_a_picture_shows_its_groups() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_GROUP);
    fixture.gitlab_get("groups/g%2Fsub", GROUP);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();
    let path = project_avatar(&daemon).await.unwrap();
    assert_eq!(Some(path.clone()), group_avatar(&daemon).await);
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .starts_with(GROUP_PICTURE)
    );
    assert_eq!(cached_files(&fixture), 1);
    daemon.close();
}

#[tokio::test]
async fn an_own_picture_that_cannot_be_read_shows_the_groups_and_leaves_no_project_file() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("groups/g%2Fsub", GROUP);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();
    let path = project_avatar(&daemon).await.unwrap();
    assert_eq!(Some(path.clone()), group_avatar(&daemon).await);
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .starts_with(GROUP_PICTURE)
    );
    assert_eq!(cached_files(&fixture), 1);
    daemon.close();
}

#[tokio::test]
async fn an_own_picture_that_becomes_readable_is_saved_on_the_next_request() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("groups/g%2Fsub", GROUP);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();
    let fallback = project_avatar(&daemon).await.unwrap();
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    let own = project_avatar(&daemon).await.unwrap();
    assert_ne!(own, fallback);
    assert!(
        std::fs::read_to_string(own)
            .unwrap()
            .starts_with(PROJECT_PICTURE)
    );
    assert_eq!(cached_files(&fixture), 2);
    daemon.close();
}

#[tokio::test]
async fn a_stale_group_file_is_refreshed_while_the_own_picture_keeps_failing() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("groups/g%2Fsub", GROUP);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();
    let group = project_avatar(&daemon).await.unwrap();
    age(&group, 25);
    fixture.gitlab_get("groups/g%2Fsub/avatar", "GIF89a group renewed");
    let answer = project_avatar(&daemon).await;
    assert_eq!(answer, Some(group.clone()));
    assert!(
        std::fs::read_to_string(group)
            .unwrap()
            .starts_with("GIF89a group renewed")
    );
    assert_eq!(cached_files(&fixture), 1);
    daemon.close();
}

#[tokio::test]
async fn a_project_that_stops_advertising_a_picture_forgets_its_file_and_shows_the_groups() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    fixture.gitlab_get("groups/g%2Fsub", GROUP);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();
    let own = project_avatar(&daemon).await.unwrap();
    age(&own, 25);
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_GROUP);
    let answer = project_avatar(&daemon).await.unwrap();
    assert_ne!(answer, own);
    assert!(!own.exists());
    assert!(
        std::fs::read_to_string(answer)
            .unwrap()
            .starts_with(GROUP_PICTURE)
    );
    daemon.close();
}

#[tokio::test]
async fn an_advertised_picture_that_cannot_be_read_keeps_the_stale_file() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", OWN_ONLY);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    let daemon = fixture.open();
    let saved = project_avatar(&daemon).await.unwrap();
    age(&saved, 25);
    for extension in ["json", "status"] {
        std::fs::remove_file(
            fixture
                .glab
                .join(format!("api/GET/projects_g%2Fsub%2Fp_avatar.{extension}")),
        )
        .unwrap();
    }

    let answer = project_avatar(&daemon).await;

    assert_eq!(answer, Some(saved.clone()));
    assert!(saved.is_file());
    daemon.close();
}

#[tokio::test]
async fn a_kept_own_picture_is_not_replaced_by_the_groups_when_its_refresh_fails() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();
    let saved = project_avatar(&daemon).await.unwrap();
    age(&saved, 25);
    let before = std::fs::metadata(&saved).unwrap().modified().unwrap();
    for extension in ["json", "status"] {
        std::fs::remove_file(
            fixture
                .glab
                .join(format!("api/GET/projects_g%2Fsub%2Fp_avatar.{extension}")),
        )
        .unwrap();
    }

    let answer = project_avatar(&daemon).await;

    assert_eq!(answer, Some(saved.clone()));
    assert!(
        std::fs::read_to_string(&saved)
            .unwrap()
            .starts_with(PROJECT_PICTURE)
    );
    assert_eq!(
        std::fs::metadata(&saved).unwrap().modified().unwrap(),
        before
    );
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(!log.contains("groups/g%2Fsub/avatar"), "{log}");
    daemon.close();
}

#[tokio::test]
async fn a_fresh_cached_picture_makes_no_glab_call() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    let daemon = fixture.open();
    let first = project_avatar(&daemon).await.unwrap();
    let calls = api_calls(&fixture);
    assert!(calls > 0);

    let second = project_avatar(&daemon).await.unwrap();

    assert_eq!(second, first);
    assert_eq!(api_calls(&fixture), calls);
    daemon.close();
}

#[tokio::test]
async fn no_picture_anywhere_removes_the_stale_file() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    let daemon = fixture.open();
    let saved = project_avatar(&daemon).await.unwrap();
    age(&saved, 25);
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_NONE);

    let answer = project_avatar(&daemon).await;

    assert_eq!(answer, None);
    assert!(!saved.exists());
    daemon.close();
}

#[tokio::test]
async fn a_failed_request_keeps_the_stale_file() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub%2Fp", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub%2Fp/avatar", PROJECT_PICTURE);
    let daemon = fixture.open();
    let saved = project_avatar(&daemon).await.unwrap();
    age(&saved, 25);
    for extension in ["json", "status"] {
        std::fs::remove_file(
            fixture
                .glab
                .join(format!("api/GET/projects_g%2Fsub%2Fp.{extension}")),
        )
        .unwrap();
    }

    let answer = project_avatar(&daemon).await;

    assert_eq!(answer, Some(saved.clone()));
    assert!(saved.is_file());
    daemon.close();
}

#[tokio::test]
async fn a_project_and_a_subgroup_with_one_path_keep_their_own_pictures() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fsub", WITH_OWN);
    fixture.gitlab_get("projects/g%2Fsub/avatar", PROJECT_PICTURE);
    fixture.gitlab_get(
        "groups/g%2Fsub",
        r#"{"avatar_url":"https://127.0.0.1:1/uploads/g.png"}"#,
    );
    fixture.gitlab_get("groups/g%2Fsub/avatar", GROUP_PICTURE);
    let daemon = fixture.open();

    let project = ask(
        &daemon,
        SettingsRequest::ForgeProjectAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            path: "g/sub".to_owned(),
        },
    )
    .await
    .unwrap();
    let owner = ask(
        &daemon,
        SettingsRequest::ForgeAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            owner: "g/sub".to_owned(),
        },
    )
    .await
    .unwrap();

    assert_ne!(project, owner);
    assert!(
        std::fs::read_to_string(project)
            .unwrap()
            .starts_with(PROJECT_PICTURE)
    );
    assert!(
        std::fs::read_to_string(owner)
            .unwrap()
            .starts_with(GROUP_PICTURE)
    );
    daemon.close();
}

/// A Project moved to the group `new/ns`, answered under its old path.
const TRANSFERRED: &str = r#"{"avatar_url":null,"namespace":{"kind":"group","full_path":"new/ns","avatar_url":"https://127.0.0.1:1/uploads/n.png"}}"#;

/// A Project moved to the user `dev`, answered under its old path.
const IN_USER_NAMESPACE: &str = r#"{"avatar_url":null,"namespace":{"kind":"user","full_path":"dev","avatar_url":"https://127.0.0.1:1/uploads/u.png"}}"#;

/// Asks for the avatar of the Project `g/old/p` on gitlab.com.
async fn old_path_avatar(daemon: &InProcess) -> Option<PathBuf> {
    ask(
        daemon,
        SettingsRequest::ForgeProjectAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            path: "g/old/p".to_owned(),
        },
    )
    .await
}

/// Whether the fake `glab` was asked about an owner (not its picture).
fn asked_about_an_owner(fixture: &Fixture) -> bool {
    std::fs::read_to_string(fixture.glab.join("log"))
        .unwrap_or_default()
        .lines()
        .any(|line| {
            line.starts_with("api ")
                && (line.contains("groups/") || line.contains("users?username="))
                && !line.contains("/avatar")
        })
}

#[tokio::test]
async fn a_transferred_project_shows_the_namespace_its_answer_names() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fold%2Fp", TRANSFERRED);
    fixture.gitlab_get("groups/new%2Fns/avatar", "GIF89a new namespace");
    fixture.gitlab_get("groups/g%2Fold/avatar", "GIF89a old namespace");
    let daemon = fixture.open();

    let path = old_path_avatar(&daemon).await.unwrap();

    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .starts_with("GIF89a new namespace")
    );
    let owner = ask(
        &daemon,
        SettingsRequest::ForgeAvatar {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            owner: "new/ns".to_owned(),
        },
    )
    .await;
    assert_eq!(owner, Some(path));
    assert_eq!(cached_files(&fixture), 1);
    daemon.close();
}

#[tokio::test]
async fn a_fallback_with_the_namespace_in_the_answer_asks_nothing_about_the_owner() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fold%2Fp", TRANSFERRED);
    fixture.gitlab_get("groups/new%2Fns/avatar", GROUP_PICTURE);
    let daemon = fixture.open();

    assert!(old_path_avatar(&daemon).await.is_some());

    assert!(!asked_about_an_owner(&fixture));
    daemon.close();
}

#[tokio::test]
async fn a_user_namespace_in_the_answer_is_fetched_without_an_owner_lookup() {
    let fixture = Fixture::new();
    fixture.gitlab_get("projects/g%2Fold%2Fp", IN_USER_NAMESPACE);
    let daemon = fixture.open();

    assert_eq!(old_path_avatar(&daemon).await, None);

    assert!(!asked_about_an_owner(&fixture));
    daemon.close();
}

#[tokio::test]
async fn a_path_that_isnt_a_path_is_refused_before_any_call() {
    let fixture = Fixture::new();
    let daemon = fixture.open();

    for (forge, path) in [
        (Forge::Gitlab, "../x"),
        (Forge::Gitlab, "a b"),
        (Forge::Github, "../x/y"),
    ] {
        let answer = daemon
            .request(Request::Settings(SettingsRequest::ForgeProjectAvatar {
                forge,
                host: "gitlab.com".to_owned(),
                path: path.to_owned(),
            }))
            .await;
        assert!(
            matches!(answer, Err(Failure::InvalidRequest { .. })),
            "{path}: {answer:?}"
        );
    }
    assert_eq!(api_calls(&fixture), 0);
    daemon.close();
}

#[tokio::test]
async fn a_host_that_isnt_a_bare_host_name_is_refused_before_any_call() {
    let fixture = Fixture::new();
    let daemon = fixture.open();

    for host in ["gitlab.com:8443", "user@gitlab.com", "gitlab.com/x", ""] {
        let answer = daemon
            .request(Request::Settings(SettingsRequest::ForgeProjectAvatar {
                forge: Forge::Gitlab,
                host: host.to_owned(),
                path: "g/p".to_owned(),
            }))
            .await;
        assert!(
            matches!(&answer, Err(Failure::InvalidRequest { field }) if field == "host"),
            "{host}: {answer:?}"
        );
    }
    assert_eq!(api_calls(&fixture), 0);
    daemon.close();
}
