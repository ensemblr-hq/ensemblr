//! A clone's log reaches the client through the socket while it runs:
//! `clone_progress` updates under the `CloneProject` request's own id,
//! all of them before its answer.
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::Client;
use ensemblr_daemon::Daemon;
use support::Fixture;

#[tokio::test]
async fn a_clone_logs_its_command_before_it_answers() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "clone log test")
        .await
        .unwrap();
    let mut lines = Vec::new();

    let project = client
        .clone_project_logged("octocat/demo".to_owned(), None, |line| lines.push(line))
        .await
        .unwrap();

    let destination = fixture.places.repos().join("demo");
    assert!(project.cloned);
    assert_eq!(
        lines.first().map(|line| line.text.clone()),
        Some(format!(
            "gh repo clone octocat/demo {} -- --progress",
            destination.display()
        ))
    );
    // What gh printed crossed the socket, its progress run ending on its
    // last line.
    assert_eq!(
        lines.last().map(|line| (line.text.as_str(), line.open)),
        Some(("Receiving objects: 100% (2/2), done.", false)),
        "{lines:?}"
    );
    assert!(lines.iter().all(|line| !line.problem), "{lines:?}");
    let calls = std::fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(calls.contains("-- --progress"), "{calls}");
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_file_url_opens_the_checkout_in_place_and_odd_schemes_are_refused() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "clone local test")
        .await
        .unwrap();

    let project = client
        .clone_project(format!("file://{}", fixture.root.display()))
        .await
        .unwrap();

    assert!(!project.cloned);
    for refused in [
        "ftp://git.test/a/b",
        "ext::sh -c id",
        "--upload-pack=x",
        "https://u:p@git.test/a/b",
    ] {
        assert!(client.clone_project(refused).await.is_err(), "{refused}");
    }
    daemon.shutdown().await;
}

#[tokio::test]
async fn an_unknown_host_clones_with_plain_git_and_names_the_address_it_ran() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "clone plain git test")
        .await
        .unwrap();
    let mut lines = Vec::new();

    let outcome = client
        .clone_project_logged(
            "ssh://git@127.0.0.1:1/team/demo.git".to_owned(),
            None,
            |line| lines.push(line),
        )
        .await;

    assert!(outcome.is_err());
    assert_eq!(
        lines.first().map(|line| line
            .text
            .starts_with("git clone --progress ssh://git@127.0.0.1:1/team/demo.git")),
        Some(true),
        "{lines:?}"
    );
    daemon.shutdown().await;
}

/// Verifies an explicit GitHub web address clones through authenticated gh.
#[tokio::test]
async fn an_https_github_address_uses_the_signed_in_cli_by_path() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "github URL clone")
        .await
        .unwrap();
    let mut lines = Vec::new();
    client
        .clone_project_logged("https://github.com/octocat/demo.git".into(), None, |line| {
            lines.push(line);
        })
        .await
        .unwrap();
    assert!(
        lines[0].text.starts_with("gh repo clone octocat/demo "),
        "{lines:?}"
    );
    let log = std::fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(log.contains("api user --hostname github.com"), "{log}");
    daemon.shutdown().await;
}

/// Verifies an explicit GitLab web address uses glab's path and host authority.
#[tokio::test]
async fn an_https_gitlab_address_uses_the_signed_in_cli_by_path() {
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    let remote = fixture.glab.join("remotes/team/demo.git");
    std::fs::create_dir_all(remote.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&fixture.origin, &remote).unwrap();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "gitlab URL clone")
        .await
        .unwrap();
    let mut lines = Vec::new();
    client
        .clone_project_logged("https://gitlab.com/team/demo.git".into(), None, |line| {
            lines.push(line);
        })
        .await
        .unwrap();
    assert!(
        lines[0]
            .text
            .starts_with("GITLAB_HOST=gitlab.com glab repo clone team/demo "),
        "{lines:?}"
    );
    daemon.shutdown().await;
}

/// Installs a fake git under `fixture` that records clone operands and clones
/// its local bare repository instead; returns the configured daemon config.
/// Returns an I/O error when writing or marking the fake executable fails.
fn local_clone_git(fixture: &Fixture) -> Result<ensemblr_daemon::Config, std::io::Error> {
    use std::os::unix::fs::PermissionsExt as _;
    let path = fixture.gh.join("clone-git");
    let script = format!(
        r#"#!/bin/sh
if [ "$1" = clone ]; then
    printf '%s\n' "$4" > '{}'
    GIT_ALLOW_PROTOCOL=file exec git clone --quiet '{}' "$5"
fi
exec git "$@"
"#,
        fixture.gh.join("clone-url").display(),
        fixture.origin.display()
    );
    std::fs::write(&path, script)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    let mut config = fixture.config();
    config.git = path;
    Ok(config)
}

/// Verifies unknown, signed-out and missing forge CLIs fall back to git
/// without rewriting explicit SSH users, transports or ports.
#[tokio::test]
async fn plain_git_fallback_preserves_the_original_explicit_url() {
    for (url, missing) in [
        ("ssh://git@unknown.test:2222/team/demo.git", false),
        ("ssh://git@github.com:2222/team/demo.git", false),
        ("https://github.com/team/demo.git", true),
        ("ssh://git@gitlab.com:2222/team/demo.git", false),
        ("https://unknown.test/team/demo.git", false),
    ] {
        let fixture = Fixture::new();
        std::fs::remove_file(fixture.gh.join("login")).unwrap();
        let mut config = local_clone_git(&fixture).unwrap();
        if missing {
            config.gh = fixture.gh.join("missing-gh");
        }
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "fallback URL clone")
            .await
            .unwrap();
        let mut lines = Vec::new();
        client
            .clone_project_logged(url.into(), None, |line| lines.push(line))
            .await
            .unwrap();
        assert!(
            lines[0]
                .text
                .starts_with(&format!("git clone --progress {url} ")),
            "{lines:?}"
        );
        assert_eq!(
            std::fs::read_to_string(fixture.gh.join("clone-url"))
                .unwrap()
                .trim(),
            url
        );
        daemon.shutdown().await;
    }
}
