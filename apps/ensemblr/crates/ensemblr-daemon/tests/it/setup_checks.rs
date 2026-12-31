//! The setup checks through the socket (phase 15 plan §5 B1, B4): with
//! only Codex installed Ensemblr reads as ready and the other Harnesses as
//! optional; a signed-out `gh` offers the copy fix and nothing runs it; a
//! recheck of one check runs that one again; a root change checks the new
//! root, Child worktrees included. Every program is a fake under
//! the test's directory, so no test runs the user's own `claude`, `codex`,
//! `pi` or `gh`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;
use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_client::Client;
use ensemblr_client::settings::{Followed, SetupSubscription};
use ensemblr_core::HarnessId;
use ensemblr_core::paths::Places;
use ensemblr_core::root::{ManagedDir, RootProblem};
use ensemblr_core::setup::{
    CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem, Program, Role, SetupReport,
};
use ensemblr_daemon::{Config, Daemon};

use crate::support::setup::{CODEX_APP_SERVER, fake_muse, name_harness_programs, program};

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
    daemon_with_git(directory, programs, gh, harnesses, PathBuf::from("git")).await
}

/// [`daemon`], running `git`.
async fn daemon_with_git(
    directory: &Path,
    programs: [&Path; 3],
    gh: PathBuf,
    harnesses: bool,
    git: PathBuf,
) -> Daemon {
    let places = Places::under(&directory.join("dirs"));
    name_harness_programs(&places, programs);
    Daemon::start(Config {
        gh,
        git,
        harnesses,
        ..Config::new(places).without_file_watching()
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
    let mut report = subscription.start().clone();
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

/// Whether nothing in `report` warns: every check that failed is optional.
fn quiet(report: &SetupReport) -> bool {
    report
        .checks
        .iter()
        .all(|check| !matches!(check.state, CheckState::Failed(_)) || check.role == Role::Optional)
}

/// The record 0.3.5 wrote in the data directory after it adopted `root` from
/// Ensemblr 0.2.
fn adoption_record(root: &Path) -> String {
    format!(
        r#"{{"root":{},"fingerprint":"{}","root_identity":{{"device":1,"inode":2}}}}"#,
        serde_json::Value::from(root.to_str().unwrap()),
        "ab".repeat(32),
    )
}

/// The root check of a daemon under `directory` whose root holds content of
/// its own, with `record` of that root as its `cutover-applied` file.
async fn root_check_with_content(
    directory: &Path,
    record: impl FnOnce(&Path) -> Option<String>,
) -> CheckState {
    let places = Places::under(&directory.join("dirs"));
    fs::create_dir_all(places.root.join("skills")).unwrap();
    fs::write(places.root.join("skills/note.txt"), "kept from 0.2\n").unwrap();
    fs::create_dir_all(&places.data_dir).unwrap();
    if let Some(record) = record(&places.root.canonicalize().unwrap()) {
        fs::write(places.data_dir.join("cutover-applied"), record).unwrap();
    }
    let bin = directory.join("bin");
    let nothing = bin.join("nothing");
    let gh = fake_gh(&bin);
    let daemon = daemon(directory, [&nothing; 3], gh, false).await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    let report = until(&mut subscription, &[CheckId::Root]).await;
    let state = check(&report, CheckId::Root).state.clone();
    daemon.shutdown().await;
    state
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_adopted_from_0_2_passes_with_content_of_its_own() {
    let directory = tempfile::tempdir().unwrap();

    let state = root_check_with_content(directory.path(), |root| Some(adoption_record(root))).await;

    assert_eq!(state, CheckState::Passed);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_with_content_of_its_own_is_refused_unless_its_record_names_it() {
    for record in [
        Some(adoption_record(Path::new("/another/root"))),
        Some("not a record".to_owned()),
        None,
    ] {
        let directory = tempfile::tempdir().unwrap();

        let state = root_check_with_content(directory.path(), |_| record.clone()).await;

        assert!(
            matches!(
                state,
                CheckState::Failed(CheckProblem::Root {
                    problem: RootProblem::UnmanagedContent { .. }
                })
            ),
            "{record:?}: {state:?}"
        );
    }
}

/// A `codex` that reads its version and is signed in when `signed_in`.
fn fake_codex(bin: &Path, signed_in: bool) -> PathBuf {
    let login = i32::from(!signed_in);
    program(
        bin,
        "codex",
        &[
            "case \"$1\" in\n  --version) echo 'codex-cli 0.166.0' ;;\n",
            &format!("  login) exit {login} ;;\n"),
            CODEX_APP_SERVER,
            "esac",
        ]
        .concat(),
    )
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Muse driver (packages D1 and D2)"]
/// Checks what setup says of a `muse` that is too old, signed out or ready.
async fn muse_reads_as_too_old_signed_out_or_ready() {
    let too_old = CheckState::Failed(CheckProblem::Harness {
        problem: HarnessProblem::TooOld {
            needed: "1.5.5".to_owned(),
        },
    });
    let signed_out = CheckState::Failed(CheckProblem::Harness {
        problem: HarnessProblem::NotSignedIn,
    });
    for (version, signed_in, state) in [
        ("1.5.1", true, Some(too_old)),
        ("1.5.5", false, Some(signed_out)),
        ("1.5.5", true, None),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let bin = directory.path().join("bin");
        fake_muse(&bin, version, signed_in);
        let nothing = bin.join("nothing");
        let gh = fake_gh(&bin);
        let daemon = daemon(directory.path(), [&nothing, &nothing, &nothing], gh, true).await;
        let client = Client::connect(daemon.socket(), "setup test")
            .await
            .unwrap();
        let mut subscription = client.subscribe_setup().await.unwrap();

        let report = until(&mut subscription, &HARNESSES).await;

        let muse = check(&report, HARNESSES[3]);
        match state {
            Some(state) => assert_eq!(muse.state, state, "{version} {signed_in}"),
            None => assert!(muse.state.passes(), "{muse:?}"),
        }
        daemon.shutdown().await;
    }
}

/// A `claude` that reads its version and isn't signed in.
fn signed_out_claude(bin: &Path) -> PathBuf {
    program(
        bin,
        "claude",
        r#"case "$1" in --version) echo '2.1.296 (Claude Code)' ;; auth) echo '{"loggedIn": false}'; exit 1 ;; esac"#,
    )
}

const HARNESSES: [CheckId; 4] = [
    CheckId::Harness(HarnessId::ClaudeCode),
    CheckId::Harness(HarnessId::Codex),
    CheckId::Harness(HarnessId::Pi),
    CheckId::Harness(HarnessId::Muse),
];

#[tokio::test(flavor = "multi_thread")]
/// Checks that Codex makes setup ready while missing Harnesses stay optional.
async fn only_codex_installed_reads_ready() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let codex = fake_codex(&bin, true);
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
    for other in [HARNESSES[0], HARNESSES[2], HARNESSES[3]] {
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
async fn a_signed_in_harness_that_cannot_list_models_is_unreadable() {
    use ensemblr_client::Readiness;

    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let codex = program(
        &bin,
        "codex",
        "case \"$1\" in --version) echo 'codex-cli 0.166.0' ;; login) exit 0 ;; *) exit 2 ;; esac",
    );
    let nothing = bin.join("nothing");
    let daemon = daemon(
        directory.path(),
        [&nothing, &codex, &nothing],
        fake_gh(&bin),
        true,
    )
    .await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();

    let harnesses = client.probe_harnesses().await.unwrap();
    let codex = harnesses
        .iter()
        .find(|info| info.harness == HarnessId::Codex)
        .unwrap();
    assert_eq!(codex.readiness, Readiness::ModelsUnreadable);
    daemon.shutdown().await;
}

/// Checks automatic read-only probes and offers sign-in only on user request.
#[tokio::test(flavor = "multi_thread")]
async fn gh_signed_out_offers_the_sign_in_and_runs_nothing_until_asked() {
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
    assert!(
        matches!(
            signed_in.fixes.as_slice(),
            [Fix::SignIn { program: Program::Gh, copy, .. }]
                if copy == "gh auth login --hostname github.com"
        ),
        "{:?}",
        signed_in.fixes
    );
    assert!(!report.ready);
    let ran = fs::read_to_string(bin.join("log")).unwrap();
    let mut calls = ran.lines().collect::<Vec<_>>();
    calls.sort_unstable();
    assert_eq!(
        calls,
        [
            "--version",
            "auth status --hostname github.com --active",
            "config get git_protocol",
        ]
    );

    fs::write(bin.join("signed-in"), "").unwrap();
    client
        .recheck_setup(Some(vec![CheckId::GhSignedIn]))
        .await
        .unwrap();
    let mut rechecked = until(&mut subscription, &gh_checks).await;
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

#[tokio::test(flavor = "multi_thread")]
async fn one_usable_harness_with_the_others_missing_or_signed_out_is_healthy() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let claude = signed_out_claude(&bin);
    let codex = fake_codex(&bin, true);
    let nothing = bin.join("nothing");
    let gh = fake_gh(&bin);
    fs::write(bin.join("signed-in"), "").unwrap();
    let daemon = daemon(directory.path(), [&claude, &codex, &nothing], gh, true).await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();

    let report = until(&mut subscription, &HARNESSES).await;

    assert!(report.ready, "{report:#?}");
    assert_eq!(
        check(&report, HARNESSES[0]).state,
        CheckState::Failed(CheckProblem::Harness {
            problem: HarnessProblem::NotSignedIn
        })
    );
    assert!(quiet(&report), "{report:#?}");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_usable_harness_warns() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let claude = signed_out_claude(&bin);
    let codex = fake_codex(&bin, false);
    let nothing = bin.join("nothing");
    let gh = fake_gh(&bin);
    let daemon = daemon(directory.path(), [&claude, &codex, &nothing], gh, true).await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();

    let report = until(&mut subscription, &HARNESSES).await;

    assert!(!report.ready, "{report:#?}");
    assert!(!quiet(&report));
    for harness in HARNESSES {
        assert_eq!(check(&report, harness).role, Role::OneOf);
    }
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn git_missing_warns_even_with_a_usable_harness() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let codex = fake_codex(&bin, true);
    let nothing = bin.join("nothing");
    let gh = fake_gh(&bin);
    let daemon = daemon_with_git(
        directory.path(),
        [&nothing, &codex, &nothing],
        gh,
        true,
        nothing.clone(),
    )
    .await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();

    let mut settled = HARNESSES.to_vec();
    settled.push(CheckId::Git);
    let report = until(&mut subscription, &settled).await;

    assert!(report.ready, "{report:#?}");
    let git = check(&report, CheckId::Git);
    assert_eq!(git.state, CheckState::Failed(CheckProblem::GitMissing));
    assert_eq!(git.role, Role::Needed);
    assert!(!quiet(&report));
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_change_checks_the_new_root_and_counts_its_child_worktrees_as_ensemblrs() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let nothing = bin.join("nothing");
    let gh = fake_gh(&bin);
    let daemon = daemon(directory.path(), [&nothing; 3], gh, false).await;
    let client = Client::connect(daemon.socket(), "setup test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    until(&mut subscription, &[CheckId::Root]).await;
    // A Child worktree where the daemon cuts one.
    let chosen = directory.path().join("chosen");
    let child = Places {
        root: chosen.clone(),
        ..Places::under(directory.path())
    }
    .worktrees()
    .join("demo/mozart/bach");
    fs::create_dir_all(&child).unwrap();

    client.set_root(chosen.clone()).await.unwrap();
    let judged = |report: &SetupReport| {
        let root = check(report, CheckId::Root);
        root.facts.contains(&Fact::Path(chosen.clone()))
            && !matches!(root.state, CheckState::Pending | CheckState::Running)
    };
    let mut report = subscription.start().clone();
    tokio::time::timeout(PATIENCE, async {
        while !judged(&report) {
            if let Followed::Changed(now) | Followed::Resubscribed(now) =
                subscription.next().await.unwrap()
            {
                report = now;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the chosen root was never judged: {report:#?}"));

    assert_eq!(
        check(&report, CheckId::Root).state,
        CheckState::Warning(CheckProblem::RootShared {
            dirs: vec![ManagedDir::Worktrees]
        })
    );
    daemon.shutdown().await;
}

/// Checks a slow protocol read runs beside sign-in and only supported stdout becomes a fact.
#[tokio::test(flavor = "multi_thread")]
async fn gh_protocol_probe_runs_beside_sign_in_and_ignores_stderr() {
    let directory = tempfile::tempdir().unwrap();
    let bin = directory.path().join("bin");
    let gh = program(
        &bin,
        "gh",
        r#"here="$(dirname "$0")"
case "$1" in
--version) echo 'gh version 2.62.0' ;;
config)
    while [ ! -f "$here/auth-probed" ]; do sleep 0.01; done
    echo 'configuration warning' >&2
    echo ' ssh ' ;;
auth)
    touch "$here/auth-probed"
    echo 'Logged in to github.com account octocat' ;;
esac"#,
    );
    let nothing = bin.join("nothing");
    let daemon = daemon(directory.path(), [&nothing; 3], gh, false).await;
    let client = Client::connect(daemon.socket(), "protocol concurrency test")
        .await
        .unwrap();
    let mut subscription = client.subscribe_setup().await.unwrap();
    let report = until(
        &mut subscription,
        &[CheckId::GhInstalled, CheckId::GhSignedIn],
    )
    .await;
    assert!(
        check(&report, CheckId::GhInstalled)
            .facts
            .contains(&Fact::GitProtocol("ssh".into()))
    );
    assert!(check(&report, CheckId::GhSignedIn).state.passes());
    daemon.shutdown().await;
}
