//! The Harnesses the daemon offers (phase 6 plan §3.4, §5.1 #13–14): a
//! daemon that runs the fake offers only the fake and its scripts as
//! models; a model no Harness offers is refused; and each way a Harness
//! fails to run has its code, from fake programs config.json names, so no
//! test ever runs the user's own `claude`, `codex` or `pi`. A daemon
//! configured as the tests' are (`Config::harnesses` off) runs none of
//! them, not even the ones config.json names.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_core::paths::Places;
use ensemblr_core::{HarnessId, WorkspaceId};
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_fake_harness::FakeConfig;
use ensemblr_protocol::{
    ChatTabRequest, ChatTabResponse, Failure, HarnessInfo, NewSession, Request, Response,
};

/// A daemon under `directory` running the bench's scripts on the fake.
fn with_fake(directory: &Path) -> InProcess {
    let scripts = ensemblr_fake_harness::load_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts"),
    )
    .unwrap();
    InProcess::open(Config {
        fake: Some(FakeConfig::new(scripts)),
        ..Config::new(Places::under(directory)).without_file_watching()
    })
    .unwrap()
}

async fn harnesses(daemon: &InProcess, request: Request) -> Vec<HarnessInfo> {
    match daemon.request(request).await.unwrap() {
        Response::Harnesses { harnesses } => harnesses,
        other => panic!("{other:?}"),
    }
}

fn start(model: &str) -> Request {
    Request::StartSession(NewSession {
        prompt_id: None,
        id: None,
        workspace: WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
        model: Some(model.to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    })
}

#[tokio::test]
async fn a_daemon_that_runs_the_fake_offers_only_the_fake_and_its_scripts() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = with_fake(directory.path());

    let listed = harnesses(&daemon, Request::ListHarnesses).await;
    let probed = harnesses(&daemon, Request::ProbeHarnesses).await;
    let Response::Models { catalogue } = daemon.request(Request::ListModels).await.unwrap() else {
        panic!("no catalogue");
    };

    assert_eq!(listed, probed);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].harness, HarnessId::Fake);
    assert!(listed[0].readiness.is_ready());
    assert_eq!(catalogue.groups.len(), 1);
    let ids: Vec<&str> = catalogue.groups[0]
        .models
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert!(ids.contains(&"fake/e2e"), "{ids:?}");
    assert!(ids.iter().all(|id| id.starts_with("fake/")), "{ids:?}");
    daemon.close();
}

/// A program at `directory/name` running `script`.
fn program(directory: &Path, name: &str, script: &str, mode: u32) -> PathBuf {
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    path
}

/// A daemon without the fake, whose config.json names `claude`, `codex`
/// and `pi`, and the `muse` beside `claude`, and which looks for them if
/// `harnesses`.
fn naming(directory: &Path, [claude, codex, pi]: [&Path; 3], harnesses: bool) -> InProcess {
    let places = Places::under(directory);
    fs::create_dir_all(&places.config_dir).unwrap();
    let config = serde_json::json!({
        "schemaVersion": 1,
        "repositoryDefaults": {
            "claudeExecutablePath": claude,
            "codexExecutablePath": codex,
            "piExecutablePath": pi,
            "museExecutablePath": claude.with_file_name("muse"),
        },
    });
    fs::write(places.config_file(), config.to_string()).unwrap();
    InProcess::open(Config {
        harnesses,
        ..Config::new(places).without_file_watching()
    })
    .unwrap()
}

#[tokio::test]
async fn a_daemon_configured_for_tests_starts_no_harness() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let ran = directory.path().join("ran");
    let record = format!("echo \"$0 $*\" >> '{}'", ran.display());
    let programs =
        ["claude", "codex", "pi", "muse"].map(|name| program(&bin, name, &record, 0o755));
    let [claude, codex, pi, _muse] = &programs;
    let daemon = naming(&directory.path().join("a"), [claude, codex, pi], false);

    let found = harnesses(&daemon, Request::ProbeHarnesses).await;
    let started = daemon.request(start("claude-code/opus")).await;

    assert_eq!(found, []);
    assert_eq!(
        started,
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::ClaudeCode
        })
    );
    assert!(!ran.exists(), "{}", fs::read_to_string(&ran).unwrap());
    daemon.close();
}

#[tokio::test]
async fn a_draft_asks_for_the_commands_of_the_harness_a_new_session_opens_on() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = with_fake(directory.path());
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());

    let asked = |harness| {
        daemon.request(Request::ChatTab(ChatTabRequest::ListCommands {
            workspace,
            harness,
        }))
    };
    let default = asked(None).await.unwrap();
    let codex = asked(Some(HarnessId::Codex)).await.unwrap();

    for answer in [default, codex] {
        let Response::ChatTab(ChatTabResponse::Commands { commands }) = &answer else {
            panic!("{answer:?}");
        };
        let names: Vec<_> = commands
            .iter()
            .map(|command| command.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["factory:adopt", "factory:build", "factory:maintain"]
        );
    }
    daemon.close();
}
