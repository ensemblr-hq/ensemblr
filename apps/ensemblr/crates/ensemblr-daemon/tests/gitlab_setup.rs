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

/// Waits for the daemon's GitLab sign-in check under `fixture`'s glab and returns its report.
///
/// # Errors
///
/// Returns daemon, connection, subscription, or timeout errors.
async fn glab_signed_in_report(
    fixture: &Fixture,
) -> Result<ensemblr_core::setup::SetupReport, Box<dyn std::error::Error>> {
    use ensemblr_client::Client;
    use ensemblr_client::settings::Followed;
    use ensemblr_core::setup::{CheckId, CheckState};
    let daemon = ensemblr_daemon::Daemon::start(fixture.config()).await?;
    let client = Client::connect(daemon.socket(), "gitlab setup test").await?;
    let mut subscription = client.subscribe_setup().await?;
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let mut report = subscription.current().clone();
        loop {
            if report.checks.iter().any(|check| {
                check.id == CheckId::GlabSignedIn
                    && matches!(check.state, CheckState::Passed | CheckState::Failed(_))
            }) {
                return Ok::<_, Box<dyn std::error::Error>>(report);
            }
            match subscription.next().await? {
                Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                Followed::Disconnected => {}
            }
        }
    })
    .await?
}

/// Verifies a user signed in only to a self-managed host passes the GitLab
/// sign-in check when no Project needs a particular host.
#[tokio::test]
async fn a_self_managed_account_alone_passes_without_a_project_on_gitlab_com() {
    use ensemblr_core::setup::{CheckId, CheckState, Fact};
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"git.example.test","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();

    let report = glab_signed_in_report(&fixture).await.unwrap();

    let check = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::GlabSignedIn)
        .unwrap();
    assert_eq!(check.state, CheckState::Passed, "{check:?}");
    assert!(check.facts.iter().any(|fact| matches!(fact, Fact::Accounts(accounts) if accounts.iter().any(|account| account.host == "git.example.test" && account.user.as_deref() == Some("alice")))));
}

/// Checks installed GitLab facts and tolerates missing or failing protocol configuration.
#[tokio::test]
async fn gitlab_installed_reports_program_version_and_optional_git_protocol() {
    use ensemblr_core::setup::{CheckId, CheckState, Fact};
    for (value, failed) in [("ssh", false), ("", false), ("ftp", false), ("ssh", true)] {
        let fixture = Fixture::new();
        std::fs::write(fixture.glab.join("git-protocol"), value).unwrap();
        std::fs::write(
            fixture.glab.join("git-protocol.stderr"),
            "configuration warning",
        )
        .unwrap();
        if failed {
            std::fs::write(fixture.glab.join("git-protocol.fail"), "").unwrap();
        }
        let report = glab_signed_in_report(&fixture).await.unwrap();
        let installed = report
            .checks
            .iter()
            .find(|check| check.id == CheckId::GlabInstalled)
            .unwrap();
        assert_eq!(installed.state, CheckState::Passed);
        assert!(installed.facts.contains(&Fact::Version("1.138.0".into())));
        assert!(
            installed
                .facts
                .iter()
                .any(|fact| matches!(fact, Fact::Program(path) if path.ends_with("glab")))
        );
        assert_eq!(
            installed.facts.iter().find_map(|fact| match fact {
                Fact::GitProtocol(protocol) => Some(protocol.as_str()),
                _ => None,
            }),
            (!failed && value == "ssh").then_some("ssh")
        );
        let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
        assert!(log.contains("config get git_protocol --global"), "{log}");
    }
}

/// Verifies no account and no Project names no host, and the fix lets the
/// CLI ask which one.
#[tokio::test]
async fn no_account_and_no_project_fails_without_demanding_gitlab_com() {
    use ensemblr_core::setup::{CheckId, CheckProblem, CheckState, Fix, Way};
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[]}"#).unwrap();

    let report = glab_signed_in_report(&fixture).await.unwrap();

    let check = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::GlabSignedIn)
        .unwrap();
    assert!(
        matches!(&check.state, CheckState::Failed(CheckProblem::GlabSignedOut { hosts }) if hosts.is_empty()),
        "{check:?}"
    );
    assert!(check.fixes.iter().any(|fix| matches!(fix, Fix::SignIn { ways, copy, .. } if ways.iter().any(|step| step.way == Way::Terminal) && !copy.contains("gitlab.com"))));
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

/// Waits for `subscription` to publish a report satisfying `accept`, returning
/// that report or an error on a broken connection or a 30-second timeout.
async fn report_matching(
    subscription: &mut ensemblr_client::settings::SetupSubscription,
    accept: impl Fn(&ensemblr_core::setup::SetupReport) -> bool,
) -> Result<ensemblr_core::setup::SetupReport, Box<dyn std::error::Error>> {
    use ensemblr_client::settings::Followed;
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            match subscription.next().await? {
                Followed::Changed(report) | Followed::Resubscribed(report) if accept(&report) => {
                    return Ok(report);
                }
                _ => {}
            }
        }
    })
    .await?
}

