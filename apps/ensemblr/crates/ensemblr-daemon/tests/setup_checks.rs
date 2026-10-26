//! The setup checks through the socket (phase 15 plan §5 B1, B4): with
//! only Codex installed Ensemblr reads as ready and the other Harnesses as
//! optional; a signed-out `gh` offers the copy fix and nothing runs it; a
//! recheck of one check runs that one again. Every program is a fake under
//! the test's directory, so no test runs the user's own `claude`, `codex`,
//! `pi` or `gh`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_client::Client;
use ensemblr_client::settings::{Followed, SetupSubscription};
use ensemblr_core::HarnessId;
use ensemblr_core::paths::Places;
use ensemblr_core::setup::{
    CheckId, CheckProblem, CheckState, Fix, HarnessProblem, Role, SetupReport,
};
use ensemblr_daemon::{Config, Daemon};

/// Long enough for a slow machine's probe, short enough that a hang fails.
const PATIENCE: Duration = Duration::from_secs(40);

/// A program at `directory/name` running `script`.
fn program(directory: &Path, name: &str, script: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A `gh` that logs each call's arguments to `log` beside it, prints its
/// version, and is signed in when `signed-in` is there beside it.
fn fake_gh(bin: &Path) -> PathBuf {
    program(
        bin,
        "gh",
        r#"here="$(dirname "$0")"
printf '%s\n' "$*" >> "$here/log"
case "$1" in
  --version) echo 'gh version 2.62.0 (2024-11-06)' ;;
  auth)
    if [ -f "$here/signed-in" ]; then echo 'Logged in to github.com account octocat'; exit 0; fi
    echo 'You are not logged into any GitHub hosts. To log in, run: gh auth login' >&2
    exit 1 ;;
  *) exit 2 ;;
esac"#,
    )
}

/// A daemon under `directory` whose config.json names `claude`, `codex` and
/// `pi`, running `gh`; it looks for the Harnesses when `harnesses`.
async fn daemon(directory: &Path, programs: [&Path; 3], gh: PathBuf, harnesses: bool) -> Daemon {
    let places = Places::under(&directory.join("dirs"));
    fs::create_dir_all(&places.config_dir).unwrap();
    let [claude, codex, pi] = programs;
    let config = serde_json::json!({
        "schemaVersion": 1,
        "repositoryDefaults": {
            "claudeExecutablePath": claude,
            "codexExecutablePath": codex,
            "piExecutablePath": pi,
        },
    });
    fs::write(places.config_file(), config.to_string()).unwrap();
    Daemon::start(Config {
        gh,
        harnesses,
        ..Config::new(places)
    })
    .await
    .unwrap()
}

/// The report once every check `settled` names has an answer.
async fn until(subscription: &mut SetupSubscription, settled: &[CheckId]) -> SetupReport {
    let done = |report: &SetupReport| {
        report.checks.iter().all(|check| {
            !settled.contains(&check.id)
                || !matches!(check.state, CheckState::Pending | CheckState::Running)
        })
    };
    let mut report = subscription.current().clone();
    tokio::time::timeout(PATIENCE, async {
        while !done(&report) {
            match subscription.next().await.unwrap() {
                Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                Followed::Disconnected => {}
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the checks didn't settle: {report:#?}"));
    report
}

fn check(report: &SetupReport, id: CheckId) -> &ensemblr_core::setup::Check {
    report.checks.iter().find(|check| check.id == id).unwrap()
}

const HARNESSES: [CheckId; 3] = [
    CheckId::Harness(HarnessId::ClaudeCode),
    CheckId::Harness(HarnessId::Codex),
    CheckId::Harness(HarnessId::Pi),
];

#[tokio::test(flavor = "multi_thread")]
async fn only_codex_installed_reads_ready() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let codex = program(
        &bin,
        "codex",
        "case \"$1\" in --version) echo 'codex-cli 0.163.0' ;; login) exit 0 ;; esac",
    );
    let nothing = bin.join("nothing");
    let gh = fake_gh(&bin);
    let daemon = daemon(directory.path(), [&nothing, &codex, &nothing], gh, true).await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();

    let report = until(&mut subscription, &HARNESSES).await;

    assert!(report.ready, "{report:#?}");
    let codex = check(&report, HARNESSES[1]);
    assert!(codex.state.passes(), "{codex:?}");
    assert_eq!(codex.role, Role::OneOf);
    for other in [HARNESSES[0], HARNESSES[2]] {
        let other = check(&report, other);
        assert_eq!(other.role, Role::Optional, "{other:?}");
        assert_eq!(
            other.state,
            CheckState::Failed(CheckProblem::Harness {
                problem: HarnessProblem::NotInstalled
            })
        );
        assert!(
            other
                .fixes
                .iter()
                .any(|fix| matches!(fix, Fix::ChooseExecutable { .. }))
        );
    }
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn gh_signed_out_offers_the_copy_fix_and_runs_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let gh = fake_gh(&bin);
    let nothing = bin.join("nothing");
    let daemon = daemon(directory.path(), [&nothing; 3], gh, false).await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    let gh_checks = [CheckId::GhInstalled, CheckId::GhSignedIn];

    let report = until(&mut subscription, &gh_checks).await;

    assert!(check(&report, CheckId::GhInstalled).state.passes());
    let signed_in = check(&report, CheckId::GhSignedIn);
    assert_eq!(
        signed_in.state,
        CheckState::Failed(CheckProblem::GhSignedOut)
    );
    assert_eq!(
        signed_in.fixes,
        [Fix::Copy {
            command: "gh auth login --hostname github.com".to_owned()
        }]
    );
    // Nothing for the Harnesses: this daemon looks for none.
    assert!(!report.ready);
    let ran = fs::read_to_string(bin.join("log")).unwrap();
    assert_eq!(
        ran.lines().collect::<Vec<_>>(),
        ["--version", "auth status --hostname github.com --active"]
    );

    // Signed in in a terminal, then Check again on that one check.
    fs::write(bin.join("signed-in"), "").unwrap();
    client
        .recheck_setup(Some(vec![CheckId::GhSignedIn]))
        .await
        .unwrap();
    let mut rechecked = until(&mut subscription, &gh_checks).await;
    // The recheck's first word may be the running state.
    while !check(&rechecked, CheckId::GhSignedIn).state.passes() {
        rechecked = match tokio::time::timeout(PATIENCE, subscription.next())
            .await
            .unwrap()
            .unwrap()
        {
            Followed::Changed(now) | Followed::Resubscribed(now) => now,
            Followed::Disconnected => rechecked,
        };
    }
    assert_eq!(check(&rechecked, CheckId::GhSignedIn).fixes, []);
    daemon.shutdown().await;
}
