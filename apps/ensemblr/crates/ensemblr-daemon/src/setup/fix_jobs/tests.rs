use std::time::Duration;

use ensemblr_base::ClaudeSignInFailure;
use ensemblr_core::HarnessId;
use ensemblr_core::setup::{FixKind, Program, RunState, Way};
use ensemblr_harness::{ChildRun, InstallWay, RunOptions, locate_program};
use tokio::process::Command;
use tokio::sync::oneshot;

use super::{Ended, Job, wait, wait_for, wait_for_git};

#[tokio::test]
async fn a_claude_no_search_finds_says_what_was_searched_as_data() {
    const PROGRAM: &str = "ensemblr-test-no-such-claude";
    let error = locate_program(PROGRAM).await.unwrap_err();

    let Ended::Failed {
        message,
        why:
            Some(ClaudeSignInFailure::NotFound {
                program,
                directories,
            }),
        ..
    } = Ended::claude_not_found(error)
    else {
        panic!("a program that isn't found is said as data");
    };

    assert_eq!(program, PROGRAM);
    assert!(directories > 0);
    assert!(message.starts_with("Couldn't find ensemblr-test-no-such-claude in "));
}

fn finished_run() -> ChildRun {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "exit 0"]);
    ChildRun::start(&mut command, RunOptions::new(Duration::from_secs(30))).unwrap()
}

/// Returns a run that has ended, failing if it never does.
async fn finished() -> ChildRun {
    let run = finished_run();
    let deadline = tokio::time::Instant::now() + crate::PATIENCE;
    while !run.is_finished() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(run.is_finished());
    run
}

#[tokio::test]
async fn a_stop_after_a_clean_exit_keeps_the_exit() {
    let run = finished().await;
    let (stop_now, mut stop) = oneshot::channel();
    stop_now.send(()).unwrap();

    let end = wait(run, &mut stop).await;

    assert!(end.is_some_and(|end| end.succeeded()));
}

#[tokio::test]
async fn a_wait_that_goes_on_waiting_lets_the_stop_win() {
    let run = finished().await;
    let (stop_now, mut stop) = oneshot::channel();
    stop_now.send(()).unwrap();

    assert!(wait_for(run, &mut stop, false).await.is_none());
}

#[tokio::test]
async fn a_git_probe_that_hangs_lets_the_stop_win() {
    use std::os::unix::fs::PermissionsExt as _;

    let top = tempfile::tempdir().unwrap();
    let git = top.path().join("git");
    let probing = top.path().join("probing");
    std::fs::write(
        &git,
        format!("#!/bin/sh\ntouch '{}'\nsleep 30\n", probing.display()),
    )
    .unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
    let shared = crate::shared::Shared::open(crate::config::Config {
        harnesses: false,
        git,
        ..crate::config::Config::new(ensemblr_core::paths::Places::under(
            &top.path().join("dirs"),
        ))
        .without_file_watching()
    })
    .unwrap();
    let (stop_now, mut stop) = oneshot::channel();
    // Stop only once the probe runs, so a check made before it starts can't win.
    tokio::spawn(async move {
        while !probing.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let _sent = stop_now.send(());
    });

    let ended = tokio::time::timeout(crate::PATIENCE, wait_for_git(&shared, &mut stop)).await;

    assert!(matches!(ended, Ok(Ended::Stopped)));
}

#[test]
fn muse_code_installs_and_signs_in_by_its_own_jobs() {
    let muse = Program::Harness(HarnessId::Muse);

    assert_eq!(
        Job::plan(muse, FixKind::Install, Way::Vendor, true),
        Some(Job::HarnessInstall(HarnessId::Muse, InstallWay::Script))
    );
    assert_eq!(Job::plan(muse, FixKind::Install, Way::Vendor, false), None);
    let sign_in = Job::plan(muse, FixKind::SignIn, Way::Vendor, false);
    assert_eq!(sign_in, Some(Job::MuseSignIn));
    assert_eq!(sign_in.map(Job::first_state), Some(RunState::Running));
}
