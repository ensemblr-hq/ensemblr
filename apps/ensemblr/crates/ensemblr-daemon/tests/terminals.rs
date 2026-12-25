//! The terminal service through the daemon (phase 9): the environment
//! every terminal gets, the `PATH` rule, setup in its terminal, the run
//! scripts' rules, the scrollback across a restart and an archive, and the
//! subscriptions. Temporary folders only; every Shell gets a home of its
//! own there.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;
#[path = "support/terminals.rs"]
mod terminal_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use ensemblr_core::terminal::{CellPx, GridSize, Input, TerminalKind, TerminalState};
use ensemblr_daemon::Daemon;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, Failure, Outcome, Request, RequestId, Response, ServerFrame, SetupState,
    StartTerminal, TerminalFailure, TerminalOp, TerminalRequest, TerminalResponse, Update,
};
use support::{Fixture, archive, archive_folder, setup_done};
use terminal_support::{
    PATIENCE, alive, eventually, fixture, list, pid_in, read, start, stop, type_in, workspace,
};
use tokio::net::UnixStream;
use tokio::time::timeout;

#[tokio::test]
async fn a_terminal_gets_the_workspace_variables_and_none_of_the_daemons_own() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();

    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    let env = fs::read_to_string(&fixture.env_dump).unwrap();
    let var = |name: &str| {
        env.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .map(str::to_owned)
    };
    for reserved in [
        "ENSEMBLR_WORKSPACE_NAME",
        "ENSEMBLR_WORKSPACE_PATH",
        "ENSEMBLR_ROOT_PATH",
        "ENSEMBLR_DEFAULT_BRANCH",
        "ENSEMBLR_PORT",
    ] {
        assert!(var(reserved).is_some(), "no {reserved} in {env}");
    }
    for absent in [
        "ENSEMBLR_CONTROL_TOKEN",
        "ENSEMBLR_CONTROL_URL",
        "NO_COLOR",
        "GIT_TERMINAL_PROMPT",
        "GCM_INTERACTIVE",
        "GH_PROMPT_DISABLED",
    ] {
        assert_eq!(var(absent), None, "{absent} reached the terminal");
    }
    assert_eq!(var("TERM").as_deref(), Some("xterm-256color"));
    let config = fixture.config();
    let path = ensemblr_harness::with_local_bin(&config.path, &config.harness_homes.home);
    assert_eq!(var("PATH"), Some(path.into_string().unwrap()));
    daemon.close();
}

#[tokio::test]
async fn a_path_in_config_json_even_empty_is_the_one_a_script_gets() {
    let (fixture, _) = fixture(r#", "PATH": """#);
    let seen = fixture.temp.path().join("path.txt");
    fixture.write_settings("");
    let settings = format!(
        "[scripts]\nsetup = \"echo \\\"PATH=[$PATH]\\\" > '{}'\"\n",
        seen.display()
    );
    fs::write(fixture.seed.join(".ensemblr/settings.toml"), settings).unwrap();
    fixture.push_main("an empty PATH");
    let daemon = fixture.open();

    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    assert_eq!(fs::read_to_string(&seen).unwrap(), "PATH=[]\n");
    daemon.close();
}

#[tokio::test]
async fn a_program_in_local_bin_is_found_and_the_other_entries_come_first() {
    let (fixture, home) = fixture("");
    let local = home.join(".local/bin");
    fs::create_dir_all(&local).unwrap();
    let tool = local.join("localtool");
    fs::write(&tool, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();
    let seen = fixture.temp.path().join("seen.txt");
    fixture.write_settings("");
    let settings = format!(
        "[scripts]\nsetup = \"{{ echo \\\"$PATH\\\"; command -v localtool; }} > '{}'\"\n",
        seen.display()
    );
    fs::write(fixture.seed.join(".ensemblr/settings.toml"), settings).unwrap();
    fixture.push_main("local bin");
    let mut config = fixture.config();
    config.harness_homes.home = home.clone();
    let daemon = InProcess::open(config).unwrap();

    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    let text = fs::read_to_string(&seen).unwrap();
    let mut lines = text.lines();
    let path = lines.next().unwrap();
    assert_eq!(lines.next(), Some(tool.to_str().unwrap()), "{text}");
    let entries: Vec<_> = path.split(':').collect();
    assert_eq!(entries.last(), Some(&local.to_str().unwrap()), "{path}");
    assert!(
        entries.first().is_some_and(|first| first.ends_with("/bin")),
        "the user's own entries come first: {path}"
    );
    daemon.close();
}

#[tokio::test]
async fn setup_runs_in_the_workspaces_setup_terminal() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();

    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    let terminals = list(&daemon, summary.id).await;
    assert_eq!(terminals.len(), 1, "{terminals:?}");
    assert_eq!(terminals[0].kind, TerminalKind::Setup);
    assert_eq!(
        terminals[0].state,
        TerminalState::Exited {
            code: Some(0),
            signal: None
        }
    );
    assert_eq!(fixture.setup_runs(), 1);
    daemon.close();
}

#[tokio::test]
async fn an_unknown_terminal_is_refused() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);

    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();
    let unknown = stop(&daemon, id, false).await;
    let setup = list(&daemon, summary.id).await.remove(0).id;

    assert!(matches!(
        unknown,
        Err(Failure::Terminal(TerminalFailure::UnknownTerminal { terminal })) if terminal == id
    ));
    stop(&daemon, setup, true).await.unwrap();
    assert_eq!(list(&daemon, summary.id).await, Vec::new());
    daemon.close();
}

