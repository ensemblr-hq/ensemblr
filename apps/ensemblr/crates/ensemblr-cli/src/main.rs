//! `ensemblr`, the terminal client of the Ensemblr daemon:
//! `ensemblr project add|list|remove`, `ensemblr workspace
//! create|list|rename|mode|archive|restore|delete`, `ensemblr session
//! list|open|send|stop|close|log|branch|approve|deny`, `ensemblr terminal
//! list|start|stop|snapshot`, `ensemblr harness list`, `ensemblr model
//! list`, `ensemblr changes|diff|comment|pr` (phase 10), `ensemblr daemon
//! start|stop|logs`, `ensemblr config get|set|path`, `ensemblr setup`,
//! `ensemblr diagnostics` and `ensemblr open-in`, `ensemblr
//! mode|plan|checkpoint|link|queue` (phase 11), `ensemblr automation
//! list|enable|disable|run-now|log`, with `--json` on every
//! listing. It talks to the daemon
//! through `ensemblr-client` as the app does, and starts the daemon when
//! none answers.
//!
//! Answers go to standard output, everything else to standard error. A
//! usage error exits 2 and sends the daemon nothing; any other failure
//! exits 1 with the code's English text (ADR 0115).

mod agent;
mod automation;
mod config;
mod cutover;
mod daemon;
mod fleet;
mod integrations;
mod marked;
mod project;
mod refs;
mod render;
mod review;
mod session;
mod settings;
mod setup;
mod terminal;
mod workspace;

