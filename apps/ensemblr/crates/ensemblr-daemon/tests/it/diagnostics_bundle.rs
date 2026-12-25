//! The diagnostics bundle and Compact store (phase 15 plan §5 B6, B7): the
//! bundle names which settings are set and from where, never a value, and
//! is saved under the data directory; compacting answers the store's size
//! before and after.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;
use std::fs;

use ensemblr_core::paths::Places;
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{AppFacts, SettingsRequest, SettingsResponse};
use ensemblr_protocol::{Request, Response};

/// Returns non-sensitive app facts used by diagnostics bundle tests.
fn facts() -> AppFacts {
    AppFacts {
        version: "ensemblr-app 0.0.0".to_owned(),
        display: Some("wayland".to_owned()),
        chrome: "linux-csd".to_owned(),
        scale_percent: 150,
        window_width: 1280,
        window_height: 800,
        reduce_motion: false,
        increase_contrast: true,
        palette: "default".to_owned(),
    }
}

/// Returns an in-process daemon using `places`, without real Harness probes.
fn daemon(places: &Places) -> InProcess {
    InProcess::open(Config {
        harnesses: false,
        ..Config::new(places.clone()).without_file_watching()
    })
    .unwrap()
}

#[tokio::test]
async fn bundle_carries_keys_not_values() {
    let directory = tempfile::tempdir().unwrap();
    let places = Places::under(directory.path());
    fs::create_dir_all(&places.config_dir).unwrap();
    let config = serde_json::json!({
        "schemaVersion": 1,
        "app": {
            "appearance": { "theme": "dark" },
            "general": { "notAKey": "unknown-value-7" },
        },
        "environment": { "VERY_PRIVATE_NAME": "hunter2-value" },
        "managed": { "values": { "app": { "git": { "coAuthorEnsemblr": false } } } },
    });
    fs::write(places.config_file(), config.to_string()).unwrap();
    let daemon = daemon(&places);

    let answer = daemon
        .request(Request::Settings(SettingsRequest::DiagnosticsBundle {
            app: facts(),
        }))
        .await
        .unwrap();

    let Response::Settings(SettingsResponse::Bundle { text, saved }) = answer else {
        panic!("{answer:?}");
    };
    assert!(
        text.contains("set: app.appearance.theme (config)"),
        "{text}"
    );
    assert!(text.contains("set: environment (config)"), "{text}");
    assert!(
        text.contains("set: app.git.coAuthorEnsemblr (managed)"),
        "{text}"
    );
    assert!(text.contains("$.app.general.notAKey unknown_key"), "{text}");
    assert!(text.contains("scale: 150%"), "{text}");
    for secret in [
        "hunter2-value",
        "VERY_PRIVATE_NAME",
        "unknown-value-7",
        "\"dark\"",
    ] {
        assert!(!text.contains(secret), "{secret} is in the bundle:\n{text}");
    }
    assert!(saved.starts_with(places.data_dir.join("diagnostics")));
    assert_eq!(fs::read_to_string(&saved).unwrap(), text);
    daemon.close();
}

#[tokio::test]
async fn compact_reports_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = daemon(&Places::under(directory.path()));

    let answer = daemon
        .request(Request::Settings(SettingsRequest::CompactStore))
        .await
        .unwrap();

    let Response::Settings(SettingsResponse::Compacted { before, after }) = answer else {
        panic!("{answer:?}");
    };
    assert!(before > 0);
    assert!(after <= before, "{before} → {after}");
    daemon.close();
}

/// Checks failed authentication output cannot leak an account without a corresponding fact.
#[tokio::test]
async fn bundle_omits_raw_failed_forge_sign_in_output() {
    use ensemblr_client::{Client, settings::Followed};
    use ensemblr_core::setup::{CheckId, CheckState};
    use std::os::unix::fs::PermissionsExt as _;
    let directory = tempfile::tempdir().unwrap();
    let gh = directory.path().join("gh");
    fs::write(&gh, "#!/bin/sh\ncase \"$1\" in\n--version) echo 'gh version 2.62.0' ;;\nauth) echo 'Failed to log in to github.com account private-expired-account-734'; exit 1 ;;\n*) exit 1 ;;\nesac\n").unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let daemon = ensemblr_daemon::Daemon::start(Config {
        gh,
        glab: directory.path().join("missing-glab"),
        harnesses: false,
        ..Config::new(Places::under(&directory.path().join("places"))).without_file_watching()
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "bundle privacy test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    tokio::time::timeout(PATIENCE, async {
        let mut report = subscription.current().clone();
        loop {
            if report.checks.iter().any(|check| {
                check.id == CheckId::GhSignedIn && matches!(check.state, CheckState::Failed(_))
            }) {
                break;
            }
            match subscription.next().await.unwrap() {
                Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                Followed::Disconnected => panic!("bundle test disconnected"),
            }
        }
    })
    .await
    .unwrap();
    let bundle = client.diagnostics_bundle(facts()).await.unwrap();
    assert!(bundle.text.contains("version: 2.62.0"), "{}", bundle.text);
    assert!(
        bundle.text.contains("gh_signed_in: failed"),
        "{}",
        bundle.text
    );
    assert!(
        !bundle.text.contains("private-expired-account-734"),
        "{}",
        bundle.text
    );
    daemon.shutdown().await;
}
