use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ensemblr_core::paths::Places;
use ensemblr_core::setup::TokenSource;
use ensemblr_protocol::{Failure, GlabCommand};

use super::{
    GlabHost, api, api_arguments, auth_status_hosts, host_from_environment, parse_auth_status,
};
use crate::config::Config;

/// The fake `glab` the daemon's tests share.
const FAKE_GLAB: &str = include_str!("../../tests/it/support/fake-glab");

/// Writes `script` as an executable at `program`, which sits in a `bin`
/// folder beside the `glab` state folder the fake keeps its files in.
fn install(program: &Path, script: &str) {
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(program, script).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A config whose `glab` is the fake in `temp`, and whose login shell
/// sets `login`.
fn fake_config(temp: &Path, login: &[(&str, &str)]) -> Config {
    let glab = temp.join("bin/glab");
    install(
        &glab,
        &format!(
            "{}\n{FAKE_GLAB}",
            r#"#!/bin/sh
if [ "$1 $2 $3" = 'config get api_host' ]; then printf '%s\n' "${GITLAB_API_HOST-}"; exit 0; fi
if [ "$1 $2 $3" = 'config get api_protocol' ]; then printf '%s\n' "${GLAB_API_PROTOCOL-}"; exit 0; fi"#
        ),
    );
    fs::create_dir_all(temp.join("glab/api/GET")).unwrap();
    let environment = login
        .iter()
        .map(|(name, value)| ((*name).into(), (*value).into()))
        .collect();
    Config {
        glab,
        ..Config::new(Places::under(&temp.join("dirs"))).without_file_watching()
    }
    .with_login_environment(environment)
}

/// Verifies fake API processes receive tokens only on the login token's authority.
#[tokio::test]
async fn api_tokens_never_cross_authorities() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(
        temp.path(),
        &[
            ("GITLAB_HOST", "gitlab.com"),
            ("GITLAB_TOKEN", "fake-token"),
            ("GITLAB_ACCESS_TOKEN", "fake-access"),
            ("OAUTH_TOKEN", "fake-oauth"),
        ],
    );
    let _answer = api(&config, "other.example", "GET", "user", &[], None).await;
    let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
    for name in super::GITLAB_TOKEN_VARIABLES {
        assert!(!names.lines().any(|line| line == name), "{name} leaked");
    }
    let _answer = api(&config, "GITLAB.COM", "GET", "user", &[], None).await;
    let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
    assert!(names.lines().any(|line| line == "GITLAB_TOKEN"));
    let args = ["auth", "status", "--all", "--output", "json"].map(str::to_owned);
    let _hosts = super::run(&config, &args, super::GLAB_PATIENCE).await;
    let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
    assert!(!names.lines().any(|line| line == "GITLAB_TOKEN"));
}

/// Alias hosts share normalization in discovery and execution; public calls lose private tokens.
#[tokio::test]
async fn uri_alias_tokens_follow_their_authority_and_discovery() {
    for alias in ["GITLAB_URI", "GITLAB_URL", "GL_HOST"] {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(
            temp.path(),
            &[
                (alias, "https://CORP.example:443/gitlab"),
                ("GITLAB_TOKEN", "fake-corp"),
            ],
        );
        assert_eq!(super::environment_hosts(&config)[0].host, "corp.example");
        let _answer = api(&config, "gitlab.com", "GET", "user", &[], None).await;
        assert!(
            !fs::read_to_string(temp.path().join("glab/env"))
                .unwrap()
                .lines()
                .any(|name| name == "GITLAB_TOKEN")
        );
        let _answer = api(&config, "corp.example", "GET", "user", &[], None).await;
        assert!(
            fs::read_to_string(temp.path().join("glab/env"))
                .unwrap()
                .lines()
                .any(|name| name == "GITLAB_TOKEN")
        );
    }
}

/// Disagreeing aliases and API endpoints cannot forward a token in either direction.
#[tokio::test]
async fn conflicting_host_and_api_overrides_withhold_tokens() {
    for pairs in [
        vec![
            ("GITLAB_HOST", "corp.example"),
            ("GITLAB_URI", "other.example"),
        ],
        vec![("GITLAB_HOST", "corp.example"), ("GL_HOST", "gitlab.com")],
        vec![
            ("GITLAB_HOST", "corp.example"),
            ("GITLAB_API_HOST", "gitlab.com"),
        ],
        vec![
            ("GITLAB_HOST", "gitlab.com"),
            ("GITLAB_API_HOST", "corp.example"),
        ],
    ] {
        let temp = tempfile::tempdir().unwrap();
        let mut login = pairs;
        login.push(("GITLAB_TOKEN", "fake-token"));
        let config = fake_config(temp.path(), &login);
        assert_eq!(super::environment_hosts(&config), []);
        for target in ["gitlab.com", "corp.example", "other.example"] {
            let _answer = api(&config, target, "GET", "user", &[], None).await;
            assert!(
                !fs::read_to_string(temp.path().join("glab/env"))
                    .unwrap()
                    .lines()
                    .any(|name| name == "GITLAB_TOKEN")
            );
        }
    }
}