use std::io::{self, ErrorKind, IsTerminal as _, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use ensemblr_client::{Client, ClientError, connect_or_start, daemon_program, places};
use ensemblr_core::paths::PlacesError;
use ensemblr_core::product::Product;

use crate::automation::AutomationCommand;
use crate::cutover::CutoverCommand;
use crate::daemon::DaemonCommand;
use crate::project::ProjectCommand;
use crate::review::ReviewCommand;
use crate::session::SessionCommand;
use crate::terminal::TerminalCommand;
use crate::workspace::WorkspaceCommand;

/// The name the CLI gives itself in the daemon's log.
const CLIENT_NAME: &str = concat!("ensemblr-cli ", env!("CARGO_PKG_VERSION"));

/// Drive Ensemblr's daemon: Projects, Workspaces, their agent Sessions,
/// and the daemon itself.
#[derive(Debug, Parser)]
#[command(name = "ensemblr", version)]
struct Arguments {
    /// The daemon's socket, instead of this build channel's socket
    /// variable or default runtime socket. A daemon there isn't started;
    /// without it, one starts when none answers.
    #[arg(long, global = true, value_name = "PATH")]
    socket: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Adopt the legacy Release installation after reviewing a fresh plan.
    Cutover(CutoverCommand),
    /// Projects: the git checkouts Ensemblr tracks.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Workspaces: a worktree and a branch each, for one piece of work.
    Workspace {
        #[command(subcommand)]
        command: WorkspaceCommand,
    },
    /// Agent Sessions: a chat with Claude Code, Codex or Pi in a Workspace.
    Session {
        #[command(subcommand)]
        command: SessionCommand,
    },
    /// A Workspace's terminals: Shells, setup and run scripts, Terminal
    /// agents.
    Terminal {
        #[command(subcommand)]
        command: TerminalCommand,
    },
    /// The Harnesses: Claude Code, Codex and Pi, and whether each runs.
    Harness {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// The models the Harnesses offer.
    Model {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// The daemon that owns them.
    Daemon {
        #[command(subcommand)]
        command: DaemonCommand,
    },
    /// Phase 10: `changes`, `diff`, `comment` and `pr`.
    #[command(flatten)]
    Review(ReviewCommand),
    /// Phase 15's: config, setup, diagnostics, open-in.
    #[command(flatten)]
    Settings(settings::SettingsCommand),
    /// Phase 11's: mode, plan, checkpoint, link, queue.
    #[command(flatten)]
    Agent(agent::AgentCommand),
    /// Phase 14's: linear, infisical, secrets, issues.
    #[command(flatten)]
    Integrations(integrations::IntegrationsCommand),
    /// A Project's automations: commands its Base branch declares and the
    /// daemon runs on an interval once you turn them on.
    Automation {
        #[command(subcommand)]
        command: AutomationCommand,
    },
    /// The Fleet of Machines this one reaches: list, remove, addresses.
    Fleet {
        #[command(subcommand)]
        command: fleet::FleetCommand,
    },
}

/// A listing.
#[derive(Debug, Subcommand)]
enum ListCommand {
    /// List them.
    List {
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Where the daemon is: the `--socket` given, or this process's places.
#[derive(Debug)]
pub(crate) struct Target {
    socket: Option<PathBuf>,
}

impl Target {
    /// Whether `--socket` named the daemon.
    pub(crate) const fn has_socket(&self) -> bool {
        self.socket.is_some()
    }

    /// The socket to connect to.
    pub(crate) fn socket(&self) -> Result<PathBuf, CliError> {
        match &self.socket {
            Some(socket) => Ok(socket.clone()),
            None => Ok(places::places()?.socket),
        }
    }

    /// A client of the daemon, which starts first if no `--socket` was
    /// given and none answers.
    pub(crate) async fn connect(&self) -> Result<Client, CliError> {
        let client = match &self.socket {
            Some(socket) => Client::connect(socket.clone(), CLIENT_NAME).await?,
            None => connect_or_start(&places::places()?, CLIENT_NAME, &daemon_program()).await?,
        };
        Ok(client)
    }
}

/// Why a command failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CliError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error("couldn't work out where the daemon is")]
    Places(#[from] PlacesError),
    #[error("{0}")]
    Usage(String),
    #[error("couldn't read {}", path.display())]
    Path {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("couldn't run tail")]
    Tail(#[source] io::Error),
    #[error("couldn't write the answer")]
    Output(#[source] io::Error),
    #[error("couldn't write the answer as JSON")]
    Json(#[source] serde_json::Error),
    #[error("couldn't read the cutover confirmation")]
    Input(#[source] io::Error),
    #[error("the daemon returned an unexpected cutover answer")]
    UnexpectedCutoverAnswer,
    #[error("{0}")]
    Failed(String),
    #[error("timed out waiting for setup checks to finish; try `ensemblr setup --recheck` again")]
    SetupTimedOut,
}

/// Parses the command and returns its exit status.
fn main() -> ExitCode {
    let mut raw = std::env::args_os().skip(1);
    if raw
        .next()
        .is_some_and(|argument| argument == "--version" || argument == "-V")
        && raw.next().is_none()
    {
        return print_version();
    }
    let arguments = Arguments::parse();
    if let Err(error) = ensemblr_core::product::keyring_service(Product::built()) {
        eprintln!("ensemblr: {error}");
        return ExitCode::FAILURE;
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ensemblr: couldn't start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let target = Target {
        socket: arguments.socket,
    };
    let code = match runtime.block_on(run(&target, arguments.command)) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("ensemblr: {}", render::error_chain(&error));
            if let Some(hint) = marked::hint(&error) {
                eprintln!("{hint}");
            }
            if matches!(error, CliError::Usage(_)) {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    };
    runtime.shutdown_background();
    code
}

/// Prints the package version with the build's fixed channel and update
/// owner.
fn print_version() -> ExitCode {
    if let Err(error) = write_version(&mut io::stdout().lock()) {
        eprintln!("ensemblr: couldn't print its version: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn write_version(output: &mut dyn io::Write) -> io::Result<()> {
    let product = Product::built();
    writeln!(
        output,
        "ensemblr {} ({:?}, {:?})",
        env!("CARGO_PKG_VERSION"),
        product.channel,
        product.update_policy
    )
}

/// Connects to the daemon as needed, runs the command, and returns its exit status.
async fn run(target: &Target, command: Command) -> Result<ExitCode, CliError> {
    let command = match command {
        Command::Daemon { command } => return daemon_command(target, command).await,
        Command::Integrations(command) => {
            integrations::run(target, command).await?;
            return Ok(ExitCode::SUCCESS);
        }
        command => command,
    };
    let client = target.connect().await?;
    match command {
        Command::Review(command) => review::review(&client, command).await,
        command => answer(&client, command).await.map(|()| ExitCode::SUCCESS),
    }
}

/// Runs an output-only `command` on the connected `client` and returns any error.
/// Review, daemon and integration commands are handled by `run` before reaching here.
async fn answer(client: &Client, command: Command) -> Result<(), CliError> {
    match command {
        Command::Project { command } => project::project(client, command).await,
        Command::Workspace { command } => workspace::workspace(client, command).await,
        Command::Session { command } => session::session(client, command).await,
        Command::Terminal { command } => terminal::terminal(client, command).await,
        Command::Harness {
            command: ListCommand::List { json },
        } => session::harnesses(client, json).await,
        Command::Model {
            command: ListCommand::List { json },
        } => session::models(client, json).await,
        Command::Settings(command) => settings::run(client, command).await,
        Command::Agent(command) => agent::run(client, command).await,
        Command::Cutover(command) => cutover::run(client, command).await,
        Command::Fleet { command } => fleet::run(client, command).await,
        Command::Automation { command } => automation::automation(client, command).await,
        Command::Review(_) | Command::Daemon { .. } | Command::Integrations(_) => Ok(()),
    }
}

/// `ensemblr daemon start|stop|logs`, which need no daemon to answer.
async fn daemon_command(target: &Target, command: DaemonCommand) -> Result<ExitCode, CliError> {
    match command {
        DaemonCommand::Start => daemon::start(target).await?,
        DaemonCommand::Stop => daemon::stop(target).await?,
        DaemonCommand::Logs { follow } => return daemon::logs(target, follow).await,
        DaemonCommand::Pipe => return daemon::pipe().await,
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes an answer to standard output. A reader that stopped reading,
/// such as `head`, isn't a failure.
pub(crate) fn out(text: &str) -> Result<(), CliError> {
    match io::stdout().lock().write_all(text.as_bytes()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(CliError::Output(error)),
        _ => Ok(()),
    }
}

/// Prints a document an agent or a repository wrote, as
/// [`render::for_stdout`] has it.
pub(crate) fn out_document(text: &str) -> Result<(), CliError> {
    out(&render::for_stdout(text, io::stdout().is_terminal()))
}

/// `--json`: the daemon's own values, pretty-printed.
pub(crate) mod json {
    use serde::Serialize;

    use crate::CliError;

    /// `value` as indented JSON, with a newline at the end.
    pub(crate) fn pretty(value: &impl Serialize) -> Result<String, CliError> {
        let mut text = serde_json::to_string_pretty(value).map_err(CliError::Json)?;
        text.push('\n');
        Ok(text)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;

    use clap::Parser;
    use clap::error::ErrorKind;
    use ensemblr_client::{ProjectInfo, SetupState, WorkState, WorkspaceSummary};
    use ensemblr_core::{
        BoardColumn, BranchName, Lifecycle, NameState, Ownership, ProjectName, WorkspaceName,
    };

    use super::{Arguments, Command};
    use crate::workspace::{Create, WorkspaceCommand};

    /// A Project called `name`.
    pub(crate) fn project(id: &str, name: &str) -> ProjectInfo {
        ProjectInfo {
            id: id.parse().unwrap(),
            name: ProjectName::new(name).unwrap(),
            remote: None,
            path: PathBuf::from("/tmp/root/repos").join(name),
            cloned: false,
            origin: None,
            origin_url: None,
            forge: None,
        }
    }

    /// A ready Workspace called `name` on `me/<name>`.
    pub(crate) fn workspace(id: &str, name: &str) -> WorkspaceSummary {
        WorkspaceSummary {
            id: id.parse().unwrap(),
            project: "0192f2a0-7c1e-7d3a-9b4e-ffffffffffff".parse().unwrap(),
            name: WorkspaceName::new(name).unwrap(),
            naming: NameState::default(),
            branch: BranchName::new(format!("me/{name}")).unwrap(),
            ownership: Ownership::Cut,
            base: None,
            column: BoardColumn::InProgress,
            rank: String::new(),
            pinned: false,
            locked: false,
            lifecycle: Lifecycle::Live,
            state: WorkState::Ready,
            setup: SetupState::Succeeded,
            changes: None,
            permission_mode: ensemblr_core::PermissionMode::WorkspaceTrusted,
            activity: ensemblr_core::activity::Activity::default(),
            pr: None,
            pr_number: None,
            moved_to: None,
            children: Vec::new(),
            asked_from_another_machine: false,
            running: Vec::new(),
            linear_issue: None,
        }
    }

    fn parse(arguments: &[&str]) -> Result<Arguments, clap::Error> {
        Arguments::try_parse_from(std::iter::once("ensemblr").chain(arguments.iter().copied()))
    }

    #[test]
    fn deleting_a_workspace_without_yes_is_a_usage_error() {
        let error = parse(&["workspace", "delete", "bach"]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
        assert_eq!(error.exit_code(), 2);
        assert!(parse(&["workspace", "delete", "bach", "--yes"]).is_ok());
    }

    /// Checks that `--mr` accepts an iid and keeps the existing source conflicts.
    #[test]
    fn merge_request_alias_accepts_a_number_and_preserves_source_conflicts() {
        assert!(parse(&["workspace", "create", "p", "--mr", "7"]).is_ok());
        assert!(parse(&["workspace", "create", "p", "--mr", "7", "--issue", "3"]).is_err());
        assert!(
            parse(&[
                "workspace",
                "create",
                "p",
                "--mr",
                "7",
                "--branch",
                "feature"
            ])
            .is_err()
        );
    }

    #[test]
    fn a_workspace_has_one_source() {
        for conflicting in [
            &["workspace", "create", "p", "--branch", "b", "--pr", "1"][..],
            &["workspace", "create", "p", "--pr", "1", "--issue", "2"][..],
            &["workspace", "create", "p", "--duplicate"][..],
        ] {
            assert!(parse(conflicting).is_err(), "{conflicting:?}");
        }
        let parsed = parse(&["workspace", "create", "p", "--branch", "b", "--duplicate"]).unwrap();
        assert!(matches!(
            parsed.command,
            Command::Workspace {
                command: WorkspaceCommand::Create(Create {
                    duplicate: true,
                    ..
                })
            }
        ));
    }

    #[test]
    fn a_rename_names_something_new() {
        assert!(parse(&["workspace", "rename", "bach"]).is_err());
        assert!(parse(&["workspace", "rename", "bach", "--branch", "x"]).is_ok());
    }

    #[test]
    fn a_project_is_added_from_a_path_or_a_clone_not_both() {
        assert!(parse(&["project", "add"]).is_err());
        assert!(parse(&["project", "add", ".", "--clone", "o/r"]).is_err());
        assert!(parse(&["project", "add", "--clone", "o/r", "--json"]).is_ok());
    }

    #[test]
    fn the_session_commands_take_their_arguments() {
        for good in [
            &[
                "session",
                "open",
                "bach",
                "--model",
                "opus",
                "--thinking",
                "high",
                "-m",
                "hi",
            ][..],
            &["session", "send", "s", "more", "--steer", "--wait"][..],
            &["session", "log", "s", "--before", "40", "--json"][..],
            &["session", "branch", "s", "7"][..],
            &["session", "approve", "s", "perm-1", "--for-session"][..],
            &["session", "deny", "s", "perm-1"][..],
            &["workspace", "mode", "bach", "read-only"][..],
            &["workspace", "mode", "bach", "default"][..],
            &["harness", "list", "--json"][..],
            &["model", "list"][..],
        ] {
            assert!(parse(good).is_ok(), "{good:?}");
        }
        for bad in [
            &["session", "open", "bach", "--thinking", "ultra"][..],
            &["session", "deny", "s", "perm-1", "--for-session"][..],
            &["session", "branch", "s", "seven"][..],
            &["workspace", "mode", "bach", "yolo"][..],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn every_listing_takes_json_and_the_socket_goes_anywhere() {
        assert!(parse(&["project", "list", "--json"]).is_ok());
        let parsed = parse(&[
            "workspace",
            "list",
            "--archived",
            "--json",
            "--socket",
            "/s",
        ])
        .unwrap();
        assert_eq!(parsed.socket, Some(PathBuf::from("/s")));
    }
}
