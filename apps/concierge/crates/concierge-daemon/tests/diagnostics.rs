//! What the daemon reports about itself and this machine (ADR 0040),
//! driven through `concierge-client` with the fake `claude` from phase 2.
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
use std::time::{SystemTime, UNIX_EPOCH};

use concierge_client::{
    ClaudeStatus, GrantAvailability, HarnessStatus, LogSink, StorageKind, StorageUsage, Support,
};
use concierge_core::Grant;
use concierge_daemon::{Config, Daemon};
use support::{Fake, HANDSHAKE, Harness};

fn millis_since_epoch() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

fn place(storage: &[StorageUsage], kind: StorageKind) -> &StorageUsage {
    storage.iter().find(|usage| usage.kind == kind).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_reports_its_version_process_start_and_socket() {
    let before = millis_since_epoch();
    let harness = Harness::start(HANDSHAKE);
    let after = millis_since_epoch();
    let client = harness.client().await;

    let diagnostics = client.diagnostics().await.unwrap();

    assert_eq!(diagnostics.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(diagnostics.pid, std::process::id());
    assert!(
        (before..=after).contains(&diagnostics.started),
        "{} not in {before}..={after}",
        diagnostics.started
    );
    assert_eq!(diagnostics.socket, harness.socket());
    assert_eq!(diagnostics.log, LogSink::Stderr);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_reports_where_its_log_goes_as_the_binary_says() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir(directory.path().join("home")).unwrap();
    let socket = directory.path().join("concierge").join("daemon.sock");
    let config = Config::new(
        &socket,
        directory.path(),
        directory.path().join("home"),
        None,
    )
    .with_log(LogSink::Journal {
        identifier: "concierge-daemon".to_owned(),
    });
    let daemon = Daemon::start(config).unwrap();
    let client = concierge_client::Client::connect(&socket, "tests")
        .await
        .unwrap();

    let diagnostics = client.diagnostics().await.unwrap();

    assert_eq!(
        diagnostics.log,
        LogSink::Journal {
            identifier: "concierge-daemon".to_owned()
        }
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_reports_the_claude_it_runs_with_its_version_and_login() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let claude = client.diagnostics().await.unwrap().claude;

    assert_eq!(
        claude.program,
        Some(harness.directory.path().join("claude"))
    );
    assert_eq!(claude.version.as_deref(), Some("2.1.292"));
    assert_eq!(claude.status, ClaudeStatus::Ready);
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_claude_the_diagnostics_say_it_is_missing_and_still_answer() {
    let directory = tempfile::tempdir().unwrap();
    fs::create_dir(directory.path().join("home")).unwrap();
    let socket = directory.path().join("concierge").join("daemon.sock");
    let config = Config::new(
        &socket,
        directory.path(),
        directory.path().join("home"),
        None,
    );
    let daemon = Daemon::start(config).unwrap();
    let client = concierge_client::Client::connect(&socket, "tests")
        .await
        .unwrap();

    let diagnostics = client.diagnostics().await.unwrap();

    assert_eq!(diagnostics.claude.program, None);
    assert_eq!(diagnostics.claude.version, None);
    assert_eq!(diagnostics.claude.status, ClaudeStatus::Missing);
    assert_eq!(diagnostics.path, None);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sandbox_is_available_with_its_program_or_unavailable_with_a_reason() {
    let with = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    let without = Harness::start(HANDSHAKE);

    let available = with.client().await.diagnostics().await.unwrap().sandbox;
    let unavailable = without.client().await.diagnostics().await.unwrap().sandbox;

    assert_eq!(
        available,
        Support::Available {
            detail: Some(with.directory.path().join("bwrap").display().to_string())
        }
    );
    assert!(
        matches!(&unavailable, Support::Unavailable { reason } if !reason.is_empty()),
        "{unavailable:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn each_grant_is_reported_the_way_check_grants_reports_it() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let diagnostics = client.diagnostics().await.unwrap();

    let grants: Vec<Grant> = diagnostics
        .grants
        .iter()
        .map(|status| status.grant)
        .collect();
    assert_eq!(grants, Grant::ALL);
    assert_eq!(
        diagnostics.grants[0].availability,
        GrantAvailability::Available
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn storage_names_the_database_projects_and_scratch_with_their_sizes() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let scratch = harness.data().join("scratch").join("a-task");
    fs::create_dir_all(scratch.join("nested")).unwrap();
    fs::write(scratch.join("report.txt"), [0_u8; 1200]).unwrap();
    fs::write(scratch.join("nested").join("data.bin"), [0_u8; 34]).unwrap();

    let storage = client.diagnostics().await.unwrap().storage;

    let kinds: Vec<StorageKind> = storage.iter().map(|usage| usage.kind).collect();
    assert_eq!(
        kinds,
        [
            StorageKind::Database,
            StorageKind::Projects,
            StorageKind::Scratch
        ]
    );
    let database = place(&storage, StorageKind::Database);
    assert_eq!(database.path, harness.data().join("concierge.db"));
    assert!(
        database.bytes.is_some_and(|bytes| bytes > 0),
        "{database:?}"
    );
    let projects = place(&storage, StorageKind::Projects);
    assert_eq!(projects.path, harness.data().join("projects"));
    assert_eq!(projects.bytes, Some(0));
    let scratch = place(&storage, StorageKind::Scratch);
    assert_eq!(scratch.path, harness.data().join("scratch"));
    assert_eq!(scratch.bytes, Some(1234));
}

#[tokio::test(flavor = "multi_thread")]
async fn codex_and_pi_are_reported_as_missing_when_this_machine_has_neither() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let harnesses = client.diagnostics().await.unwrap().harnesses;

    let found: Vec<(concierge_core::Harness, HarnessStatus)> = harnesses
        .iter()
        .map(|check| (check.harness, check.status.clone()))
        .collect();
    assert_eq!(
        found,
        [
            (concierge_core::Harness::Codex, HarnessStatus::Missing),
            (concierge_core::Harness::Pi, HarnessStatus::Missing),
        ]
    );
    assert!(harnesses.iter().all(|check| check.program.is_none()));
}

#[tokio::test(flavor = "multi_thread")]
async fn codex_reports_its_program_version_and_whether_it_is_signed_in() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        ..Fake::default()
    });
    let client = harness.client().await;

    let codex = client.diagnostics().await.unwrap().harnesses[0].clone();

    assert_eq!(
        codex.program,
        Some(harness.directory.path().join("codex-program"))
    );
    assert_eq!(codex.version.as_deref(), Some("0.166.0"));
    assert!(!codex.outdated);
    assert_eq!(codex.status, HarnessStatus::Ready);

    fs::write(harness.directory.path().join("codex-logged-out"), "").unwrap();
    let codex = client.diagnostics().await.unwrap().harnesses[0].clone();
    assert_eq!(codex.status, HarnessStatus::LoggedOut);
}

#[tokio::test(flavor = "multi_thread")]
async fn pi_counts_as_signed_in_once_it_offers_a_model() {
    let unprobed = Harness::with(&Fake {
        scenario: HANDSHAKE,
        pi: true,
        ..Fake::default()
    });
    let probed = Harness::with(&Fake {
        scenario: HANDSHAKE,
        pi: true,
        model_probe: true,
        ..Fake::default()
    });

    let pi = unprobed
        .client()
        .await
        .diagnostics()
        .await
        .unwrap()
        .harnesses[1]
        .clone();
    assert_eq!(
        pi.program,
        Some(unprobed.directory.path().join("pi-program"))
    );
    assert_eq!(pi.version.as_deref(), Some("1.3.0"));
    assert!(
        matches!(&pi.status, HarnessStatus::Unknown { message } if message.contains("Add a provider in Pi")),
        "{:?}",
        pi.status
    );

    let client = probed.client().await;
    let mut status = None;
    for _ in 0..100 {
        status = Some(
            client.diagnostics().await.unwrap().harnesses[1]
                .status
                .clone(),
        );
        if status == Some(HarnessStatus::Ready) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(status, Some(HarnessStatus::Ready));
}