/// Effective config aliases are checked before tokens are added, and accepted paths survive.
#[tokio::test]
async fn configured_api_authority_is_checked_and_subfolders_survive() {
    for (api_host, allowed) in [("other.example", false), ("corp.example/gitlab", true)] {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(
            temp.path(),
            &[
                ("GITLAB_HOST", "corp.example"),
                ("GITLAB_TOKEN", "fake-token"),
            ],
        );
        install(
            &config.glab,
            &format!(
                r#"#!/bin/sh
if [ "$1 $2 $3" = 'config get api_host' ]; then printf '%s\n' '{api_host}'; exit 0; fi
if [ "$1 $2 $3" = 'config get api_protocol' ]; then printf '%s\n' https; exit 0; fi
printf 'HTTP/2 200 OK\r\n\r\n%s|%s' "${{GITLAB_TOKEN-unset}}" "${{GITLAB_API_HOST-configured}}"
"#
            ),
        );
        let answer = api(&config, "corp.example", "GET", "user", &[], None)
            .await
            .unwrap();
        let body = String::from_utf8(answer.body).unwrap();
        assert_eq!(
            body,
            if allowed {
                "fake-token|corp.example/gitlab"
            } else {
                "unset|other.example"
            }
        );
    }
}

/// Clones a nested URL using the configured protocol on its explicit authority.
#[tokio::test]
async fn clone_uses_path_and_preserves_host_port() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(temp.path(), &[]);
    let destination = temp.path().join("clone");
    let _result = super::repo_clone(
        &config,
        "https://gitlab.example.com:8443/group/sub/project",
        &destination,
        &|_| {},
    )
    .await;
    assert_eq!(
        fs::read_to_string(temp.path().join("glab/log")).unwrap(),
        format!(
            "repo clone group/sub/project {} -- --progress\n",
            destination.display()
        )
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("glab/clone-host")).unwrap(),
        "gitlab.example.com:8443\n"
    );
}

/// Unconfigured self-managed hosts keep environment tokens and ports through API and clone.
#[tokio::test]
async fn unset_api_host_preserves_self_managed_tokens_and_port() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(
        temp.path(),
        &[
            ("GITLAB_HOST", "corp.example:8443"),
            ("GITLAB_TOKEN", "synthetic"),
        ],
    );
    let _answer = api(&config, "corp.example:8443", "GET", "user", &[], None).await;
    assert!(
        fs::read_to_string(temp.path().join("glab/env"))
            .unwrap()
            .lines()
            .any(|name| name == "GITLAB_TOKEN")
    );
    assert!(
        !fs::read_to_string(temp.path().join("glab/log"))
            .unwrap()
            .contains("--hostname")
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("glab/clone-host"))
            .unwrap()
            .trim(),
        "corp.example:8443"
    );
    let _cloned = super::repo_clone(
        &config,
        "https://corp.example:8443/group/repo",
        &temp.path().join("clone"),
        &|_| {},
    )
    .await;
    assert!(
        fs::read_to_string(temp.path().join("glab/env"))
            .unwrap()
            .lines()
            .any(|name| name == "GITLAB_TOKEN")
    );
    let helper = fs::read_to_string(temp.path().join("glab/clone-config")).unwrap();
    assert!(helper.starts_with("2\ncredential.https://corp.example:8443.helper\n\ncredential.https://corp.example:8443.helper\n!"));
    assert!(helper.contains(" auth git-credential"));
}

/// A host entry with a user and a stored token.
fn stored(host: &str, user: &str) -> GlabHost {
    GlabHost {
        host: host.to_owned(),
        user: Some(user.to_owned()),
        source: TokenSource::Stored,
    }
}

