//! Quick start reads GitLab namespaces through the public request surface.

use crate::support::Fixture;
use ensemblr_core::forge::Forge;
use ensemblr_protocol::settings::{ForgeOwnerKind, SettingsRequest, SettingsResponse};
use ensemblr_protocol::{Failure, Request, Response, ReviewFailure};

/// The GitLab user namespace is offered when no groups are returned.
#[tokio::test]
async fn the_user_namespace_is_available_without_groups() {
    let fixture = Fixture::new();
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "user",
        200,
        None,
        r#"{"username":"ann","name":"Ann"}"#,
    );
    fixture.write_api(Forge::Gitlab, "GET", "groups", 200, None, "[]");
    fixture.write_api(Forge::Gitlab, "GET", "namespaces", 200, None, "[]");
    let daemon = fixture.open();
    let answer = daemon
        .request(Request::Settings(SettingsRequest::ListForgeOwners {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
        }))
        .await
        .unwrap();
    let Response::Settings(SettingsResponse::ForgeOwners { owners, last }) = answer else {
        panic!("owners response");
    };
    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].path, "ann");
    assert_eq!(owners[0].kind, ForgeOwnerKind::User);
    assert_eq!(last, None);
    daemon.close();
}

/// A signed-out host is answered with the sign-in repair, not a bare failure.
#[tokio::test]
async fn a_signed_out_host_asks_for_a_sign_in() {
    let fixture = Fixture::new();
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "user",
        401,
        None,
        r#"{"message":"401 Unauthorized"}"#,
    );
    let daemon = fixture.open();

    let answer = daemon
        .request(Request::Settings(SettingsRequest::ListForgeOwners {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
        }))
        .await;

    assert_eq!(
        answer,
        Err(Failure::Review(ReviewFailure::GlabNotAuthenticated {
            host: "gitlab.com".to_owned()
        }))
    );
    daemon.close();
}

/// Group permissions control the picker and a private project publishes into the allowed namespace.
#[tokio::test]
async fn a_group_owner_can_publish_privately_while_a_developer_is_blocked() {
    use crate::support::git_out;
    use ensemblr_protocol::settings::{ForgeTarget, OwnerBlock};

    let fixture = Fixture::new();
    let (remote, remote_url) = group_remote(&fixture).unwrap();
    let daemon = fixture.open();
    let request = || {
        Request::Settings(SettingsRequest::ListForgeOwners {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
        })
    };
    let Response::Settings(SettingsResponse::ForgeOwners { owners, .. }) =
        daemon.request(request()).await.unwrap()
    else {
        panic!("owners response");
    };
    let allowed = owners
        .iter()
        .find(|owner| owner.path == "team/sub")
        .unwrap();
    assert_eq!(allowed.kind, ForgeOwnerKind::Group);
    assert_eq!(allowed.blocked, None);
    assert_eq!(
        owners
            .iter()
            .find(|owner| owner.path == "locked")
            .unwrap()
            .blocked,
        Some(OwnerBlock::OwnersOnly)
    );
    assert_eq!(
        owners
            .iter()
            .find(|owner| owner.path == "restricted")
            .unwrap()
            .blocked,
        Some(OwnerBlock::OwnersOnly)
    );

    let parent = fixture.temp.path().join("quick-start");
    let result = daemon
        .request(Request::Settings(SettingsRequest::CreateProject {
            name: "group-project".to_owned(),
            parent: Some(parent.clone()),
            owner: Some("team/sub".to_owned()),
            forge: Some(ForgeTarget {
                forge: Forge::Gitlab,
                host: "gitlab.com".to_owned(),
            }),
        }))
        .await
        .unwrap();
    let Response::Settings(SettingsResponse::ProjectCreated { notices, .. }) = result else {
        panic!("project created response");
    };
    assert!(notices.is_empty(), "{notices:?}");
    let checkout = parent.join("group-project");
    let local_head = git_out(&checkout, &["rev-parse", "HEAD"]);
    assert_eq!(
        git_out(&remote, &["rev-parse", "refs/heads/master"]),
        local_head
    );
    assert_eq!(
        git_out(&checkout, &["remote", "get-url", "origin"]),
        remote_url
    );
    assert_eq!(
        git_out(&checkout, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/master"
    );
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    let publish = log
        .lines()
        .find(|line| line.contains("--method POST") && line.ends_with(" projects"))
        .unwrap();
    assert!(publish.contains("-f namespace_id=81"), "{publish}");
    assert!(publish.contains("-f visibility=private"), "{publish}");
    assert!(
        publish.contains("-f initialize_with_readme=false"),
        "{publish}"
    );
    assert!(publish.contains("-f path=group-project"), "{publish}");
    let Response::Settings(SettingsResponse::ForgeOwners { last, .. }) =
        daemon.request(request()).await.unwrap()
    else {
        panic!("owners response");
    };
    assert_eq!(last.as_deref(), Some("team/sub"));
    daemon.close();
}

/// Configures `fixture`'s allowed and blocked groups and returns a local bare
/// remote and its URL for verifying private publishing without a live write.
/// Returns an error when the fixture path cannot form a file URL.
fn group_remote(fixture: &Fixture) -> Result<(std::path::PathBuf, String), ()> {
    use crate::support::{git, path};
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "user",
        200,
        None,
        r#"{"id":7,"username":"ann","name":"Ann"}"#,
    );
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "namespaces",
        200,
        None,
        r#"[{"id":81,"kind":"group","full_path":"team/sub","name":"Subgroup"}]"#,
    );
    fixture.write_api(Forge::Gitlab, "GET", "groups", 200, None,
        r#"[{"full_path":"team/sub","name":"Subgroup","project_creation_level":"maintainer"},{"full_path":"restricted","name":"Restricted","project_creation_level":"maintainer"},{"full_path":"locked","name":"Locked","project_creation_level":"noone"}]"#);
    for suffix in ["groups.min40", "groups.min50"] {
        fixture.write_api(
            Forge::Gitlab,
            "GET",
            suffix,
            200,
            None,
            r#"[{"full_path":"team/sub"},{"full_path":"locked"}]"#,
        );
    }
    let remote = fixture.temp.path().join("published.git");
    git(
        fixture.temp.path(),
        &["init", "--quiet", "--bare", path(&remote)],
    );
    let remote_url = url::Url::from_file_path(&remote)?.to_string();
    let created =
        serde_json::json!({"id":91,"ssh_url_to_repo":remote_url,"http_url_to_repo":remote_url});
    fixture.write_api(
        Forge::Gitlab,
        "POST",
        "projects",
        201,
        None,
        &created.to_string(),
    );
    Ok((remote, remote_url))
}
