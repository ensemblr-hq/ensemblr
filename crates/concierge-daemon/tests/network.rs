//! The hosts a sandbox reaches, read from and written to `sandbox.json` for
//! Settings' Network section and `concierge network` (ADR 0048), driven
//! through `concierge-client`. Nothing here starts a `claude`.
#![cfg(target_os = "linux")]
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::PathBuf;

use concierge_client::{ClientError, FailureKind, ServerHosts};
use serde_json::{Value, json};
use support::{Fake, HANDSHAKE, Harness};

/// A daemon with a sandbox, so it reads `sandbox.json`.
fn harness() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    })
}

fn settings_file(harness: &Harness) -> PathBuf {
    harness.directory.path().join("sandbox.json")
}

fn written(harness: &Harness) -> Value {
    serde_json::from_str(&fs::read_to_string(settings_file(harness)).unwrap()).unwrap()
}

fn refused_kind(error: ClientError) -> (FailureKind, String) {
    match error {
        ClientError::Daemon(failure) => (failure.kind, failure.message),
        other => panic!("expected a refusal, got {other}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_file_the_built_in_hosts_show_and_the_file_can_be_made() {
    let harness = harness();
    let client = harness.client().await;

    let settings = client.network_settings().await.unwrap();

    assert_eq!(settings.file, Some(settings_file(&harness)));
    assert_eq!((settings.read_only, settings.problem), (None, None));
    assert!(
        settings
            .claude_hosts
            .contains(&"*.anthropic.com".to_owned())
    );
    assert!(
        settings
            .folder_access_hosts
            .contains(&"github.com".to_owned())
    );
    assert!(settings.allow.is_empty() && settings.servers.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn hosts_round_trip_through_the_file_and_the_servers_stay() {
    let harness = harness();
    fs::write(
        settings_file(&harness),
        r#"{
          "mcpServers": { "notes": { "read": ["~/Notes"], "hosts": ["api.notes.app"] } },
          "network": { "allow": ["pypi.org"] }
        }"#,
    )
    .unwrap();
    let client = harness.client().await;

    let before = client.network_settings().await.unwrap();
    let after = client
        .set_network_settings(
            vec!["mcp.linear.app".to_owned(), "*.Example.com".to_owned()],
            vec![ServerHosts {
                name: "notes".to_owned(),
                hosts: vec!["api.notes.app".to_owned(), "files.notes.app".to_owned()],
            }],
        )
        .await
        .unwrap();

    assert_eq!(before.allow, ["pypi.org"]);
    assert_eq!(
        before.servers[0].read,
        [harness.directory.path().join("home").join("Notes")]
    );
    assert_eq!(after.allow, ["mcp.linear.app", "*.example.com"]);
    assert_eq!(after.servers[0].hosts, ["api.notes.app", "files.notes.app"]);
    assert_eq!(
        written(&harness),
        json!({
            "mcpServers": {
                "notes": { "read": ["~/Notes"], "hosts": ["api.notes.app", "files.notes.app"] }
            },
            "network": { "allow": ["mcp.linear.app", "*.example.com"] }
        })
    );
    assert_eq!(client.network_settings().await.unwrap(), after);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_host_or_an_unknown_server_is_refused_and_nothing_is_written() {
    let harness = harness();
    fs::write(
        settings_file(&harness),
        r#"{ "network": { "allow": ["pypi.org"] } }"#,
    )
    .unwrap();
    let client = harness.client().await;

    let bad_host = client
        .set_network_settings(vec!["https://mcp.linear.app".to_owned()], Vec::new())
        .await
        .unwrap_err();
    let unknown_server = client
        .set_network_settings(
            Vec::new(),
            vec![ServerHosts {
                name: "ledger".to_owned(),
                hosts: Vec::new(),
            }],
        )
        .await
        .unwrap_err();

    let (kind, message) = refused_kind(bad_host);
    assert_eq!(kind, FailureKind::InvalidRequest);
    assert!(message.contains("`https://mcp.linear.app`"), "{message}");
    let (kind, message) = refused_kind(unknown_server);
    assert_eq!(kind, FailureKind::InvalidRequest);
    assert!(message.contains("\"ledger\""), "{message}");
    assert_eq!(
        written(&harness),
        json!({ "network": { "allow": ["pypi.org"] } })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invalid_file_is_shown_as_a_problem_and_never_written_over() {
    let harness = harness();
    let text = r#"{ "network": { "allow": ["pypi.org"] }, "mcpServer": {} }"#;
    fs::write(settings_file(&harness), text).unwrap();
    let client = harness.client().await;

    let settings = client.network_settings().await.unwrap();
    let refused = client
        .set_network_settings(vec!["mcp.linear.app".to_owned()], Vec::new())
        .await
        .unwrap_err();

    let problem = settings.problem.unwrap();
    assert!(problem.contains("isn't valid"), "{problem}");
    assert!(problem.contains("mcpServer"), "{problem}");
    assert_eq!(settings.allow, Vec::<String>::new());
    let (kind, message) = refused_kind(refused);
    assert_eq!(kind, FailureKind::InvalidRequest);
    assert!(message.contains("Fix the file first"), "{message}");
    assert_eq!(fs::read_to_string(settings_file(&harness)).unwrap(), text);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_daemon_cant_write_is_shown_read_only_and_left_alone() {
    let harness = harness();
    let store = harness.directory.path().join("store");
    fs::create_dir(&store).unwrap();
    let real = store.join("sandbox.json");
    fs::write(&real, r#"{ "network": { "allow": ["pypi.org"] } }"#).unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o444)).unwrap();
    symlink(&real, settings_file(&harness)).unwrap();
    let client = harness.client().await;

    let settings = client.network_settings().await.unwrap();
    let refused = client
        .set_network_settings(Vec::new(), Vec::new())
        .await
        .unwrap_err();

    assert_eq!(settings.link, Some(real.clone()));
    assert!(settings.read_only.unwrap().contains("read-only"));
    assert_eq!(settings.allow, ["pypi.org"]);
    assert_eq!(refused_kind(refused).0, FailureKind::InvalidRequest);
    assert_eq!(
        written(&harness),
        json!({ "network": { "allow": ["pypi.org"] } })
    );
}
