//! Redaction (phase 14, Builder A; the plan's tests 18 and 21): a secret a
//! terminal prints shows as `[redacted:NAME]` in its grid, in what an
//! agent reads and in its saved scrollback, and the diagnostics bundle
//! hides it too; no log line ever holds one. A Secret row and an Infisical
//! value each, a fake Infisical on loopback, temporary folders, secrets in
//! memory.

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

use ensemblr_core::integrations::SecretScope;
use ensemblr_protocol::settings::{AppFacts, SettingsRequest, SettingsResponse};
use ensemblr_protocol::{IntegrationsRequest, Request, Response, SecretValue, StartTerminal};
use integrations_support::{
    API_KEY, CLIENT_ID, CLIENT_SECRET, add_account, capture, infisical, integrations, link,
    settings,
};
use terminal_support::{eventually, fixture, read, start, type_in, workspace};

/// A Secret row's value.
const TOKEN: &str = "ghp_row-secret-4b1e77";

fn facts() -> AppFacts {
    AppFacts {
        version: "ensemblr-app 0.0.0".to_owned(),
        display: Some("wayland".to_owned()),
        chrome: "linux-csd".to_owned(),
        scale_percent: 100,
        window_width: 1280,
        window_height: 800,
        reduce_motion: false,
        increase_contrast: false,
        palette: "default".to_owned(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_printed_secret_is_redacted_on_screen_in_the_scrollback_and_the_bundle() {
    let logs = capture();
    let fake = infisical().await;
    let (fixture, _) = fixture("");
    let out = fixture.temp.path().join("out");
    settings(&fixture, &link(&fake.url()), &out);
    let daemon = fixture.open();
    add_account(&daemon, &fake.url(), CLIENT_ID, CLIENT_SECRET, "Web").await;
    integrations(
        &daemon,
        IntegrationsRequest::SetSecretRow {
            scope: SecretScope::App,
            name: "GITHUB_TOKEN".to_owned(),
            value: SecretValue::new(TOKEN.to_owned()),
            only_here: None,
        },
    )
    .await
    .unwrap();
    let summary = workspace(&daemon, &fixture).await;
    let shell = start(&daemon, summary.id, StartTerminal::Shell)
        .await
        .unwrap();

    type_in(
        &daemon,
        shell.id,
        "echo \"one=$API_KEY two=$GITHUB_TOKEN\"\r",
    )
    .await;
    eventually("the shell prints both", || async {
        read(&daemon, shell.id)
            .await
            .contains("two=[redacted:GITHUB_TOKEN]")
    })
    .await;
    let shown = read(&daemon, shell.id).await;

    assert!(shown.contains("one=[redacted:API_KEY]"), "{shown}");
    assert!(
        !shown.contains(API_KEY) && !shown.contains(TOKEN),
        "{shown}"
    );
    // A line in the daemon's log, as a child's stray output would be.
    let log = fixture.places.log_file();
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, format!("a child said {API_KEY} and {TOKEN}\n")).unwrap();
    let bundle = daemon
        .request(Request::Settings(SettingsRequest::DiagnosticsBundle {
            app: facts(),
        }))
        .await;
    let Ok(Response::Settings(SettingsResponse::Bundle { text, saved })) = bundle else {
        panic!("DiagnosticsBundle answered {bundle:?}");
    };
    assert!(text.contains("[redacted:API_KEY]"), "{text}");
    assert!(text.contains("[redacted:GITHUB_TOKEN]"), "{text}");
    for raw in [API_KEY, TOKEN] {
        assert!(!text.contains(raw), "{text}");
        assert!(!fs::read_to_string(&saved).unwrap().contains(raw));
    }
    daemon.close();

    let scrollback = fixture
        .worktree(&summary)
        .join(format!(".context/terminals/{}.log", shell.id));
    let saved = String::from_utf8_lossy(&fs::read(&scrollback).unwrap()).into_owned();
    assert!(saved.contains("[redacted:GITHUB_TOKEN]"), "{saved}");
    assert!(
        !saved.contains(API_KEY) && !saved.contains(TOKEN),
        "{saved}"
    );
    logs.assert_clean(&[API_KEY, TOKEN, CLIENT_SECRET]);
}
