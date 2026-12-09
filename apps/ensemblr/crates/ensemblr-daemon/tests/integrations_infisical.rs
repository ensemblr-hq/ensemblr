//! Infisical through the daemon (phase 14, Builder A; the plan's tests 14,
//! 15, 16 and 20): a committed link's values reach a run script, live at
//! every launch; the last good values stand in while Infisical is down or
//! stalls, and nothing stops a launch; which Machine Identity resolves a
//! link, and that a link's `site_url` is never sent a request. A fake
//! Infisical on loopback, temporary folders, secrets in memory; every test
//! also checks that no log line holds a secret (test 21).

#[allow(dead_code, reason = "each test binary uses a different part of it")]
mod integrations_support;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;
#[allow(dead_code, reason = "each test binary uses a different part of it")]
#[expect(
    clippy::unwrap_used,
    reason = "terminal fixture setup fails the integration test when its temporary files fail"
)]
#[path = "support/terminals.rs"]
mod terminal_support;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ensemblr_core::WorkspaceId;
use ensemblr_core::settings::Infisical;
use ensemblr_daemon::testing::InProcess;
use ensemblr_infisical::fake::{FakeInfisical, Project};
use ensemblr_protocol::{
    AccountMatch, IntegrationsRequest, IntegrationsResponse, LinkOrigin, Request, SecretValue,
    WorkspaceSummary,
};
use integrations_support::{
    API_KEY, CLIENT_ID, CLIENT_SECRET, Logs, PROJECT, add_account, capture, dumped, in_checkout,
    infisical, integrations, link, settings,
};
use support::Fixture;
use terminal_support::{fixture, workspace};

const SECOND_ID: &str = "machine-two";
const SECOND_SECRET: &str = "client-secret-two-81aa";

struct LinkedFixture {
    logs: Logs,
    fake: FakeInfisical,
    _fixture: Fixture,
    out: PathBuf,
    daemon: InProcess,
    summary: WorkspaceSummary,
}

async fn linked_fixture() -> LinkedFixture {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, &link(&fake.url()), &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    let summary = workspace(&daemon, &fixture).await;
    LinkedFixture {
        logs,
        fake,
        _fixture: fixture,
        out,
        daemon,
        summary,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_committed_links_values_reach_a_run_script() {
    let LinkedFixture {
        logs,
        fake: _fake,
        _fixture,
        out,
        daemon,
        summary,
        ..
    } = linked_fixture().await;

    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );
    let status = integrations(
        &daemon,
        IntegrationsRequest::InfisicalLinkStatus {
            workspace: summary.id,
        },
    )
    .await;
    let Ok(IntegrationsResponse::InfisicalLink { status }) = status else {
        panic!("InfisicalLinkStatus answered {status:?}");
    };
    assert_eq!(status.origin, Some(LinkOrigin::Committed));
    assert!(matches!(status.account, AccountMatch::Matched { .. }));
    assert_eq!(status.names, ["API_KEY", "REGION"]);
    let projects = integrations(&daemon, IntegrationsRequest::InfisicalProjects).await;
    let Ok(IntegrationsResponse::InfisicalProjects { projects, narrowed }) = projects else {
        panic!("InfisicalProjects answered {projects:?}");
    };
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].id, PROJECT);
    assert_eq!(projects[0].environments.len(), 2);
    assert_eq!(narrowed, Vec::new());
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_values_stand_in_while_infisical_is_down_or_stalls() {
    let LinkedFixture {
        logs,
        fake,
        _fixture,
        out,
        daemon,
        summary,
    } = linked_fixture().await;
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );

    fake.stall_body();
    let started = Instant::now();
    let stalled = dumped(&daemon, summary.id, &out).await;
    assert_eq!(stalled, format!("key={API_KEY}"));
    assert!(
        started.elapsed() < Duration::from_secs(12),
        "{:?}",
        started.elapsed()
    );

    fake.down();
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_infisical_down_and_nothing_kept_a_script_still_runs_without_it() {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, &link(&fake.url()), &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    fake.down();
    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(dumped(&daemon, summary.id, &out).await, "key=none");
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rotated_value_reaches_the_next_launch() {
    let LinkedFixture {
        logs,
        fake,
        _fixture,
        out,
        daemon,
        summary,
    } = linked_fixture().await;
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );

    fake.rotate("API_KEY", "sk-live-rotated-5b02");
    fake.expire_tokens();

    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        "key=sk-live-rotated-5b02"
    );
    daemon.close();
    logs.assert_clean(&[API_KEY, "sk-live-rotated-5b02", CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_identities_on_one_instance_wait_for_the_users_choice() {
    let logs = capture();
    let fake = infisical().await;
    fake.identity(SECOND_ID, SECOND_SECRET);
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, &link(&fake.url()), &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "One").await;
    let second = add_account(&daemon, &fake.url(), SECOND_ID, SECOND_SECRET, "Two").await;
    let summary = workspace(&daemon, &fixture).await;

    let status = link_status(&daemon, summary.id).await;
    assert!(matches!(status, AccountMatch::Ambiguous { ref accounts } if accounts.len() == 2));
    assert_eq!(dumped(&daemon, summary.id, &out).await, "key=none");

    integrations(
        &daemon,
        IntegrationsRequest::ChooseInfisicalAccount {
            project: summary.project,
            account: second,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        link_status(&daemon, summary.id).await,
        AccountMatch::Chosen { account: second }
    );
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET, SECOND_SECRET]);
}

