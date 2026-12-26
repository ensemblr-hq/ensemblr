//! The fake Harness runs only when the daemon is told to (phase 5 plan
//! §3.1): a daemon's default config refuses `fake/…` models, a model id
//! must name a Harness, and the fake's variables either read or stop the
//! daemon from starting.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_core::product::Channel;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_daemon::{Config, FakeEnvError, fake_from_env_for};
use ensemblr_protocol::{Failure, NewSession, Request};

const FAKE_HARNESS: &str = "ENSEMBLR_FAKE_HARNESS";
const FAKE_SCRIPTS: &str = "ENSEMBLR_FAKE_SCRIPTS";
const FAKE_RATE: &str = "ENSEMBLR_FAKE_RATE";
const FAKE_SEED: &str = "ENSEMBLR_FAKE_SEED";
const FAKE_STAMP_EVERY: &str = "ENSEMBLR_FAKE_STAMP_EVERY";
const FAKE_STALL_MS: &str = "ENSEMBLR_FAKE_STALL_MS";

/// The scripts the daemon's tests and the bench play.
fn scripts() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../bench/scripts")
        .to_str()
        .unwrap()
        .to_owned()
}

/// What `fake_from_env_for` reads when these are the variables set.
fn vars<'a>(set: &'a [(&'static str, String)]) -> impl Fn(&str) -> Option<OsString> + use<'a> {
    move |name| {
        set.iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    }
}

fn start(model: &str) -> Request {
    Request::StartSession(NewSession {
        prompt_id: None,
        id: None,
        workspace: WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
        model: Some(model.to_owned()),
        thinking: None,
        prompt: Some(ensemblr_core::message::Message::text("go")),
        modes: None,
        linked: Vec::new(),
        worktree: None,
    })
}

#[tokio::test]
async fn a_daemon_without_the_fake_refuses_its_models_and_ids_that_name_no_harness() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = InProcess::open(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path())).without_file_watching()
    })
    .unwrap();

    let fake = daemon.request(start("fake/e2e")).await;
    let unknown = daemon.request(start("vibe/x")).await;
    let later = daemon.request(start("claude-code/opus")).await;

    assert_eq!(
        fake,
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::Fake
        })
    );
    assert_eq!(
        unknown,
        Err(Failure::UnknownModel {
            model: "vibe/x".to_owned()
        })
    );
    assert_eq!(
        later,
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::ClaudeCode
        })
    );
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let message = Request::SendMessage {
        prompt_id: None,
        session,
        message: ensemblr_core::message::Message::text("hello"),
        how: ensemblr_core::followup::SendHow::Auto,
    };
    assert_eq!(
        daemon.request(message).await,
        Err(Failure::UnknownSession { session })
    );
    daemon.close();
}

#[test]
fn the_fake_is_off_unless_its_switch_is_one() {
    assert!(
        fake_from_env_for(Channel::Release, vars(&[]))
            .unwrap()
            .is_none()
    );
    let scripts = (FAKE_SCRIPTS, scripts());
    for off in ["0", "true", ""] {
        let set = [(FAKE_HARNESS, off.to_owned()), scripts.clone()];
        assert!(
            fake_from_env_for(Channel::Release, vars(&set))
                .unwrap()
                .is_none(),
            "{off:?}"
        );
    }
}

#[test]
fn the_switch_without_an_absolute_scripts_directory_is_refused() {
    let on = (FAKE_HARNESS, "1".to_owned());

    let unset = fake_from_env_for(Channel::Release, vars(std::slice::from_ref(&on)));
    let relative = fake_from_env_for(
        Channel::Release,
        vars(&[on, (FAKE_SCRIPTS, "bench/scripts".to_owned())]),
    );

    assert!(
        matches!(unset, Err(FakeEnvError::Scripts { .. })),
        "{unset:?}"
    );
    assert!(
        matches!(relative, Err(FakeEnvError::Scripts { .. })),
        "{relative:?}"
    );
}

#[test]
fn a_value_that_does_not_read_is_refused() {
    for (variable, value) in [
        (FAKE_RATE, "0"),
        (FAKE_RATE, "fast"),
        (FAKE_RATE, "-2"),
        (FAKE_SEED, "-1"),
        (FAKE_STAMP_EVERY, "0"),
        (FAKE_STALL_MS, "5ms"),
    ] {
        let set = [
            (FAKE_HARNESS, "1".to_owned()),
            (FAKE_SCRIPTS, scripts()),
            (variable, value.to_owned()),
        ];

        let refused = fake_from_env_for(Channel::Release, vars(&set));

        assert!(
            matches!(
                &refused,
                Err(FakeEnvError::Invalid { variable: named, value: read })
                    if *named == variable && read == value
            ),
            "{variable}={value}: {refused:?}"
        );
    }
}

#[test]
fn the_variables_set_the_fake() {
    let set = [
        (FAKE_HARNESS, "1".to_owned()),
        (FAKE_SCRIPTS, scripts()),
        (FAKE_RATE, "2.5".to_owned()),
        (FAKE_SEED, "7".to_owned()),
        (FAKE_STAMP_EVERY, "4".to_owned()),
        (FAKE_STALL_MS, "5".to_owned()),
    ];

    let config = fake_from_env_for(Channel::Release, vars(&set))
        .unwrap()
        .unwrap();
    let defaults = fake_from_env_for(Channel::Release, vars(&set[..2]))
        .unwrap()
        .unwrap();

    assert!(config.scripts.contains_key("e2e"));
    assert!((config.rate - 2.5).abs() < f64::EPSILON);
    assert_eq!(config.seed, 7);
    assert_eq!(config.stamp_every.map(u32::from), Some(4));
    assert_eq!(config.stall, Some(Duration::from_millis(5)));
    assert!((defaults.rate - 1.0).abs() < f64::EPSILON);
    assert_eq!(
        (defaults.seed, defaults.stamp_every, defaults.stall),
        (1, None, None)
    );
}
