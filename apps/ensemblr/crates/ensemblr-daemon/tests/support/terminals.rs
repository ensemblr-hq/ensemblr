//! Phase 9's helpers for the terminal service's tests: a fixture whose
//! `config.json` gives terminals a home of their own in the temporary
//! folder, so no Shell reads or writes the user's startup files or
//! history, and the terminal requests.

use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{Input, TerminalId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, Request, Response, SourceRequest, StartTerminal, TerminalInfo, TerminalOp,
    TerminalRequest, TerminalResponse, WorkspaceSummary,
};

use crate::support::{Fixture, add_project, create, new_workspace};

/// How long anything a terminal does may take: macOS scans a new
/// executable on its first run.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// A fixture whose `config.json` is `{"schemaVersion": 1, "environment":
/// {HOME, ZDOTDIR, …extra}}`, `extra` being more of the object's members.
pub(crate) fn fixture(extra: &str) -> (Fixture, PathBuf) {
    let fixture = Fixture::new();
    let home = fixture.temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    // Any startup file keeps zsh's first-run wizard away.
    fs::write(home.join(".zshrc"), "").unwrap();
    let home_text = home.to_str().unwrap();
    let config = format!(
        r#"{{"schemaVersion": 1, "environment": {{"HOME": "{home_text}", "ZDOTDIR": "{home_text}"{extra}}}}}"#
    );
    fs::create_dir_all(&fixture.places.config_dir).unwrap();
    fs::write(fixture.places.config_file(), config).unwrap();
    (fixture, home)
}

/// Opens the fixture's root as a Project and creates a Workspace on its
/// default branch.
pub(crate) async fn workspace(daemon: &InProcess, fixture: &Fixture) -> WorkspaceSummary {
    let project = add_project(daemon, &fixture.root).await;
    create(
        daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap()
    .0
}

async fn terminal(
    daemon: &InProcess,
    request: TerminalRequest,
) -> Result<TerminalResponse, Failure> {
    match daemon.request(Request::Terminal(request)).await? {
        Response::Terminal(answer) => Ok(answer),
        Response::Done => Ok(TerminalResponse::Text {
            text: String::new(),
        }),
        other => panic!("a terminal request answered {other:?}"),
    }
}

/// Starts a terminal in `workspace`.
pub(crate) async fn start(
    daemon: &InProcess,
    workspace: WorkspaceId,
    start: StartTerminal,
) -> Result<TerminalInfo, Failure> {
    match terminal(
        daemon,
        TerminalRequest::Start {
            workspace,
            start,
            worktree: None,
        },
    )
    .await?
    {
        TerminalResponse::Started { info } => Ok(info),
        other => panic!("Start answered {other:?}"),
    }
}

/// `workspace`'s terminals.
pub(crate) async fn list(daemon: &InProcess, workspace: WorkspaceId) -> Vec<TerminalInfo> {
    match terminal(daemon, TerminalRequest::List { workspace }).await {
        Ok(TerminalResponse::List { terminals }) => terminals,
        other => panic!("List answered {other:?}"),
    }
}

/// Stops `terminal`, closing it with `close`.
pub(crate) async fn stop(
    daemon: &InProcess,
    terminal_id: TerminalId,
    close: bool,
) -> Result<(), Failure> {
    terminal(
        daemon,
        TerminalRequest::Stop {
            terminal: terminal_id,
            close,
        },
    )
    .await
    .map(drop)
}

/// Types `text` into `terminal`.
pub(crate) async fn type_in(daemon: &InProcess, terminal_id: TerminalId, text: &str) {
    let op = TerminalOp::Input {
        input: Input::Text(text.to_owned()),
    };
    terminal(
        daemon,
        TerminalRequest::Op {
            terminal: terminal_id,
            op,
        },
    )
    .await
    .unwrap();
}

/// `terminal`'s last lines, as plain text.
pub(crate) async fn read(daemon: &InProcess, terminal_id: TerminalId) -> String {
    let request = TerminalRequest::Read {
        terminal: terminal_id,
        ansi: false,
        lines: 200,
    };
    match terminal(daemon, request).await {
        Ok(TerminalResponse::Text { text }) => text,
        other => panic!("Read answered {other:?}"),
    }
}

/// Waits until `done` answers true, polling, or fails the test.
pub(crate) async fn eventually<F: Future<Output = bool>>(what: &str, mut done: impl FnMut() -> F) {
    let deadline = Instant::now() + PATIENCE;
    while !done().await {
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Waits until `file` holds a pid, and answers it.
pub(crate) async fn pid_in(file: PathBuf) -> i32 {
    let mut pid = None;
    eventually("a pid is written", || {
        pid = fs::read_to_string(&file)
            .ok()
            .and_then(|text| text.trim().parse().ok());
        std::future::ready(pid.is_some())
    })
    .await;
    pid.unwrap()
}

/// Whether process `pid` is still there.
pub(crate) fn alive(pid: i32) -> bool {
    rustix::process::Pid::from_raw(pid)
        .is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
}