/// Commits `run` tables (and `more` of `[scripts]`) to the seed's
/// settings, after its setup script.
fn run_scripts(fixture: &Fixture, more: &str, run: &str) {
    fixture.write_settings("");
    let path = fixture.seed.join(".ensemblr/settings.toml");
    let settings = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{settings}{more}\n{run}")).unwrap();
    fixture.push_main("run scripts");
}

#[tokio::test]
async fn one_run_script_runs_at_a_time_unless_it_restarts() {
    let (fixture, _) = fixture("");
    run_scripts(
        &fixture,
        "",
        "[scripts.run.first]\ncommand = \"sleep 60\"\n\n[scripts.run.web]\ncommand = \"sleep 60\"\ndefault = true\n\n[scripts.run.cloudy]\ncommand = \"true\"\navailable_in = [\"cloud\"]\n",
    );
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    let run = |script: Option<&str>, restart| StartTerminal::Run {
        script: script.map(str::to_owned),
        restart,
    };

    let first = start(&daemon, summary.id, run(None, false)).await.unwrap();
    let second = start(&daemon, summary.id, run(Some("first"), false)).await;
    let restarted = start(&daemon, summary.id, run(Some("first"), true))
        .await
        .unwrap();
    let cloudy = start(&daemon, summary.id, run(Some("cloudy"), true)).await;
    let unknown = start(&daemon, summary.id, run(Some("nope"), true)).await;

    assert_eq!(
        first.kind,
        TerminalKind::Run {
            script: "web".into()
        }
    );
    assert!(matches!(
        second,
        Err(Failure::Terminal(TerminalFailure::Conflict { holder })) if holder == first.id
    ));
    assert_eq!(
        restarted.kind,
        TerminalKind::Run {
            script: "first".into()
        }
    );
    assert!(matches!(
        cloudy,
        Err(Failure::Terminal(TerminalFailure::NotAvailableLocally { name })) if name == "cloudy"
    ));
    assert!(matches!(
        unknown,
        Err(Failure::Terminal(TerminalFailure::UnknownRunScript { name })) if name == "nope"
    ));
    let runs: Vec<_> = list(&daemon, summary.id)
        .await
        .into_iter()
        .filter(|info| matches!(info.kind, TerminalKind::Run { .. }))
        .collect();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].id, restarted.id);
    daemon.close();
}

#[tokio::test]
async fn a_nonconcurrent_run_stops_the_other_workspaces_run() {
    let (fixture, _) = fixture("");
    run_scripts(
        &fixture,
        "run_mode = \"nonconcurrent\"",
        "[scripts.run.dev]\ncommand = \"sleep 60\"\n",
    );
    let daemon = fixture.open();
    let one = workspace(&daemon, &fixture).await;
    let other = workspace(&daemon, &fixture).await;
    let dev = StartTerminal::Run {
        script: None,
        restart: false,
    };

    let first = start(&daemon, one.id, dev.clone()).await.unwrap();
    start(&daemon, other.id, dev).await.unwrap();

    eventually("the first Workspace's run stops", || async {
        list(&daemon, one.id)
            .await
            .iter()
            .any(|info| info.id == first.id && info.state != TerminalState::Running)
    })
    .await;
    daemon.close();
}