#[test]
fn a_hosts_map_of_entry_lists_gives_each_host_with_its_user() {
    let json = br#"{"hosts":{"gitlab.com":[{"state":"success","active":true,"token_source":"keyring","user":"ann","extra":1}],
        "git.example.org":[{"state":"success","user":"bob","token_source":"GITLAB_TOKEN"}]}}"#;

    let hosts = parse_auth_status(json);

    assert_eq!(
        hosts,
        vec![
            stored("gitlab.com", "ann"),
            GlabHost {
                host: "git.example.org".into(),
                user: Some("bob".into()),
                source: TokenSource::Environment {
                    variable: "GITLAB_TOKEN".into()
                },
            },
        ]
    );
}

/// Verifies the observed host array excludes failed accounts.
#[test]
fn the_real_glab_shape_excludes_failed_accounts() {
    let json = br#"{"hosts":[{"host":"gitlab.com","state":"success","user":"ann","token_source":"environment","git_protocol":"ssh"},{"host":"git.corp","state":"error","error":"401"}]}"#;
    assert_eq!(parse_auth_status(json), vec![stored("gitlab.com", "ann")]);
}

/// Verifies a successful default host reports the adopted token source.
#[tokio::test]
async fn an_environment_token_defaults_to_gitlab_com_and_names_its_source() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(temp.path(), &[("GITLAB_TOKEN", "glpat-secret")]);
    fs::write(
        temp.path().join("glab/api/GET/user.json"),
        r#"{"username":"ann"}"#,
    )
    .unwrap();
    fs::write(
        temp.path().join("glab/auth-status.json"),
        r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"ann","token_source":"environment"}]}"#,
    ).unwrap();
    let hosts = auth_status_hosts(&config).await;
    assert_eq!(hosts.len(), 1);
    assert_eq!(hosts[0].user.as_deref(), Some("ann"));
    assert_eq!(
        hosts[0].source,
        TokenSource::Environment {
            variable: "GITLAB_TOKEN".into()
        }
    );
}

#[test]
fn a_list_of_entries_that_name_their_host_parses() {
    let json = br#"[{"host":"gitlab.com","user":"ann"},{"hostname":"gl.corp","username":"bob"},
        {"host":"gitlab.com","user":"again"}]"#;

    assert_eq!(
        parse_auth_status(json),
        vec![stored("gitlab.com", "ann"), stored("gl.corp", "bob")]
    );
}

