//! `ensemblr terminal list|start|stop|snapshot` (phase 9): a Workspace's
//! terminals, from the shell. Phase 9, Builder B.

use std::fmt::Write as _;

use clap::{ArgGroup, Subcommand};
use ensemblr_client::{Client, StartTerminal, TerminalInfo};
use ensemblr_core::terminal::{SpawnFailure, TerminalId, TerminalKind, TerminalState, TuiHarness};

use crate::refs::WorkspaceRef;
use crate::render::visible;
use crate::{CliError, json, out};

/// What to do with terminals.
#[derive(Debug, Subcommand)]
pub(crate) enum TerminalCommand {
    /// List a Workspace's terminals.
    List {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Start a terminal in a live Workspace: a Shell, the setup script, a
    /// run script (the default one without a name) or a Terminal agent.
    #[command(group(ArgGroup::new("what").required(true).args(["shell", "setup", "run", "agent"])))]
    Start {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// A Shell.
        #[arg(long, conflicts_with_all = ["setup", "run", "agent"])]
        shell: bool,
        /// The setup script.
        #[arg(long, conflicts_with_all = ["run", "agent"])]
        setup: bool,
        /// A run script; the default without a name.
        #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = "")]
        run: Option<String>,
        /// Stop the run script that runs first.
        #[arg(long, conflicts_with_all = ["shell", "setup", "agent"])]
        restart: bool,
        /// A Terminal agent: claude, codex or vibe.
        #[arg(long, value_name = "HARNESS", conflicts_with = "run", value_parser = harness)]
        agent: Option<TuiHarness>,
        /// Print it as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Stop a terminal.
    Stop {
        /// The terminal's id.
        terminal: TerminalId,
        /// Take its tab away too.
        #[arg(long)]
        close: bool,
    },
    /// Print a terminal's last lines.
    Snapshot {
        /// The terminal's id.
        terminal: TerminalId,
        /// How many lines, from the end.
        #[arg(long, default_value_t = 100)]
        lines: u32,
        /// Keep the colours.
        #[arg(long)]
        ansi: bool,
    },
}

/// A Terminal agent from its program's name.
fn harness(word: &str) -> Result<TuiHarness, String> {
    TuiHarness::ALL
        .into_iter()
        .find(|harness| harness.program() == word)
        .ok_or_else(|| format!("{word:?} isn't one of claude, codex, vibe"))
}

/// Runs `command`.
pub(crate) async fn terminal(client: &Client, command: TerminalCommand) -> Result<(), CliError> {
    match command {
        TerminalCommand::List { workspace, json } => list(client, workspace, json).await,
        TerminalCommand::Start {
            workspace,
            setup,
            run,
            restart,
            agent,
            json,
            ..
        } => {
            start(
                client,
                workspace,
                what_to_start(setup, run, restart, agent),
                json,
            )
            .await
        }
        TerminalCommand::Stop { terminal, close } => {
            client.stop_terminal(terminal, close).await?;
            Ok(())
        }
        TerminalCommand::Snapshot {
            terminal,
            lines,
            ansi,
        } => snapshot(client, terminal, lines, ansi).await,
    }
}

/// `terminal list`.
async fn list(client: &Client, workspace: WorkspaceRef, json: bool) -> Result<(), CliError> {
    let terminals = client
        .list_terminals(workspace.resolve(client).await?)
        .await?;
    if json {
        out(&json::pretty(&terminals)?)
    } else {
        out(&table(&terminals))
    }
}

/// What `terminal start`'s flags ask to start.
fn what_to_start(
    setup: bool,
    run: Option<String>,
    restart: bool,
    agent: Option<TuiHarness>,
) -> StartTerminal {
    match (setup, run, agent) {
        (true, _, _) => StartTerminal::Setup,
        (_, Some(name), _) => StartTerminal::Run {
            script: Some(name).filter(|name| !name.is_empty()),
            restart,
        },
        (_, _, Some(harness)) => StartTerminal::Agent { harness },
        // `--shell`: clap takes nothing else.
        _ => StartTerminal::Shell,
    }
}

/// `terminal start`.
async fn start(
    client: &Client,
    workspace: WorkspaceRef,
    what: StartTerminal,
    json: bool,
) -> Result<(), CliError> {
    let info = client
        .start_terminal(workspace.resolve(client).await?, what)
        .await?;
    if json {
        out(&json::pretty(&info)?)
    } else {
        out(&line(&info))
    }
}

/// `terminal snapshot`.
async fn snapshot(
    client: &Client,
    terminal: TerminalId,
    lines: u32,
    ansi: bool,
) -> Result<(), CliError> {
    let mut text = client.read_terminal(terminal, ansi, lines).await?;
    if !ansi {
        text = visible(&text);
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    out(&text)
}

/// Terminals as a table, or what to run when there are none.
fn table(terminals: &[TerminalInfo]) -> String {
    if terminals.is_empty() {
        return "No terminals. Start one with `ensemblr terminal start <WORKSPACE> --shell`.\n"
            .to_owned();
    }
    terminals.iter().map(line).collect()
}

/// One terminal's line: id, what it runs and how it stands, then its port,
/// a prompt it waits at, and its title.
fn line(info: &TerminalInfo) -> String {
    let mut line = format!("{}  {}  {}", info.id, kind(&info.kind), state(info.state));
    // Writing into a String can't fail.
    if let Some(port) = info.port {
        let _infallible = write!(line, "  :{port}");
    }
    if info.prompt.is_some() {
        line.push_str("  waiting for a password");
    }
    if info.restored {
        line.push_str("  restored");
    }
    if let Some(title) = &info.title {
        let _infallible = write!(line, "  {}", visible(title));
    }
    line.push('\n');
    line
}

fn kind(kind: &TerminalKind) -> String {
    match kind {
        TerminalKind::Setup => "setup".to_owned(),
        TerminalKind::Run { script } => format!("run {}", visible(script)),
        TerminalKind::Shell { ordinal } => format!("shell {ordinal}"),
        TerminalKind::Agent { harness } => format!("agent {}", harness.program()),
    }
}

fn state(state: TerminalState) -> String {
    match state {
        TerminalState::Running => "running".to_owned(),
        TerminalState::Exited {
            code: Some(code), ..
        } => format!("exited {code}"),
        TerminalState::Exited {
            signal: Some(signal),
            ..
        } => format!("killed by signal {signal}"),
        TerminalState::Exited { .. } => "exited".to_owned(),
        TerminalState::Failed { failure } => format!(
            "failed to start: {}",
            match failure {
                SpawnFailure::ShellMissing => "no shell",
                SpawnFailure::PtyUnavailable => "no PTY",
                SpawnFailure::ExecFailed => "its program wouldn't run",
            }
        ),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use clap::error::ErrorKind;
    use ensemblr_client::TerminalInfo;
    use ensemblr_core::terminal::{SpawnFailure, TerminalKind, TerminalState, TuiHarness};

    use super::{TerminalCommand, line, table};
    use crate::{Arguments, Command};

    const ID: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";

    fn parse(arguments: &[&str]) -> Result<TerminalCommand, clap::Error> {
        let all = ["ensemblr", "terminal"]
            .into_iter()
            .chain(arguments.iter().copied());
        match Arguments::try_parse_from(all)?.command {
            Command::Terminal { command } => Ok(command),
            other => panic!("not a terminal command: {other:?}"),
        }
    }

    #[test]
    fn start_takes_exactly_one_thing_to_start() {
        assert!(matches!(
            parse(&["start", "bach", "--shell"]).unwrap(),
            TerminalCommand::Start { shell: true, .. }
        ));
        assert!(matches!(
            parse(&["start", "bach", "--setup", "--json"]).unwrap(),
            TerminalCommand::Start {
                setup: true,
                json: true,
                ..
            }
        ));
        assert!(matches!(
            parse(&["start", "bach", "--agent", "codex"]).unwrap(),
            TerminalCommand::Start {
                agent: Some(TuiHarness::Codex),
                ..
            }
        ));
        let missing = parse(&["start", "bach"]).unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::MissingRequiredArgument);
        assert_eq!(missing.exit_code(), 2);
        for two in [
            &["start", "bach", "--shell", "--setup"][..],
            &["start", "bach", "--setup", "--run"][..],
            &["start", "bach", "--run", "dev", "--agent", "claude"][..],
            &["start", "bach", "--agent", "gemini"][..],
            &["start", "bach", "--shell", "--restart"][..],
        ] {
            assert!(parse(two).is_err(), "{two:?}");
        }
    }

    #[test]
    fn run_without_a_name_is_the_default_script_and_restart_goes_with_it() {
        let run = |arguments: &[&str]| match parse(arguments).unwrap() {
            TerminalCommand::Start { run, restart, .. } => (run, restart),
            other => panic!("{other:?}"),
        };

        assert_eq!(
            run(&["start", "bach", "--run"]),
            (Some(String::new()), false)
        );
        assert_eq!(
            run(&["start", "bach", "--run", "dev-server", "--restart"]),
            (Some("dev-server".into()), true)
        );
        assert_eq!(
            run(&["start", "bach", "--restart", "--run"]),
            (Some(String::new()), true)
        );
    }

    #[test]
    fn stop_and_snapshot_take_a_terminals_id() {
        assert!(matches!(
            parse(&["stop", ID, "--close"]).unwrap(),
            TerminalCommand::Stop { close: true, .. }
        ));
        assert!(matches!(
            parse(&["snapshot", ID]).unwrap(),
            TerminalCommand::Snapshot {
                lines: 100,
                ansi: false,
                ..
            }
        ));
        assert!(matches!(
            parse(&["snapshot", ID, "--lines", "5", "--ansi"]).unwrap(),
            TerminalCommand::Snapshot {
                lines: 5,
                ansi: true,
                ..
            }
        ));
        assert!(parse(&["stop", "../etc"]).is_err());
        assert!(parse(&["snapshot", ID, "--lines", "-1"]).is_err());
        assert!(parse(&["list", "bach", "--json"]).is_ok());
    }

    fn info(kind: TerminalKind, state: TerminalState) -> TerminalInfo {
        TerminalInfo {
            id: ID.parse().unwrap(),
            kind,
            state,
            title: None,
            prompt: None,
            port: None,
            restored: false,
        }
    }

    #[test]
    fn a_terminals_line_says_what_it_runs_and_how_it_stands() {
        let run = TerminalInfo {
            port: Some(5173),
            prompt: Some("Password:".into()),
            title: Some("vite\u{1b}[2J".into()),
            ..info(
                TerminalKind::Run {
                    script: "dev-server".into(),
                },
                TerminalState::Running,
            )
        };
        let shell = TerminalInfo {
            restored: true,
            ..info(
                TerminalKind::Shell { ordinal: 2 },
                TerminalState::Exited {
                    code: Some(130),
                    signal: None,
                },
            )
        };

        assert_eq!(
            line(&run),
            format!(
                "{ID}  run dev-server  running  :5173  waiting for a password  vite\\u{{1b}}[2J\n"
            )
        );
        assert_eq!(
            line(&shell),
            format!("{ID}  shell 2  exited 130  restored\n")
        );
        assert_eq!(
            line(&info(
                TerminalKind::Agent {
                    harness: TuiHarness::Claude
                },
                TerminalState::Exited {
                    code: None,
                    signal: Some(9)
                }
            )),
            format!("{ID}  agent claude  killed by signal 9\n")
        );
        assert_eq!(
            line(&info(
                TerminalKind::Setup,
                TerminalState::Failed {
                    failure: SpawnFailure::ShellMissing
                }
            )),
            format!("{ID}  setup  failed to start: no shell\n")
        );
        assert!(table(&[]).contains("ensemblr terminal start"));
    }
}