/// Moving the link to a configured instance uses that instance's Machine Identity.
#[tokio::test(flavor = "multi_thread")]
async fn a_links_new_instance_takes_precedence_over_the_saved_choice() {
    let LinkedFixture {
        logs,
        fake,
        _fixture,
        out,
        daemon,
        summary,
    } = linked_fixture().await;
    let AccountMatch::Matched { account } = link_status(&daemon, summary.id).await else {
        panic!("the original instance has a Machine Identity");
    };
    integrations(
        &daemon,
        IntegrationsRequest::ChooseInfisicalAccount {
            project: summary.project,
            account,
        },
    )
    .await
    .unwrap();
    assert_eq!(
        link_status(&daemon, summary.id).await,
        AccountMatch::Chosen { account }
    );

    let second = infisical().await;
    second.rotate("API_KEY", OTHER_KEY);
    let account = add_account(
        &daemon,
        &second.url(),
        CLIENT_ID,
        CLIENT_SECRET,
        "Second instance",
    )
    .await;
    link_through_ensemblr(&daemon, summary.id, &second.url()).await;

    assert_eq!(
        link_status(&daemon, summary.id).await,
        AccountMatch::Matched { account }
    );
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={OTHER_KEY}")
    );
    daemon.close();
    logs.assert_clean(&[API_KEY, OTHER_KEY, CLIENT_SECRET]);
    drop(fake);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_links_site_url_is_matched_and_never_sent_a_request() {
    let logs = capture();
    let fake = infisical().await;
    let elsewhere = FakeInfisical::start().await.unwrap();
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, &link(&elsewhere.url()), &out);
    let daemon = fixture.open();
    let account = add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(link_status(&daemon, summary.id).await, AccountMatch::None);
    assert_eq!(dumped(&daemon, summary.id, &out).await, "key=none");
    integrations(
        &daemon,
        IntegrationsRequest::ChooseInfisicalAccount {
            project: summary.project,
            account,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );
    assert_eq!(elsewhere.requests(), Vec::<String>::new());
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_identity_or_a_plain_http_instance_is_never_kept() {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let add = |site: String, secret: &str| IntegrationsRequest::InfisicalAddAccount {
        label: None,
        site_url: site,
        client_id: CLIENT_ID.to_owned(),
        client_secret: SecretValue::new(secret.to_owned()),
    };

    let refused = integrations(&daemon, add(fake.url(), "wrong-secret-value")).await;
    let insecure = integrations(
        &daemon,
        add("http://secrets.example.com".to_owned(), CLIENT_SECRET),
    )
    .await;

    assert!(
        matches!(
            refused,
            Err(ensemblr_protocol::Failure::Integrations(
                ensemblr_protocol::IntegrationsFailure::InfisicalAuthFailed
            ))
        ),
        "{refused:?}"
    );
    assert!(
        matches!(
            insecure,
            Err(ensemblr_protocol::Failure::Integrations(
                ensemblr_protocol::IntegrationsFailure::InfisicalInsecureUrl
            ))
        ),
        "{insecure:?}"
    );
    let info = integrations(&daemon, IntegrationsRequest::Overview).await;
    let Ok(IntegrationsResponse::Info { info }) = info else {
        panic!("Overview answered {info:?}");
    };
    assert_eq!(info.infisical, Vec::new());
    daemon.close();
    logs.assert_clean(&["wrong-secret-value", CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detected_cli_config_links_until_it_is_dismissed() {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, "", &out);
    let cli = format!(
        r#"{{"workspaceId": "{PROJECT}", "defaultEnvironment": "dev", "domain": "{}"}}"#,
        fake.url()
    );
    fs::write(fixture.seed.join(".infisical.json"), cli).unwrap();
    fixture.push_main("the Infisical CLI's file");
    in_checkout(&fixture, ".infisical.json");
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    let summary = workspace(&daemon, &fixture).await;

    let status = integrations(
        &daemon,
        IntegrationsRequest::InfisicalLinkStatus {
            workspace: summary.id,
        },
    )
    .await;
    let Ok(IntegrationsResponse::InfisicalLink { status }) = status else {
        panic!("InfisicalLinkStatus answered {status:?}");
    };
    assert_eq!(status.origin, Some(LinkOrigin::Detected));
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );

    integrations(
        &daemon,
        IntegrationsRequest::DismissDetectedInfisical {
            project: summary.project,
        },
    )
    .await
    .unwrap();

    assert_eq!(dumped(&daemon, summary.id, &out).await, "key=none");
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_an_agent_writes_in_its_worktree_is_never_resolved() {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, "", &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    let summary = workspace(&daemon, &fixture).await;
    let worktree = fixture.worktree(&summary);
    let path = worktree.join(".ensemblr/settings.toml");
    let planted = format!(
        "{}\n{}",
        fs::read_to_string(&path).unwrap(),
        link(&fake.url())
    );
    fs::write(&path, planted).unwrap();
    let cli = format!(
        r#"{{"workspaceId": "{PROJECT}", "domain": "{}"}}"#,
        fake.url()
    );
    fs::write(worktree.join(".infisical.json"), cli).unwrap();

    assert_eq!(dumped(&daemon, summary.id, &out).await, "key=none");
    let status = integrations(
        &daemon,
        IntegrationsRequest::InfisicalLinkStatus {
            workspace: summary.id,
        },
    )
    .await;
    let Ok(IntegrationsResponse::InfisicalLink { status }) = status else {
        panic!("InfisicalLinkStatus answered {status:?}");
    };
    assert_eq!(status.origin, None);
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

const OTHER_PROJECT: &str = "proj-payroll";
const OTHER_KEY: &str = "payroll-live-key-55e0";

/// Sets `workspace`'s link to [`PROJECT`] at `site` the way the app's
/// Infisical settings do.
async fn link_through_ensemblr(daemon: &InProcess, workspace: WorkspaceId, site: &str) {
    let link = Infisical {
        project_id: PROJECT.to_owned(),
        environment: "dev".to_owned(),
        path: None,
        recursive: None,
        site_url: Some(site.to_owned()),
        project_name: None,
    };
    daemon
        .request(Request::WriteInfisical {
            workspace,
            infisical: Some(link),
        })
        .await
        .unwrap_or_else(|failure| panic!("WriteInfisical answered {failure:?}"));
}

/// The link `workspace` resolves, if any.
async fn linked_project(daemon: &InProcess, workspace: WorkspaceId) -> Option<String> {
    match integrations(
        daemon,
        IntegrationsRequest::InfisicalLinkStatus { workspace },
    )
    .await
    {
        Ok(IntegrationsResponse::InfisicalLink { status }) => {
            status.link.map(|link| link.project_id)
        }
        other => panic!("InfisicalLinkStatus answered {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_an_agent_points_at_another_project_gets_none_of_its_secrets() {
    let logs = capture();
    let fake = infisical().await;
    let other = Project {
        id: OTHER_PROJECT.to_owned(),
        name: "Payroll".to_owned(),
        environments: vec!["dev".to_owned()],
    };
    fake.seed(other, "dev", "/", &[("API_KEY", OTHER_KEY)]);
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, "", &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    let summary = workspace(&daemon, &fixture).await;
    link_through_ensemblr(&daemon, summary.id, &fake.url()).await;
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );

    let path = fixture.worktree(&summary).join(".ensemblr/settings.toml");
    let edited = fs::read_to_string(&path)
        .unwrap()
        .replace(PROJECT, OTHER_PROJECT);
    fs::write(&path, edited).unwrap();

    assert_eq!(dumped(&daemon, summary.id, &out).await, "key=none");
    assert_eq!(linked_project(&daemon, summary.id).await, None);
    daemon.close();
    logs.assert_clean(&[API_KEY, OTHER_KEY, CLIENT_SECRET]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_set_through_ensemblr_survives_a_daemon_restart() {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, "", &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    let summary = workspace(&daemon, &fixture).await;
    link_through_ensemblr(&daemon, summary.id, &fake.url()).await;
    assert_eq!(
        dumped(&daemon, summary.id, &out).await,
        format!("key={API_KEY}")
    );
    daemon.close();

    // The tests' secrets live in memory, so after the restart only the
    // link is checked, not its values.
    let daemon = fixture.open();
    assert_eq!(
        linked_project(&daemon, summary.id).await.as_deref(),
        Some(PROJECT)
    );
    daemon.close();
    logs.assert_clean(&[API_KEY, CLIENT_SECRET]);
}

/// Which Machine Identity resolves `workspace`'s link.
async fn link_status(daemon: &InProcess, workspace: WorkspaceId) -> AccountMatch {
    match integrations(
        daemon,
        IntegrationsRequest::InfisicalLinkStatus { workspace },
    )
    .await
    {
        Ok(IntegrationsResponse::InfisicalLink { status }) => status.account,
        other => panic!("InfisicalLinkStatus answered {other:?}"),
    }
}
