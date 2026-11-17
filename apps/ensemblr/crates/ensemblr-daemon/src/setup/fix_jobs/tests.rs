use std::time::Duration;

use ensemblr_harness::{ChildRun, RunOptions};
use tokio::process::Command;
use tokio::sync::oneshot;

use super::{wait, wait_for};

fn finished_run() -> ChildRun {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "exit 0"]);
    ChildRun::start(&mut command, RunOptions::new(Duration::from_secs(30))).unwrap()
}

async fn finished() -> ChildRun {
    let run = finished_run();
    for _ in 0..100 {
        if run.is_finished() {
            break;
        }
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
