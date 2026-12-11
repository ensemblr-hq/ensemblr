//! GitLab issue availability through the public daemon request surface.

#[allow(dead_code, reason = "support is shared across test binaries")]
mod support;

use ensemblr_core::forge::Forge;
use ensemblr_protocol::{IntegrationsRequest, IntegrationsResponse, Request, Response};
use support::{Fixture, add_project, git};

/// Disabled GitLab issues produce an empty successful Backlog source.
#[tokio::test]
async fn disabled_gitlab_issues_are_empty_without_failure() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/a/b/c.git",
        ],
    );
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "projects/a%2Fb%2Fc",
        200,
        None,
        r#"{"id":7,"path_with_namespace":"a/b/c","issues_enabled":false}"#,
    );
    let daemon = fixture.open();
    add_project(&daemon, &fixture.root).await;
    let response = daemon
        .request(Request::Integrations(
            IntegrationsRequest::RefreshTrackers { force: true },
        ))
        .await
        .unwrap();
    let Response::Integrations(IntegrationsResponse::Freshness { freshness }) = response else {
        panic!("freshness response");
    };
    assert!(freshness.iter().any(|source| matches!(
        source.source,
        ensemblr_protocol::TrackerSource::Gitlab { .. }
    ) && source.failure.is_none()));
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(!log.contains("/issues"));
    daemon.close();
}

/// A partial upstream descriptor is reread before deciding whether issues are enabled.
#[tokio::test]
async fn upstream_issues_off_uses_full_project_metadata() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/a/b/c.git",
        ],
    );
    std::fs::create_dir_all(fixture.root.join(".ensemblr")).unwrap();
    std::fs::write(
        fixture.root.join(".ensemblr/settings.toml"),
        "[git]\nshow_upstream_issues = true\n",
    )
    .unwrap();
    fixture.write_api(Forge::Gitlab, "GET", "projects/a%2Fb%2Fc", 200, None,
        r#"{"id":7,"path_with_namespace":"a/b/c","forked_from_project":{"id":8,"path_with_namespace":"upstream/c"}}"#);
    fixture.write_api(
        Forge::Gitlab,
        "GET",
        "projects/8",
        200,
        None,
        r#"{"id":8,"path_with_namespace":"upstream/c","issues_enabled":false}"#,
    );
    let daemon = fixture.open();
    add_project(&daemon, &fixture.root).await;
    let response = daemon
        .request(Request::Integrations(
            IntegrationsRequest::RefreshTrackers { force: true },
        ))
        .await
        .unwrap();
    let Response::Integrations(IntegrationsResponse::Freshness { freshness }) = response else {
        panic!("freshness response");
    };
    assert!(freshness.iter().any(|source| matches!(
        source.source,
        ensemblr_protocol::TrackerSource::Gitlab { .. }
    ) && source.failure.is_none()));
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(log.contains("projects/8"));
    assert!(!log.contains("/issues"));
    daemon.close();
}