#[tokio::test]
async fn nonconcurrent_runs_started_at_once_leave_one_running() {
    let (fixture, _) = fixture("");
    run_scripts(
        &fixture,
        "run_mode = \"nonconcurrent\"",
        "[scripts.run.dev]\ncommand = \"sleep 60\"\n",
    );
    let daemon = fixture.open();
    let one = workspace(&daemon, &fixture).await;
    let other = workspace(&daemon, &fixture).await;
    let dev = StartTerminal::Run {
        script: None,
        restart: false,
    };

    let (first, second) = tokio::join!(
        start(&daemon, one.id, dev.clone()),
        start(&daemon, other.id, dev)
    );
    first.unwrap();
    second.unwrap();

    eventually("one sibling run is left running", || async {
        let mut running = 0;
        for id in [one.id, other.id] {
            running += list(&daemon, id)
                .await
                .iter()
                .filter(|info| {
                    matches!(info.kind, TerminalKind::Run { .. })
                        && info.state == TerminalState::Running
                })
                .count();
        }
        running == 1
    })
    .await;
    daemon.close();
}

#[tokio::test]
async fn auto_run_after_setup_starts_the_default_run_script() {
    let (fixture, _) = fixture("");
    run_scripts(
        &fixture,
        "auto_run_after_setup = true",
        "[scripts.run.dev]\ncommand = \"echo serving on http://localhost:4321; sleep 60\"\n",
    );
    let daemon = fixture.open();

    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    eventually("the run script starts, saying its port", || async {
        list(&daemon, summary.id).await.iter().any(|info| {
            info.kind
                == TerminalKind::Run {
                    script: "dev".into(),
                }
                && info.port == Some(4321)
        })
    })
    .await;
    daemon.close();
}

#[tokio::test]
async fn the_app_setting_starts_the_default_run_script_when_the_repo_sets_nothing() {
    let (fixture, _) = fixture("");
    run_scripts(
        &fixture,
        "",
        "[scripts.run.dev]\ncommand = \"echo serving on http://localhost:4322; sleep 60\"\n",
    );
    let config = fixture.places.config_file();
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(
        config,
        r#"{"app":{"experimental":{"autoRunAfterSetup":true}}}"#,
    )
    .unwrap();
    let daemon = fixture.open();

    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    eventually("the run script starts", || async {
        list(&daemon, summary.id).await.iter().any(|info| {
            info.kind
                == TerminalKind::Run {
                    script: "dev".into(),
                }
                && info.port == Some(4322)
        })
    })
    .await;
    daemon.close();
}

#[tokio::test]
async fn a_shell_comes_back_after_a_restart_with_its_scrollback() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    let shell = start(&daemon, summary.id, StartTerminal::Shell)
        .await
        .unwrap();
    type_in(&daemon, shell.id, "echo hel''lo\r").await;
    eventually("the shell says hello", || async {
        read(&daemon, shell.id).await.contains("hello")
    })
    .await;

    daemon.close();

    let log = fixture
        .worktree(&summary)
        .join(format!(".context/terminals/{}.log", shell.id));
    let mode = fs::metadata(&log).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(String::from_utf8_lossy(&fs::read(&log).unwrap()).contains("hello"));
    let again = fixture.open();
    eventually("the shell comes back", || async {
        list(&again, summary.id)
            .await
            .iter()
            .any(|info| info.id == shell.id && info.restored)
    })
    .await;
    let text = read(&again, shell.id).await;
    let (above, _) = text.split_once("─".repeat(80).as_str()).expect("the rule");
    assert!(above.contains("hello"), "{text}");
    again.close();
}

