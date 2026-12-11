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

/// Verifies a signed-in explicit HTTPS address clones through plain git on
/// the original address, with the CLI as the only credential helper by
/// absolute path and the transport guard set; a shorthand still uses the CLI.
#[tokio::test]
async fn a_signed_in_https_address_runs_plain_git_with_the_cli_credential_helper() {
    use std::os::unix::fs::PermissionsExt as _;
    for (url, helper_cli) in [
        ("https://github.com/octocat/demo.git", "gh"),
        ("https://gitlab.com/team/demo.git", "glab"),
    ] {
        let fixture = Fixture::new();
        std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
        fixture.write_api(
            ensemblr_core::forge::Forge::Gitlab,
            "GET",
            "user",
            200,
            None,
            "{}",
        );
        let path = fixture.gh.join("clone-git");
        let script = format!(
            "#!/bin/sh\ncase \" $* \" in *' clone '*) ;; *) exec git \"$@\" ;; esac\nprintf '%s\\n' \"$*\" > '{}'\nprintf '%s\\n' \"$GIT_ALLOW_PROTOCOL\" > '{}'\nfor last; do :; done\nGIT_ALLOW_PROTOCOL=file exec git clone --quiet '{}' \"$last\"\n",
            fixture.gh.join("git-args").display(),
            fixture.gh.join("git-protocols").display(),
            fixture.origin.display()
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = fixture.config();
        config.git = path;
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "helper clone")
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
        let args = std::fs::read_to_string(fixture.gh.join("git-args")).unwrap();
        assert!(
            args.starts_with(&format!(
                "-c credential.https://{}.helper= -c credential.https://{}.helper=!'/",
                if helper_cli == "gh" {
                    "github.com"
                } else {
                    "gitlab.com"
                },
                if helper_cli == "gh" {
                    "github.com"
                } else {
                    "gitlab.com"
                }
            )),
            "{args}"
        );
        assert!(
            args.contains(&format!("/{helper_cli}' auth git-credential clone")),
            "{args}"
        );
        assert_eq!(
            std::fs::read_to_string(fixture.gh.join("git-protocols"))
                .unwrap()
                .trim(),
            "https:ssh"
        );
        daemon.shutdown().await;
    }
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

/// Verifies unknown, signed-out, signed-in and missing forge CLIs all hand
/// an explicit address to git unchanged: SSH users, transports and ports
/// survive, and a signed-in SSH address gets no credential helper.
#[tokio::test]
async fn plain_git_fallback_preserves_the_original_explicit_url() {
    for (url, signed_in, missing) in [
        ("ssh://git@unknown.test:2222/team/demo.git", false, false),
        ("ssh://git@github.com:2222/team/demo.git", false, false),
        ("git@github.com:team/demo.git", false, false),
        ("ssh://git@gitlab.com:2222/team/demo.git", false, false),
        ("https://github.com/team/demo.git", false, true),
        ("https://unknown.test/team/demo.git", false, false),
        ("ssh://git@github.com:2222/team/demo.git", true, false),
        ("git@github.com:team/demo.git", true, false),
        ("ssh://git@gitlab.com:2222/team/demo.git", true, false),
        ("git@gitlab.com:team/demo.git", true, false),
    ] {
        let fixture = Fixture::new();
        if signed_in {
            std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
            fixture.write_api(
                ensemblr_core::forge::Forge::Gitlab,
                "GET",
                "user",
                200,
                None,
                "{}",
            );
        } else {
            std::fs::remove_file(fixture.gh.join("login")).unwrap();
        }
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
            "{url} signed_in={signed_in}: {lines:?}"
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

/// Verifies shorthands and explicit host/path requests use the signed-in CLI by path.
#[tokio::test]
async fn a_shorthand_uses_the_signed_in_cli_by_path() {
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    fixture.write_api(
        ensemblr_core::forge::Forge::Gitlab,
        "GET",
        "user",
        200,
        None,
        "{}",
    );
    let remote = fixture.glab.join("remotes/team/gitlab-demo.git");
    std::fs::create_dir_all(remote.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&fixture.origin, &remote).unwrap();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "shorthand clone")
        .await
        .unwrap();
    let mut lines = Vec::new();
    client
        .clone_project_logged("octocat/demo".into(), None, |line| lines.push(line))
        .await
        .unwrap();
    assert!(
        lines[0].text.starts_with("gh repo clone octocat/demo "),
        "{lines:?}"
    );
    lines.clear();
    client
        .clone_hosted_project_logged(
            "gitlab.com".into(),
            "team/gitlab-demo".into(),
            None,
            |line| {
                lines.push(line);
            },
        )
        .await
        .unwrap();
    assert!(
        lines[0]
            .text
            .starts_with("GITLAB_HOST=gitlab.com glab repo clone team/gitlab-demo "),
        "{lines:?}"
    );
    daemon.shutdown().await;
}