/// Verifies Project add/remove updates subscribed relevance and reruns the
/// GitLab sign-in check against the currently required host.
#[tokio::test]
async fn project_add_and_remove_refresh_relevance_and_required_gitlab_sign_in() {
    use ensemblr_client::Client;
    use ensemblr_core::setup::{CheckId, CheckProblem, CheckState};
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"git.example.test","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    support::git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/team/demo.git",
        ],
    );
    let daemon = ensemblr_daemon::Daemon::start(fixture.config())
        .await
        .unwrap();
    let client = Client::connect(daemon.socket(), "project setup relevance")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    client.recheck_setup(None).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GlabSignedIn && check.state == CheckState::Passed)
    })
    .await
    .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    report_matching(&mut subscription, |report| report.checks.iter().any(|check| check.id == CheckId::GlabSignedIn && check.relevant && matches!(&check.state, CheckState::Failed(CheckProblem::GlabSignedOut { hosts }) if hosts == &["gitlab.com"]))).await.unwrap();
    client.remove_project(project.id).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GlabSignedIn && check.state == CheckState::Passed)
    })
    .await
    .unwrap();
    support::git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/team/demo.git",
        ],
    );
    let project = client.add_project(&fixture.root).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GhSignedIn && check.relevant)
    })
    .await
    .unwrap();
    client.remove_project(project.id).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GhSignedIn && !check.relevant)
    })
    .await
    .unwrap();
    daemon.shutdown().await;
}

/// Verifies a personal Forge override republishes `ProjectInfo` to existing
/// subscribers, so unknown hosts immediately become usable GitLab Projects.
#[tokio::test]
async fn a_forge_override_republishes_the_project_to_existing_subscribers() {
    use ensemblr_client::{Client, WorkspacesEvent};
    use ensemblr_core::forge::{Forge, ForgeSetting};
    use ensemblr_core::layers::PersonalSetting;
    let fixture = Fixture::new();
    support::git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://unknown.test/team/demo.git",
        ],
    );
    let daemon = ensemblr_daemon::Daemon::start(fixture.config())
        .await
        .unwrap();
    let client = Client::connect(daemon.socket(), "override project republish")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    assert!(project.forge.is_none());
    let mut subscription = client.subscribe_workspaces().await.unwrap();
    client
        .set_personal_setting(
            project.id,
            PersonalSetting::Forge(Some(ForgeSetting::Gitlab)),
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if let WorkspacesEvent::ProjectChanged(changed) = subscription.next().await.unwrap()
                && changed.id == project.id
                && changed
                    .forge
                    .as_ref()
                    .is_some_and(|forge| forge.forge == Forge::Gitlab)
            {
                break;
            }
        }
    })
    .await
    .unwrap();
    daemon.shutdown().await;
}

/// Verifies Project changes with no new GitLab host publish relevance without rerunning glab.
#[tokio::test]
async fn project_changes_without_new_gitlab_hosts_do_not_restart_checks() {
    use ensemblr_client::Client;
    use ensemblr_core::setup::{CheckId, CheckState};
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"git.example.test","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    support::git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/team/demo.git",
        ],
    );
    let daemon = ensemblr_daemon::Daemon::start(fixture.config())
        .await
        .unwrap();
    let client = Client::connect(daemon.socket(), "stable setup hosts")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    client.recheck_setup(None).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GlabSignedIn && check.state == CheckState::Passed)
    })
    .await
    .unwrap();
    let before = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GhSignedIn && check.relevant)
    })
    .await
    .unwrap();
    client.remove_project(project.id).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GhSignedIn && !check.relevant)
    })
    .await
    .unwrap();
    let after = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert_eq!(
        before.lines().filter(|line| *line == "version").count(),
        after.lines().filter(|line| *line == "version").count()
    );
    assert_eq!(
        before
            .lines()
            .filter(|line| line.starts_with("auth status"))
            .count(),
        after
            .lines()
            .filter(|line| line.starts_with("auth status"))
            .count()
    );
    daemon.shutdown().await;
}

/// Verifies a required-host recheck retains successful CLI and account evidence while publishing relevance.
#[tokio::test]
async fn required_host_recheck_keeps_successful_gitlab_evidence() {
    use ensemblr_client::Client;
    use ensemblr_core::setup::{CheckId, CheckState, Fact};
    use std::os::unix::fs::PermissionsExt as _;
    let fixture = Fixture::new();
    std::fs::write(fixture.glab.join("auth-status.json"), r#"{"hosts":[{"host":"git.example.test","state":"success","user":"alice","token_source":"keyring"}]}"#).unwrap();
    support::git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/team/demo.git",
        ],
    );
    let mut config = fixture.config();
    let wrapper = fixture.glab.join("delayed-glab");
    std::fs::write(
        &wrapper,
        format!(
            r#"#!/bin/sh
here=$(dirname "$0")
if [ -f "$here/delay" ]; then
  touch "$here/started"
  while [ -f "$here/delay" ]; do sleep 0.01; done
fi
exec '{}' "$@"
"#,
            config.glab.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    config.glab = wrapper;
    let daemon = ensemblr_daemon::Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "retained setup evidence")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    client.recheck_setup(None).await.unwrap();
    report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GlabSignedIn && check.state == CheckState::Passed)
    })
    .await
    .unwrap();
    std::fs::write(fixture.glab.join("delay"), "").unwrap();
    client.add_project(&fixture.root).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while !fixture.glab.join("started").exists() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let report = report_matching(&mut subscription, |report| {
        report
            .checks
            .iter()
            .any(|check| check.id == CheckId::GlabSignedIn && check.relevant)
    })
    .await
    .unwrap();
    for id in [CheckId::GlabInstalled, CheckId::GlabSignedIn] {
        assert_eq!(
            report
                .checks
                .iter()
                .find(|check| check.id == id)
                .unwrap()
                .state,
            CheckState::Passed
        );
    }
    assert!(
        report
            .checks
            .iter()
            .filter(|check| matches!(check.id, CheckId::GhInstalled | CheckId::GhSignedIn))
            .all(|check| !check.relevant)
    );
    assert!(report.checks.iter().find(|check| check.id == CheckId::GlabSignedIn).unwrap().facts.iter().any(|fact| matches!(fact, Fact::Accounts(accounts) if accounts.iter().any(|account| account.user.as_deref() == Some("alice")))));
    std::fs::remove_file(fixture.glab.join("delay")).unwrap();
    daemon.shutdown().await;
}
