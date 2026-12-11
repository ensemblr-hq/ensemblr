//! GitLab sign-in transfer through daemon requests, without credentials in command logs.
#[allow(dead_code, reason = "support is shared across test binaries")]
mod support;

use ensemblr_protocol::{
    Failure, IntegrationsRequest as R, IntegrationsResponse, Request, Response, SecretValue,
    SignInExport, SignInRef,
};
use support::Fixture;

/// Verifies a daemon export returns the requested host token while captured command logs omit it.
#[tokio::test]
async fn gitlab_exports_a_host_token_without_printing_it_in_the_command_log() {
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("token"), "glpat-fixture-secret").unwrap();
    let daemon = fixture.open();
    let response = daemon
        .request(Request::Integrations(R::ExportSignIn {
            what: SignInRef::Glab {
                host: "git.example.test".into(),
            },
        }))
        .await
        .unwrap();
    let Response::Integrations(IntegrationsResponse::SignInExported(SignInExport::Glab {
        host,
        token,
        from_environment,
        ..
    })) = response
    else {
        panic!("expected a GitLab sign-in export")
    };
    assert_eq!(host, "git.example.test");
    assert_eq!(token.expose(), "glpat-fixture-secret");
    assert!(!from_environment);
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(log.contains("config get token --host git.example.test"));
    assert!(!log.contains("glpat-fixture-secret"));
}

/// Verifies the daemon refuses invalid hosts and tokens before invoking glab login.
#[tokio::test]
async fn gitlab_refuses_invalid_hosts_and_empty_tokens_before_running_login() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    for (host, token) in [
        ("--help", "secret"),
        ("git.example.test", " "),
        ("git.example.test", "a\nb"),
    ] {
        let answer = daemon
            .request(Request::Integrations(R::ImportGlabToken {
                host: host.into(),
                token: SecretValue::new(token.into()),
            }))
            .await;
        assert!(matches!(answer, Err(Failure::InvalidRequest { .. })));
    }
    assert!(!fixture.glab.join("imported-token").exists());
}

/// Verifies a daemon import sends its token through stdin and omits it from captured command logs.
#[tokio::test]
async fn gitlab_import_passes_the_secret_on_stdin_only() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let answer = daemon
        .request(Request::Integrations(R::ImportGlabToken {
            host: "git.example.test".into(),
            token: SecretValue::new("glpat-import-secret".into()),
        }))
        .await;
    assert!(matches!(answer, Ok(Response::Done)));
    assert_eq!(
        std::fs::read_to_string(fixture.glab.join("imported-token"))
            .unwrap()
            .trim(),
        "glpat-import-secret"
    );
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(log.contains("auth login --hostname git.example.test --stdin"));
    assert!(!log.contains("glpat-import-secret"));
}

/// Verifies setup reports a self-managed account and offers a terminal fix for the fallback host.
#[tokio::test]
async fn setup_reports_a_self_managed_account_and_a_terminal_fix_for_the_signed_out_host() {
    use ensemblr_client::Client;
    use ensemblr_client::settings::Followed;
    use ensemblr_core::setup::{CheckId, CheckProblem, CheckState, Fact, Fix, Way};
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"git.example.test","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    let daemon = ensemblr_daemon::Daemon::start(fixture.config())
        .await
        .unwrap();
    let client = Client::connect(daemon.socket(), "gitlab setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    let report = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let mut report = subscription.current().clone();
        loop {
            if report.checks.iter().any(|check| {
                check.id == CheckId::GlabSignedIn
                    && matches!(check.state, CheckState::Passed | CheckState::Failed(_))
            }) {
                return report;
            }
            match subscription.next().await.unwrap() {
                Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                Followed::Disconnected => {}
            }
        }
    })
    .await
    .unwrap();
    let check = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::GlabSignedIn)
        .unwrap();
    assert!(
        matches!(&check.state, CheckState::Failed(CheckProblem::GlabSignedOut { hosts }) if hosts.contains(&"gitlab.com".to_owned()))
    );
    assert!(check.facts.iter().any(|fact| matches!(fact, Fact::Accounts(accounts) if accounts.iter().any(|account| account.host == "git.example.test" && account.user.as_deref() == Some("alice")))));
    assert!(check.fixes.iter().any(|fix| matches!(fix, Fix::SignIn { ways, copy, .. } if ways.iter().any(|step| step.way == Way::Terminal) && copy.contains("gitlab.com"))));
}

/// Verifies passive setup leaves global identity alone and explicit rechecks fill it only once.
#[tokio::test]
async fn gitlab_identity_is_written_only_after_an_explicit_recheck_and_existing_identity_is_preserved()
 {
    use ensemblr_client::Client;
    use ensemblr_client::settings::Followed;
    use ensemblr_core::setup::{CheckId, CheckState};
    use std::os::unix::fs::PermissionsExt as _;
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    fixture.gitlab_get(
        "user",
        r#"{"username":"alice","name":"Alice","commit_email":" ","public_email":"alice@example.test"}"#,
    );
    let git = fixture.glab.join("identity-git");
    std::fs::write(
        &git,
        r#"#!/bin/sh
here=$(dirname "$0")
case "$*" in
  'config --global --includes --get user.name'|'config --global --includes --get user.email')
    if [ -f "$here/identity" ]; then echo configured; exit 0; fi
    exit 1 ;;
  'config --global --get-regexp ^include') exit 1 ;;
  'config --global user.name Alice') printf '%s\n' name >> "$here/identity" ;;
  'config --global user.email alice@example.test') printf '%s\n' email >> "$here/identity" ;;
  '--version') echo 'git version 2.47.1' ;;
  *) exit 1 ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = fixture.config();
    config.git = git;
    let daemon = ensemblr_daemon::Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "gitlab identity test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    let mut report = subscription.current().clone();
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if report
                .checks
                .iter()
                .any(|check| check.id == CheckId::GlabSignedIn && check.state == CheckState::Passed)
            {
                break;
            }
            match subscription.next().await.unwrap() {
                Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                Followed::Disconnected => {}
            }
        }
    })
    .await
    .unwrap();
    assert!(!fixture.glab.join("identity").exists());
    client
        .recheck_setup(Some(vec![CheckId::GlabSignedIn]))
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if std::fs::read_to_string(fixture.glab.join("identity"))
                .is_ok_and(|value| value == "name\nemail\n")
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    client
        .recheck_setup(Some(vec![CheckId::GlabSignedIn]))
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(
        std::fs::read_to_string(fixture.glab.join("identity")).unwrap(),
        "name\nemail\n"
    );
}