#[tokio::test]
async fn a_command_start_is_a_new_shell_with_the_line_typed_and_run() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    let command = StartTerminal::Command {
        line: "  echo ba''ng-$((6*7))\n".to_owned(),
    };

    let shell = start(&daemon, summary.id, command).await.unwrap();

    assert!(
        matches!(shell.kind, TerminalKind::Shell { .. }),
        "{shell:?}"
    );
    // Only the shell's run of the line prints this: the echo of what was
    // typed keeps the quotes and the arithmetic.
    eventually("the shell runs the line", || async {
        read(&daemon, shell.id).await.contains("bang-42")
    })
    .await;
    daemon.close();
}

#[tokio::test]
async fn a_blank_command_start_is_refused_and_starts_nothing() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    let before = list(&daemon, summary.id).await.len();

    let blank = StartTerminal::Command {
        line: " \n ".to_owned(),
    };
    let refused = start(&daemon, summary.id, blank).await;

    assert!(
        matches!(&refused, Err(Failure::InvalidRequest { field }) if field == "line"),
        "{refused:?}"
    );
    assert_eq!(list(&daemon, summary.id).await.len(), before);
    daemon.close();
}

#[tokio::test]
async fn a_terminal_agent_an_older_build_kept_is_forgotten_at_the_next_start() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    daemon.close();

    // What a build with Terminal agents left behind (ADR 0141): its row and
    // its saved scrollback.
    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    let store = rusqlite::Connection::open(fixture.places.database()).unwrap();
    store
        .execute(
            "INSERT INTO terminals (id, workspace, kind, ordinal, created_at)
             VALUES (?1, ?2, 'agent:claude', 0, '2026-11-01T00:00:00Z')",
            rusqlite::params![id, summary.id.to_string()],
        )
        .unwrap();
    let rows = |store: &rusqlite::Connection| -> i64 {
        store
            .query_row("SELECT count(*) FROM terminals", [], |row| row.get(0))
            .unwrap()
    };
    let log = fixture
        .worktree(&summary)
        .join(format!(".context/terminals/{id}.log"));
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "an old agent's scrollback").unwrap();

    let again = fixture.open();
    eventually("the old row goes", || async { rows(&store) == 0 }).await;
    assert!(!log.exists());
    assert!(
        list(&again, summary.id)
            .await
            .iter()
            .all(|info| info.id.to_string() != id)
    );
    again.close();
}

#[tokio::test]
async fn archiving_keeps_a_shells_scrollback_and_ends_its_processes() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;
    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    let shell = start(&daemon, summary.id, StartTerminal::Shell)
        .await
        .unwrap();
    let pid_file = fixture.temp.path().join("shell.pid");
    type_in(
        &daemon,
        shell.id,
        &format!("echo $$ > '{}'\r", pid_file.display()),
    )
    .await;
    let pid = pid_in(pid_file).await;

    archive(&daemon, summary.id).await.unwrap();

    let log = archive_folder(&fixture).join(format!(".context/terminals/{}.log", shell.id));
    assert!(log.is_file(), "no {}", log.display());
    assert_eq!(list(&daemon, summary.id).await, Vec::new());
    eventually("the shell is gone", || std::future::ready(!alive(pid))).await;
    daemon.close();
}

/// Says hello on the daemon's socket.
async fn connect(daemon: &Daemon) -> UnixStream {
    let mut stream = UnixStream::connect(daemon.socket()).await.unwrap();
    write_message(&mut stream, &Hello::new("terminal tests"))
        .await
        .unwrap();
    let reply: HelloReply = read_message(&mut stream).await.unwrap().unwrap();
    assert!(matches!(reply, HelloReply::Welcome { .. }));
    stream
}

async fn send(stream: &mut UnixStream, id: u64, request: Request) {
    write_message(
        stream,
        &ClientFrame {
            id: RequestId(id),
            request,
        },
    )
    .await
    .unwrap();
}

/// The next frame within `wait`, if one comes.
async fn next(stream: &mut UnixStream, wait: Duration) -> Option<ServerFrame> {
    timeout(wait, read_message(stream))
        .await
        .ok()
        .map(|frame| frame.unwrap().unwrap())
}

