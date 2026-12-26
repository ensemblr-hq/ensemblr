use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::process::Command;

use super::{ChildEnd, ChildRun, EndKind, RunOptions, clean};

fn shell(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

fn options() -> RunOptions {
    RunOptions::new(Duration::from_secs(30))
}

/// Polls `done` for up to 30 s and returns whether it came true.
async fn eventually(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..600 {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[tokio::test]
async fn a_program_that_exits_cleanly_succeeded_and_its_lines_are_kept() {
    let run = ChildRun::start(&mut shell("echo one; echo two >&2"), options()).unwrap();

    let ended = run.end().await;

    assert!(ended.succeeded());
    assert_eq!(ended.problem("the installer"), None);
    let mut lines = ended.lines;
    lines.sort();
    assert_eq!(lines, ["one", "two"]);
}

#[tokio::test]
async fn a_failed_program_says_its_exit_code_and_what_it_printed_last() {
    let run = ChildRun::start(&mut shell("echo 'curl: (22) 404'; exit 22"), options()).unwrap();

    let ended = run.end().await;

    assert!(!ended.succeeded());
    assert_eq!(ended.lines, ["curl: (22) 404"]);
    assert_eq!(
        ended.problem("the installer").as_deref(),
        Some("the installer failed (exit code 22).")
    );
}

#[tokio::test]
async fn only_the_last_lines_are_kept() {
    let run = ChildRun::start(
        &mut shell("for i in 1 2 3 4 5 6; do echo $i; done"),
        options().keeping(3),
    )
    .unwrap();

    assert_eq!(run.end().await.lines, ["4", "5", "6"]);
}

#[tokio::test]
async fn a_program_that_takes_too_long_is_stopped() {
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("finished");
    let script = format!("sleep 1; touch '{}'", marker.display());
    let run = ChildRun::start(
        &mut shell(&script),
        RunOptions::new(Duration::from_millis(200)),
    )
    .unwrap();

    let ended = run.end().await;

    assert_eq!(ended.kind, EndKind::TimedOut(Duration::from_millis(200)));
    assert!(
        ended
            .problem("sign-in")
            .unwrap()
            .contains("so it was stopped")
    );
    tokio::time::sleep(Duration::from_millis(1400)).await;
    assert!(!marker.exists(), "the program ran on after the limit");
}

#[tokio::test]
async fn stopping_a_run_kills_the_program_before_it_returns() {
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("finished");
    let script = format!("sleep 0.5; touch '{}'", marker.display());
    let run = ChildRun::start(&mut shell(&script), options()).unwrap();

    run.stop().await;
    tokio::time::sleep(Duration::from_millis(900)).await;

    assert!(!marker.exists());
}

#[tokio::test]
async fn a_run_dropped_before_it_ends_is_stopped() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("pid");
    let script = format!(
        "echo $$ > '{0}.tmp'; mv '{0}.tmp' '{0}'; exec sleep 60",
        file.display()
    );
    let run = ChildRun::start(&mut shell(&script), options()).unwrap();
    assert!(eventually(|| file.exists()).await, "the program starts");
    assert!(!run.is_finished());

    drop(run);

    let pid = std::fs::read_to_string(&file).unwrap();
    let gone = || {
        !std::process::Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    assert!(eventually(gone).await, "dropping the run stops the program");
}

#[tokio::test]
async fn a_run_in_its_own_group_stops_the_whole_pipeline() {
    let directory = tempfile::tempdir().unwrap();
    let marker = directory.path().join("finished");
    // The shell forks the second `sh`: killing the first alone would leave it.
    let script = format!(
        "echo started; sleep 30 | sh -c 'sleep 0.5; touch \"{}\"'",
        marker.display()
    );
    let run = ChildRun::start(&mut shell(&script), options().in_own_group()).unwrap();
    assert!(eventually(|| !run.lines().is_empty()).await);

    run.stop().await;
    tokio::time::sleep(Duration::from_millis(1000)).await;

    assert!(!marker.exists(), "a child of the program outlived the stop");
}

#[tokio::test]
async fn its_input_stays_open_when_asked() {
    // `cat` ends at once, successfully, on a closed input.
    let held = ChildRun::start(
        &mut shell("cat > /dev/null"),
        RunOptions::new(Duration::from_millis(300)).holding_input_open(),
    )
    .unwrap();
    let closed = ChildRun::start(&mut shell("cat > /dev/null"), options()).unwrap();

    assert!(matches!(held.end().await.kind, EndKind::TimedOut(_)));
    assert!(closed.end().await.succeeded());
}

#[tokio::test]
async fn a_caller_hears_each_line_as_it_arrives_and_can_read_what_was_printed_so_far() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let heard = Arc::clone(&heard);
        Arc::new(move |line: &str| heard.lock().unwrap().push(line.to_owned()))
    };
    let run = ChildRun::start(
        &mut shell("echo '! First copy your one-time code: ABCD-1234' >&2; sleep 30"),
        options().on_line(sink),
    )
    .unwrap();

    assert!(eventually(|| !heard.lock().unwrap().is_empty()).await);

    assert_eq!(
        *heard.lock().unwrap(),
        ["! First copy your one-time code: ABCD-1234"]
    );
    assert_eq!(run.lines(), ["! First copy your one-time code: ABCD-1234"]);
    assert!(!run.is_finished());
    run.stop().await;
}

#[test]
fn colour_codes_and_carriage_returns_are_left_out_of_a_line() {
    assert_eq!(
        clean("\u{1b}[1;32mone-time code\u{1b}[0m: AB-12\r"),
        "one-time code: AB-12"
    );
    assert_eq!(clean("\u{1b}]0;title\u{7}installed"), "installed");
    assert_eq!(clean(&"x".repeat(5000)).len(), 2000);
}

#[test]
fn a_problem_names_how_a_run_ended_without_an_exit_code() {
    let ended = ChildEnd {
        kind: EndKind::Lost("its task is gone".to_owned()),
        lines: Vec::new(),
    };

    assert_eq!(
        ended.problem("the sign-in").as_deref(),
        Some("Lost track of the sign-in: its task is gone")
    );
    assert!(!ended.succeeded());
}

#[tokio::test]
async fn output_that_isnt_utf8_does_not_stop_the_reading_or_kill_the_program() {
    // A reader that gave up at the odd byte would drop the pipe, and the
    // next write would end the program with SIGPIPE (exit 141).
    let run = ChildRun::start(
        &mut shell("printf 'before\\n\\377odd\\n'; sleep 0.3; echo after"),
        options(),
    )
    .unwrap();

    let ended = run.end().await;

    assert!(ended.succeeded(), "{:?}", ended.kind);
    assert_eq!(ended.lines.len(), 3, "{:?}", ended.lines);
    assert!(
        ended.lines.contains(&"after".to_owned()),
        "{:?}",
        ended.lines
    );
}

#[tokio::test]
async fn a_line_without_end_is_cut_at_the_buffer_and_the_lines_after_it_still_arrive() {
    let run = ChildRun::start(
        &mut shell("head -c 300000 /dev/zero | tr '\\0' x; echo; echo tail"),
        options(),
    )
    .unwrap();

    let ended = run.end().await;

    assert!(ended.succeeded());
    assert_eq!(ended.lines.last().map(String::as_str), Some("tail"));
}
