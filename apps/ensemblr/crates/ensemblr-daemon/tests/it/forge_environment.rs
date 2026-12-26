//! The forge CLIs get the login shell's variables (phase 27, ADR 0240): a
//! child of the daemon sees them, and neither a log line nor the
//! diagnostics bundle ever holds a value, only the names.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::fs;

use crate::support::integrations::capture;
use crate::support::{Fixture, add_project, create, new_workspace};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::settings::{AppFacts, SettingsRequest, SettingsResponse};
use ensemblr_protocol::{Request, Response, SourceRequest};

/// A GitLab token the login shell sets.
const GITLAB_SECRET: &str = "glpat-secret-1";

/// A GitHub token the login shell sets.
const GITHUB_SECRET: &str = "ghp-secret-2";

/// The variables ADR 0240 names.
const FORGE_VARIABLES: [&str; 15] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "GH_HOST",
    "GH_CONFIG_DIR",
    "GITLAB_TOKEN",
    "GITLAB_ACCESS_TOKEN",
    "OAUTH_TOKEN",
    "GITLAB_HOST",
    "GITLAB_URI",
    "GL_HOST",
    "GITLAB_API_HOST",
    "GITLAB_API_PROTOCOL",
    "GLAB_CONFIG_DIR",
];

/// The environment of a login shell that sets two tokens and a host.
fn login_shell() -> Vec<(OsString, OsString)> {
    [
        ("GITLAB_TOKEN", GITLAB_SECRET),
        ("GH_TOKEN", GITHUB_SECRET),
        ("GITLAB_HOST", "git.example.org"),
        ("PATH", "/login/bin"),
    ]
    .map(|(name, value)| (OsString::from(name), OsString::from(value)))
    .into()
}

/// A daemon on `fixture` whose login shell is [`login_shell`].
fn open(fixture: &Fixture) -> InProcess {
    let _logs = capture();
    InProcess::open(fixture.config().with_login_environment(login_shell())).unwrap()
}

/// The diagnostics bundle's text.
async fn bundle(daemon: &InProcess) -> String {
    let answer = daemon
        .request(Request::Settings(SettingsRequest::DiagnosticsBundle {
            app: AppFacts {
                version: "ensemblr-app 0.0.0".to_owned(),
                display: None,
                chrome: "linux-csd".to_owned(),
                scale_percent: 100,
                window_width: 1280,
                window_height: 800,
                reduce_motion: false,
                increase_contrast: false,
                palette: "default".to_owned(),
            },
        }))
        .await
        .unwrap();
    let Response::Settings(SettingsResponse::Bundle { text, .. }) = answer else {
        panic!("{answer:?}");
    };
    text
}

#[tokio::test]
async fn a_gh_child_gets_the_login_shells_tokens_and_no_log_line_holds_them() {
    let fixture = Fixture::new();
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;

    create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();

    let seen = fs::read_to_string(fixture.gh.join("env")).unwrap();
    assert!(
        seen.lines()
            .any(|line| line == format!("GITLAB_TOKEN={GITLAB_SECRET}")),
        "the child didn't get GITLAB_TOKEN"
    );
    assert!(
        seen.lines()
            .any(|line| line == format!("GH_TOKEN={GITHUB_SECRET}")),
        "the child didn't get GH_TOKEN"
    );
    let log = capture().text();
    for secret in [GITLAB_SECRET, GITHUB_SECRET] {
        assert!(!log.contains(secret), "{secret} is in the log");
    }
    daemon.close();
}

#[tokio::test]
async fn the_diagnostics_bundle_names_every_forge_variable_and_holds_no_value() {
    let fixture = Fixture::new();
    let log_file = fixture.places.log_file();
    fs::create_dir_all(log_file.parent().unwrap()).unwrap();
    fs::write(&log_file, format!("auth failed with {GITLAB_SECRET}\n")).unwrap();
    let daemon = open(&fixture);

    let text = bundle(&daemon).await;

    assert!(text.contains("GITLAB_TOKEN: set"), "{text}");
    assert!(text.contains("GH_TOKEN: set"), "{text}");
    assert!(text.contains("GITLAB_HOST: set"), "{text}");
    for name in FORGE_VARIABLES {
        let listed = text
            .lines()
            .any(|line| line == format!("{name}: set") || line == format!("{name}: not set"));
        assert!(listed, "{name} isn't listed:\n{text}");
    }
    for secret in [GITLAB_SECRET, GITHUB_SECRET, "git.example.org"] {
        assert!(!text.contains(secret), "{secret} is in the bundle:\n{text}");
    }
    daemon.close();
}