/// A Workspace with a terminal `start` started, on a daemon behind its
/// socket.
async fn terminal_on_socket(
    fixture: &Fixture,
    start: StartTerminal,
) -> (
    Daemon,
    ensemblr_client::Client,
    ensemblr_core::terminal::TerminalId,
) {
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = ensemblr_client::Client::connect(daemon.socket(), "terminal tests")
        .await
        .unwrap();
    let project = client.add_project(fixture.root.clone()).await.unwrap();
    let created = client
        .create_workspace(support::new_workspace(
            project.id,
            ensemblr_protocol::SourceRequest::DefaultBranch,
        ))
        .await
        .unwrap();
    let info = client
        .start_terminal(created.summary.id, start)
        .await
        .unwrap();
    (daemon, client, info.id)
}

#[tokio::test]
async fn a_subscription_gets_a_full_frame_then_the_rows_that_changed_then_nothing() {
    let (fixture, _) = fixture("");
    // It rewrites row 5 ten times a second, and nothing else.
    run_scripts(
        &fixture,
        "",
        r#"[scripts.run.ticker]
command = 'i=0; while :; do i=$((i+1)); printf "\033[5;1Hn%s" "$i"; sleep 0.1; done'
"#,
    );
    let ticker = StartTerminal::Run {
        script: None,
        restart: false,
    };
    let (daemon, client, run) = terminal_on_socket(&fixture, ticker).await;
    let mut stream = connect(&daemon).await;
    let subscribe = TerminalRequest::Subscribe {
        terminal: run,
        size: GridSize { cols: 80, rows: 24 },
        cell: CellPx {
            width: 8,
            height: 16,
        },
        palette: None,
    };
    send(&mut stream, 1, Request::Terminal(subscribe)).await;
    let first = loop {
        match next(&mut stream, PATIENCE).await.expect("an answer") {
            ServerFrame::Response {
                outcome: Outcome::Ok(Response::Terminal(TerminalResponse::Subscribed { frame })),
                ..
            } => break frame,
            ServerFrame::Response { outcome, .. } => panic!("Subscribe answered {outcome:?}"),
            ServerFrame::Update { .. } => {}
            ServerFrame::SubscriptionEnded { .. } => panic!("subscription ended"),
        }
    };
    assert!(first.full);

    let mut partial = Vec::new();
    while partial.len() < 3 {
        if let Some(ServerFrame::Update {
            subscription: RequestId(1),
            update: Update::TerminalFrame { frame },
        }) = next(&mut stream, PATIENCE).await
        {
            partial.push(frame);
        }
    }
    for frame in &partial {
        assert!(!frame.full, "{frame:?}");
        // Row 5, and the row the cursor left, blank.
        let changed = |row: &ensemblr_core::terminal::Row| row.line == 4 || row.runs.is_empty();
        assert!(frame.rows.iter().all(changed), "{frame:?}");
    }

    send(
        &mut stream,
        2,
        Request::Unsubscribe {
            subscription: RequestId(1),
        },
    )
    .await;
    // What was on its way before the answer may still come.
    while !matches!(
        next(&mut stream, PATIENCE).await.expect("an answer"),
        ServerFrame::Response {
            id: RequestId(2),
            ..
        }
    ) {}
    // The ticker goes on; half a second with nothing is silence.
    if let Some(frame) = next(&mut stream, Duration::from_millis(500)).await {
        panic!("a frame after unsubscribing: {frame:?}");
    }
    assert!(
        client
            .read_terminal(run, false, 30)
            .await
            .unwrap()
            .contains('n')
    );
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_shell_that_exits_leaves_the_dock_its_workspaces_follower_sees() {
    let (fixture, _) = fixture("");
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = ensemblr_client::Client::connect(daemon.socket(), "terminal tests")
        .await
        .unwrap();
    let project = client.add_project(fixture.root.clone()).await.unwrap();
    let created = client
        .create_workspace(support::new_workspace(
            project.id,
            ensemblr_protocol::SourceRequest::DefaultBranch,
        ))
        .await
        .unwrap();
    let mut detail = client
        .subscribe_workspace(created.summary.id)
        .await
        .unwrap();
    let shell = client
        .start_terminal(created.summary.id, StartTerminal::Shell)
        .await
        .unwrap();

    let exit = TerminalOp::Input {
        input: Input::Text("exit\r".to_owned()),
    };
    client.terminal_op(shell.id, exit).await.unwrap();

    // Its tab closes with it, as a terminal app's does.
    let gone =
        |dock: &ensemblr_protocol::Dock| dock.terminals.iter().all(|info| info.id != shell.id);
    let mut current = detail.detail().clone();
    while !gone(&current.dock) {
        match timeout(PATIENCE, detail.next()).await.unwrap().unwrap() {
            ensemblr_client::WorkspaceEvent::Changed(next) => current = *next,
            other => panic!("expected a detail, got {other:?}"),
        }
    }
    daemon.shutdown().await;
}

/// The test process's resident memory, in bytes: the daemon runs in it.
#[cfg(target_os = "linux")]
fn resident() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let kib: u64 = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap();
    kib * 1024
}