#[test]
fn output_that_is_not_json_or_has_no_hosts_gives_an_empty_list() {
    assert_eq!(
        parse_auth_status(b"gitlab.com\n  Logged in as ann").len(),
        0
    );
    assert_eq!(parse_auth_status(b"").len(), 0);
    assert_eq!(parse_auth_status(br#"{"hosts":{}}"#).len(), 0);
    assert_eq!(
        parse_auth_status(br#"{"version":"1.0","count":2}"#).len(),
        0
    );
}

#[test]
fn gitlab_host_names_a_plain_host_with_or_without_a_scheme() {
    let plain = host_from_environment("gl.corp", None).unwrap();

    assert_eq!(plain.host, "gl.corp");
    assert_eq!(plain.user, None);
    assert_eq!(plain.source, TokenSource::Stored);
    assert_eq!(
        host_from_environment(" https://gl.corp/ ", Some("GITLAB_TOKEN"))
            .unwrap()
            .source,
        TokenSource::Environment {
            variable: "GITLAB_TOKEN".into()
        }
    );
    assert_eq!(host_from_environment("", None), None);
    assert_eq!(host_from_environment("https://", None), None);
}

#[test]
fn an_api_call_passes_fields_and_the_etag_as_separate_arguments() {
    let args = api_arguments(
        "gl.corp",
        "POST",
        "projects/1/merge_requests",
        &[("title", "a; rm -rf /"), ("source_branch", "work")],
        Some("W/\"abc\""),
    );

    assert_eq!(
        args,
        [
            "api",
            "--include",
            "--hostname",
            "gl.corp",
            "--method",
            "POST",
            "-H",
            "If-None-Match: W/\"abc\"",
            "-f",
            "title=a; rm -rf /",
            "-f",
            "source_branch=work",
            "projects/1/merge_requests",
        ]
    );
}

#[tokio::test]
async fn an_api_call_gets_status_etag_rate_and_body_and_sends_the_login_variables() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(
        temp.path(),
        &[
            ("GITLAB_HOST", "gl.corp"),
            ("GITLAB_TOKEN", "glpat-secret-1"),
            ("GH_TOKEN", "ghp-secret-2"),
        ],
    );
    let state = temp.path().join("glab/api/GET");
    fs::write(
        state.join("projects_7_merge_requests.json"),
        "[{\"iid\":3}]",
    )
    .unwrap();
    fs::write(state.join("projects_7_merge_requests.etag"), "W/\"e1\"").unwrap();
    fs::write(
        state.join("projects_7_merge_requests.headers"),
        "RateLimit-Limit: 600\nRateLimit-Remaining: 599\n",
    )
    .unwrap();

    let fresh = api(
        &config,
        "gl.corp",
        "GET",
        "projects/7/merge_requests?state=opened",
        &[],
        None,
    )
    .await
    .unwrap();
    let unchanged = api(
        &config,
        "gl.corp",
        "GET",
        "projects/7/merge_requests",
        &[("title", "x y")],
        Some("W/\"e1\""),
    )
    .await
    .unwrap();

    assert!(fresh.ok());
    assert_eq!(fresh.etag.as_deref(), Some("W/\"e1\""));
    assert_eq!(fresh.rate.remaining, Some(599));
    assert_eq!(fresh.body, b"[{\"iid\":3}]\n");
    assert_eq!(unchanged.status, 304);
    assert_eq!(unchanged.body.len(), 0);
    let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
    assert!(names.lines().any(|name| name == "GH_TOKEN"));
    assert!(names.lines().any(|name| name == "GITLAB_TOKEN"));
    let log = fs::read_to_string(temp.path().join("glab/log")).unwrap();
    assert!(log.contains(
        "api --include --hostname gl.corp --method GET projects/7/merge_requests?state=opened"
    ));
    assert!(log.contains("-H If-None-Match: W/\"e1\" -f title=x y projects/7/merge_requests"));
    assert!(!format!("{names}{log}").contains("secret"));
}

#[tokio::test]
async fn an_api_call_without_a_status_line_or_a_program_is_a_typed_failure() {
    let temp = tempfile::tempdir().unwrap();
    let mut config = fake_config(temp.path(), &[]);
    let broken = temp.path().join("bin/broken");
    install(&broken, "#!/bin/sh\necho 'network is down' >&2\nexit 4\n");
    config.glab = broken;

    let silent = api(&config, "gl.corp", "GET", "user", &[], None).await;
    config.glab = temp.path().join("bin/missing");
    let missing = api(&config, "gl.corp", "GET", "user", &[], None).await;

    assert_eq!(
        silent,
        Err(Failure::GlabFailed {
            command: GlabCommand::Api,
            status: Some(4)
        })
    );
    assert_eq!(missing, Err(Failure::GlabUnavailable));
}

#[tokio::test]
async fn a_missing_resource_answers_404_as_a_normal_answer() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(temp.path(), &[]);

    let answer = api(&config, "gl.corp", "GET", "projects/9", &[], None)
        .await
        .unwrap();

    assert_eq!(answer.status, 404);
    assert_eq!(answer.body, b"{\"message\":\"404 Not Found\"}\n");
}

#[tokio::test]
async fn the_signed_in_hosts_are_glabs_list_plus_the_login_shells_gitlab_host() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(
        temp.path(),
        &[
            ("GITLAB_HOST", "https://git.corp/"),
            ("GITLAB_ACCESS_TOKEN", "glpat-secret-3"),
        ],
    );
    fs::write(
        temp.path().join("glab/auth-status.json"),
        r#"{"hosts":{"gitlab.com":[{"state":"success","user":"ann","token_source":"keyring"}]}}"#,
    )
    .unwrap();

    let hosts = auth_status_hosts(&config).await;

    assert_eq!(
        hosts,
        vec![
            stored("gitlab.com", "ann"),
            GlabHost {
                host: "git.corp".into(),
                user: None,
                source: TokenSource::Environment {
                    variable: "GITLAB_ACCESS_TOKEN".into()
                },
            },
        ]
    );
}

#[tokio::test]
async fn a_signed_out_glab_lists_no_host() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(temp.path(), &[]);

    assert_eq!(auth_status_hosts(&config).await.len(), 0);
}
/// The caller's deadline stops a hung CLI and returns the timeout outcome.
#[tokio::test]
async fn a_call_uses_its_supplied_patience() {
    let temp = tempfile::tempdir().unwrap();
    let config = fake_config(temp.path(), &[]);
    install(&config.glab, "#!/bin/sh\nexec sleep 5\n");
    let ran = super::run(&config, &[], std::time::Duration::from_millis(10))
        .await
        .unwrap();
    assert_eq!(ran.status, None);
    assert_eq!(ran.stdout, [] as [u8; 0]);
}