#[tokio::test]
#[cfg(target_os = "linux")]
async fn a_client_that_never_reads_costs_the_daemon_no_memory_while_a_terminal_floods() {
    let (fixture, _) = fixture("");
    let (daemon, client, shell) = terminal_on_socket(&fixture, StartTerminal::Shell).await;
    let mut stalled = connect(&daemon).await;
    let subscribe = TerminalRequest::Subscribe {
        terminal: shell,
        size: GridSize::DEFAULT,
        cell: CellPx::default(),
        palette: None,
    };
    send(&mut stalled, 1, Request::Terminal(subscribe)).await;
    let before = resident();

    let flood = TerminalOp::Input {
        input: Input::Text("yes | head -c 200000000; echo done-$((6*7))\r".to_owned()),
    };
    client.terminal_op(shell, flood).await.unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    while !client
        .read_terminal(shell, false, 5)
        .await
        .unwrap()
        .contains("done-42")
    {
        assert!(
            std::time::Instant::now() < deadline,
            "the flood never ended"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    let grown = resident().saturating_sub(before);
    assert!(grown < 96 * 1024 * 1024, "the daemon grew {grown} bytes");
    drop(stalled);
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_command_whose_line_cannot_be_typed_leaves_no_shell_in_the_dock() {
    let (fixture, _) = fixture("");
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;

    // Over the most one input may carry: the shell starts, the typing fails.
    let command = StartTerminal::Command {
        line: "a".repeat(ensemblr_core::terminal::MAX_PASTE + 1),
    };
    let refused = start(&daemon, summary.id, command).await;

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(list(&daemon, summary.id).await, Vec::new());
    daemon.close();
}

#[tokio::test]
async fn a_command_starts_the_docks_new_tab_before_it_focuses_it() {
    let (fixture, _) = fixture("");
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = ensemblr_client::Client::connect(daemon.socket(), "terminal tests")
        .await
        .unwrap();
    let project = client.add_project(fixture.root.clone()).await.unwrap();
    let created = client
        .create_workspace(support::new_workspace(
            project.id,
            ensemblr_protocol::SourceRequest::DefaultBranch,
        ))
        .await
        .unwrap();
    let workspace = created.summary.id;
    // One socket carries both lanes, so the order the daemon sent them in
    // is the order read here.
    let mut stream = connect(&daemon).await;
    send(
        &mut stream,
        1,
        Request::Control(ensemblr_protocol::ControlRequest::Subscribe),
    )
    .await;
    send(&mut stream, 2, Request::SubscribeWorkspace { workspace }).await;
    let mut answered = 0;
    while answered < 2 {
        if let ServerFrame::Response { .. } = next(&mut stream, PATIENCE).await.expect("an answer")
        {
            answered += 1;
        }
    }

    let command = StartTerminal::Command {
        line: "true".to_owned(),
    };
    let shell = client.start_terminal(workspace, command).await.unwrap();

    let mut dock_had_it = false;
    loop {
        match next(&mut stream, PATIENCE).await.expect("the focus") {
            ServerFrame::Update {
                update: Update::Detail { detail },
                ..
            } => dock_had_it |= detail.dock.terminals.iter().any(|info| info.id == shell.id),
            ServerFrame::Update {
                update:
                    Update::Control(ensemblr_protocol::ControlUpdate::Focus {
                        target: ensemblr_protocol::FocusTarget::DockTab { terminal },
                        ..
                    }),
                ..
            } if terminal == shell.id => break,
            _ => {}
        }
    }
    assert!(
        dock_had_it,
        "the focus named a tab the app hadn't been told of"
    );
    daemon.shutdown().await;
}
