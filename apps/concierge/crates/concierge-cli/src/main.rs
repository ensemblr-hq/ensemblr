//! `concierge`: a terminal client of the Concierge daemon.
//!
//! It talks to the daemon through `concierge-client` like the UIs do, and
//! is the test harness until the Linux UI exists. `concierge run` is the
//! terminal Trigger of an Automation.
//!
//! The answer goes to stdout and everything else to stderr, so
//! `concierge chat "…" > answer.md` keeps just the answer. Interrupting the
//! CLI with Ctrl-C only detaches it: the Task keeps going in the daemon,
//! and `concierge attach` picks it up again.

mod account;
mod account_keys;
mod automation;
mod connectors;
mod daemon;
mod defaults;
mod diagnostics;
mod follow;
mod memory;
mod network;
mod never_ask;
mod placement;
mod project;
mod questions;
mod render;
mod share;
mod sign_out;
mod skill;
mod storage;
mod task_ref;

use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use concierge_client::{Client, ClientError, FailureKind, SendOutcome, TaskState, TaskStatus};
use concierge_core::{AccessLevel, AccountChoice, ApprovalMode, Grant, Harness, TaskId};

use crate::account::AccountCommand;
use crate::automation::{AutomationCommand, AutomationRef, GrantName};
use crate::connectors::ConnectorsArgs;
use crate::daemon::DaemonCommand;
use crate::defaults::DefaultsCommand;
use crate::follow::{Follow, Until};
use crate::memory::MemoryCommand;
use crate::network::NetworkCommand;
use crate::project::{FolderCommand, ProjectCommand, ProjectRef};
use crate::skill::SkillCommand;
use crate::storage::{Show as StorageShow, StorageCommand};
use crate::task_ref::TaskRef;

/// The name the CLI gives itself in the daemon's log.
const CLIENT_NAME: &str = concat!("concierge-cli ", env!("CARGO_PKG_VERSION"));

/// Talk to Claude through the Concierge daemon.
#[derive(Debug, Parser)]
#[command(name = "concierge", version)]
struct Arguments {
    /// The daemon's socket. Defaults to `$CONCIERGE_SOCKET`, then
    /// `$XDG_RUNTIME_DIR/concierge/daemon.sock` on Linux and
    /// `~/Library/Application Support/Concierge/daemon.sock` on macOS.
    #[arg(long, global = true, value_name = "PATH")]
    socket: Option<PathBuf>,
    /// Where a new Task, Project, Automation or Skill lives: one of this
    /// Machine's Accounts, by its email address or Sync server, or
    /// `this-machine`. Without it, the Default Account (`concierge account
    /// default`).
    #[arg(long, global = true, value_name = "ACCOUNT")]
    account: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Send Claude a message and stream the answer. Starts a new Task
    /// unless `--task` names one.
    Chat {
        /// Continue this Task instead of starting a new one: its id, or the
        /// start of it.
        #[arg(long, value_name = "TASK", conflicts_with_all = ["project", "folders", "read_only"])]
        task: Option<TaskRef>,
        /// Start the new Task in this Project: its name, its id, or the
        /// start of its id.
        #[arg(long, value_name = "PROJECT")]
        project: Option<ProjectRef>,
        /// Attach a Folder to the new Task. Repeat it for more.
        #[arg(long = "folder", value_name = "DIR", value_parser = project::absolute)]
        folders: Vec<PathBuf>,
        /// Make a Folder Read only for the new Task: one given with
        /// --folder, or one of its Project's. Repeat it for more.
        #[arg(long = "read-only", value_name = "DIR", value_parser = project::absolute)]
        read_only: Vec<PathBuf>,
        /// The new Task's Access level. Without it, the default for new
        /// Tasks (`concierge defaults`): the level you set, or last switched
        /// a Task to, or Full access if neither.
        #[arg(long, value_enum, conflicts_with = "task")]
        access: Option<Level>,
        /// The Harness the new Task runs on, for its whole life. Without
        /// it, the default for new Tasks: Claude Code unless you set
        /// another.
        #[arg(long, value_enum, conflicts_with = "task")]
        harness: Option<HarnessName>,
        /// Switch a Grant on for the new Task. Repeat it for more. The
        /// Access level must permit it: Browser control needs Folder access
        /// or higher, Computer use needs Full access. Without it or
        /// --no-grants, the default Grants its level permits
        /// (`concierge defaults`).
        #[arg(long = "grant", value_enum, conflicts_with = "task")]
        grants: Vec<GrantName>,
        /// Start the new Task with no Grants, whatever the defaults say.
        #[arg(long, conflicts_with_all = ["task", "grants"])]
        no_grants: bool,
        /// Let a new Task act without asking first, except before a
        /// permanent delete (Approval mode Auto). Without it, --ask or
        /// --never-ask, the default for new Tasks (`concierge defaults`):
        /// the mode you set, or last switched a Task to, or Ask if neither.
        #[arg(long, conflicts_with_all = ["ask", "never_ask"])]
        auto: bool,
        /// Have a new Task ask before each write, shell command and
        /// outbound action (Approval mode Ask).
        #[arg(long, conflicts_with = "never_ask")]
        ask: bool,
        /// Have a new Task never ask, permanent deletes included (Approval
        /// mode Never ask). Asks you to confirm first.
        #[arg(long)]
        never_ask: bool,
        /// Confirm Never ask without being asked, as a script must.
        #[arg(long, requires = "never_ask")]
        yes: bool,
        /// The message. Read from stdin when it's left out and stdin isn't
        /// a terminal.
        message: Vec<String>,
    },
    /// List Tasks, the most recently active first.
    Tasks {
        /// Include archived Tasks.
        #[arg(long)]
        all: bool,
    },
    /// Put files, links or text in a Task's Composer in the Linux app. The
    /// Share picker asks which Task, unless --task or --new says. Nothing
    /// is sent until you press Send there.
    Share {
        /// Put it in this Task's Composer: its id, or the start of it.
        #[arg(long, value_name = "TASK", conflicts_with = "new")]
        task: Option<TaskRef>,
        /// Put it in a new Chat's Composer.
        #[arg(long)]
        new: bool,
        /// Text to share. Text piped to stdin is used only when neither --text
        /// nor a file or link is given.
        #[arg(long, value_name = "TEXT")]
        text: Option<String>,
        /// Files to attach, or links to share.
        #[arg(value_name = "FILE")]
        files: Vec<String>,
    },
    /// The native messaging host the browser extension starts.
    #[command(hide = true)]
    BrowserHost {
        /// What the browser passes: the extension's manifest and id, or its
        /// origin. Ignored.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        caller: Vec<String>,
    },
    /// Show a Task's history, then follow it until it's idle.
    Attach {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// Keep following after the Task goes idle, until Ctrl-C.
        #[arg(long)]
        follow: bool,
    },
    /// Stop the turn a Task is working on.
    Interrupt {
        /// The Task: its id, or the start of it.
        task: TaskRef,
    },
    /// Change a Task's Approval mode.
    Mode {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// Ask before each write, shell command and outbound action; go
        /// ahead without asking, except before a permanent delete; or never
        /// ask, permanent deletes included.
        mode: Mode,
        /// Confirm Never ask without being asked, as a script must.
        #[arg(long)]
        yes: bool,
    },
    /// Change a Task's Access level. Its agent starts again at the new
    /// level with the next message, resuming where it left off.
    Access {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// The Access level the Task gets.
        level: Level,
    },
    /// Switch a Grant on or off for a Task. Its agent starts again with the
    /// next message, resuming where it left off.
    Grant {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// The Grant.
        #[arg(value_enum)]
        grant: GrantName,
        /// Whether the Task holds it from now on.
        #[arg(value_enum)]
        state: Switch,
    },
    /// Show whether each Grant can work on this machine.
    Grants,
    /// Show what new Tasks start with, or change it with `defaults set`:
    /// the Access level, the Approval mode, the Grants, the model, the
    /// thinking level, and whether switching a Task's level or mode makes
    /// it the default too.
    Defaults {
        #[command(subcommand)]
        command: Option<DefaultsCommand>,
    },
    /// Show the hosts a Task's sandbox reaches below Home access, or change
    /// your own with `network add` and `network remove`. They live in
    /// sandbox.json, which this edits, keeping the rest of the file.
    Network {
        #[command(subcommand)]
        command: Option<NetworkCommand>,
    },
    /// List every MCP server Claude Code loads and each Codex app, as Connectors, and what
    /// Tasks may do with each at any Access level: Allowed, Ask first or
    /// Off. `connectors set` changes one, for every Task or, with
    /// `--project`, `--automation` or `--task`, for just those.
    Connectors(ConnectorsArgs),
    /// Show what Concierge and its Tasks keep on disk, deleted Tasks
    /// included: Scratch, Outputs, session files, attachments,
    /// the speech model and the database. `storage clean` moves deleted
    /// Tasks' files or the orphans to the trash.
    Storage {
        #[command(flatten)]
        show: StorageShow,
        #[command(subcommand)]
        command: Option<StorageCommand>,
    },
    /// Print what the daemon says about itself and this machine, as text
    /// for a bug report: versions, `claude`, the sandbox, Grants and where
    /// Concierge keeps things. It leaves out environment values other than
    /// `PATH`, and anything that looks like a token.
    Diagnostics,
    /// Show this Machine's Accounts on Sync servers and the Machines signed
    /// in to each, or sign in and out with `account sign-in`, `account
    /// cancel`, `account sign-out` and `account sign-out-machine`.
    Account {
        #[command(subcommand)]
        command: Option<AccountCommand>,
    },
    /// Control a Task's Computer use session.
    ComputerUse {
        #[command(subcommand)]
        command: ComputerUseCommand,
    },
    /// Archive a Task, stopping its agent if it runs.
    Archive {
        /// The Task: its id, or the start of it.
        task: TaskRef,
    },
    /// Bring a Task back from the archive.
    Unarchive {
        /// The Task: its id, or the start of it.
        task: TaskRef,
    },
    /// Delete a Task, stopping its agent if it runs. Its history and
    /// the files it made in its Scratch go with it.
    Delete {
        /// The Task: its id, or the start of it.
        task: TaskRef,
    },
    /// List the files a Task created or changed that are still there.
    Outputs {
        /// The Task: its id, or the start of it.
        task: TaskRef,
        /// List its Work files instead: the files it keeps in hidden
        /// folders such as `.work`, or in `node_modules`.
        #[arg(long)]
        work_files: bool,
    },
    /// List Projects and their Folders.
    Projects,
    /// Make, rename or change a Project, or open its Instructions.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Attach or detach a Task's own Folders, or switch a Folder between
    /// Read and write and Read only.
    Folder {
        #[command(subcommand)]
        command: FolderCommand,
    },
    /// List, read, write or delete the files of a Project's Memory, which
    /// every Task in it reads and adds to, whichever Harness it runs on.
    Memory {
        #[command(subcommand)]
        command: MemoryCommand,
    },
    /// List, read, save, turn on or off, or delete Concierge Skills, which
    /// new Tasks get on every Harness, next to the Harness's own.
    Skill {
        #[command(subcommand)]
        command: SkillCommand,
    },
    /// Make, change, list or run Automations, and see their Runs.
    Automation {
        #[command(subcommand)]
        command: AutomationCommand,
    },
    /// Ask the running daemon to restart, for example after an update.
    Daemon {
        #[command(subcommand)]
        command: DaemonCommand,
    },
    /// Move a Task or Automation outside a Project, a Project with
    /// everything in it, or a Skill to another Account, or to This Machine
    /// only. The Sync server it leaves removes it for good.
    Move {
        /// What it is.
        #[arg(value_enum)]
        kind: placement::MovedKind,
        /// Which one: a Task's id or its start, a Project's or an
        /// Automation's name or id, or a Skill's name.
        thing: String,
        /// Where it goes: an Account's email address or Sync server, or
        /// `this-machine`.
        #[arg(long, value_name = "ACCOUNT")]
        to: String,
        /// Where a Skill lives now, when Skills of one name live in several
        /// Accounts: an Account's email address or Sync server, or
        /// `this-machine`.
        #[arg(long, value_name = "ACCOUNT")]
        from: Option<String>,
    },
    /// Start a Run of an Automation that starts from a terminal command.
    /// Prints the Run's Task id. Any other Automation is refused; `concierge
    /// automation run-now` starts those by hand.
    Run {
        /// The Automation: its slug (`hows-it-going`, as `concierge
        /// automation list` shows), its name, its id, or the start of its id.
        automation: AutomationRef,
        /// Follow the Run's Task until it's idle.
        #[arg(long)]
        follow: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ComputerUseCommand {
    /// Stop a Task's Computer use session for the rest of its turn. The
    /// next turn asks for consent again.
    Stop {
        /// The Task: its id, or the start of it.
        task: TaskRef,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Mode {
    Ask,
    Auto,
    /// Never ask, permanent deletes included. Asks you to confirm first.
    NeverAsk,
}

impl From<Mode> for ApprovalMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Ask => Self::Ask,
            Mode::Auto => Self::Auto,
            Mode::NeverAsk => Self::NeverAsk,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Switch {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Level {
    Sandboxed,
    Folder,
    Home,
    Full,
}

impl From<Level> for AccessLevel {
    fn from(level: Level) -> Self {
        match level {
            Level::Sandboxed => Self::Sandboxed,
            Level::Folder => Self::FolderAccess,
            Level::Home => Self::HomeAccess,
            Level::Full => Self::FullAccess,
        }
    }
}

/// A Harness as `--harness` takes it: `claude-code`, `codex`, `pi` or `muse`.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum HarnessName {
    ClaudeCode,
    Codex,
    Pi,
    Muse,
}

impl From<HarnessName> for Harness {
    /// Returns the Harness the command line's `name` stands for.
    fn from(name: HarnessName) -> Self {
        match name {
            HarnessName::ClaudeCode => Self::ClaudeCode,
            HarnessName::Codex => Self::Codex,
            HarnessName::Pi => Self::Pi,
            HarnessName::Muse => Self::Muse,
        }
    }
}

/// Why a command failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CliError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error("{0}")]
    Usage(String),
    #[error("couldn't read the message from stdin")]
    Stdin(#[source] io::Error),
    #[error("{0}")]
    App(String),
}

fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("concierge: couldn't start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(async {
        match run(arguments).await {
            Ok(code) => code,
            Err(error) => {
                eprintln!("concierge: {}", render::error_chain(&error));
                ExitCode::FAILURE
            }
        }
    });
    // A read of the terminal still waiting for a line would otherwise hold
    // the exit until the user pressed Enter.
    runtime.shutdown_background();
    code
}

async fn run(arguments: Arguments) -> Result<ExitCode, CliError> {
    // A Share goes to the app, not the daemon, which it reaches only to
    // look up a Task by the start of its id.
    match arguments.command {
        Command::Share {
            task,
            new,
            text,
            files,
        } => return share::share(arguments.socket, task, new, text, files).await,
        Command::BrowserHost { .. } => return Ok(share::browser_host().await),
        _ => {}
    }
    let client = match arguments.socket {
        Some(socket) => Client::connect(socket, CLIENT_NAME).await?,
        None => Client::connect_default(CLIENT_NAME).await?,
    };
    let account = placement::choice(&client, arguments.account.as_deref()).await?;
    match arguments.command {
        command @ (Command::Chat { .. }
        | Command::Attach { .. }
        | Command::Run { .. }
        | Command::Automation { .. }) => followed(&client, command, account).await,
        command @ (Command::Project { .. }
        | Command::Folder { .. }
        | Command::Memory { .. }
        | Command::Skill { .. }
        | Command::Grant { .. }
        | Command::ComputerUse { .. }
        | Command::Daemon { .. }
        | Command::Move { .. }) => {
            manage(&client, command, account).await?;
            Ok(ExitCode::SUCCESS)
        }
        command @ (Command::Defaults { .. }
        | Command::Network { .. }
        | Command::Connectors(_)
        | Command::Storage { .. }
        | Command::Diagnostics
        | Command::Account { .. }) => {
            settings(&client, command).await?;
            Ok(ExitCode::SUCCESS)
        }
        command @ (Command::Tasks { .. }
        | Command::Outputs { .. }
        | Command::Projects
        | Command::Grants) => {
            show(&client, command).await?;
            Ok(ExitCode::SUCCESS)
        }
        command => {
            act(&client, command).await?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Carries out a command that can follow a Task, and so decides the exit
/// code.
///
/// A message to an existing Task leaves its mode alone, so there is nothing to
/// confirm. `client` is the daemon that runs `command`; `account` is the
/// Account a new Chat or an `automation` command is for.
async fn followed(
    client: &Client,
    command: Command,
    account: Option<AccountChoice>,
) -> Result<ExitCode, CliError> {
    match command {
        Command::Chat {
            task,
            project,
            folders,
            read_only,
            access,
            harness,
            grants,
            no_grants,
            auto,
            ask,
            never_ask,
            yes,
            message,
        } => {
            let approval_mode = flagged_mode(auto, ask, never_ask);
            if task.is_none() && !never_ask::confirm(approval_mode, yes)? {
                return Ok(ExitCode::SUCCESS);
            }
            let new = NewTask {
                project,
                folders,
                read_only,
                access: access.map(AccessLevel::from),
                harness: harness.map(Harness::from),
                grants: named_grants(grants, no_grants),
                approval_mode,
                account,
            };
            chat(client, task, new, message).await
        }
        Command::Attach { task, follow } => {
            attach_task(client, task.resolve(client).await?, follow).await
        }
        Command::Automation { command } => automation::automation(client, command, account).await,
        Command::Run { automation, follow } => {
            automation::run_from_terminal(client, &automation, follow).await
        }
        _ => Ok(ExitCode::SUCCESS),
    }
}

/// The Approval mode `--auto`, `--ask` or `--never-ask` names, if one does.
pub(crate) const fn flagged_mode(auto: bool, ask: bool, never_ask: bool) -> Option<ApprovalMode> {
    if never_ask {
        Some(ApprovalMode::NeverAsk)
    } else if auto {
        Some(ApprovalMode::Auto)
    } else if ask {
        Some(ApprovalMode::Ask)
    } else {
        None
    }
}

/// The Grants `concierge chat` names: none when it says `--no-grants`, the
/// ones listed when it lists some, and `None`, the default Grants its level
/// permits, when it says nothing.
fn named_grants(grants: Vec<GrantName>, no_grants: bool) -> Option<Vec<Grant>> {
    if no_grants {
        Some(Vec::new())
    } else if grants.is_empty() {
        None
    } else {
        Some(grants.into_iter().map(Grant::from).collect())
    }
}

/// Carries out a command that changes Projects, Folders, Memory, Skills,
/// Grants, Computer use or the daemon.
async fn manage(
    client: &Client,
    command: Command,
    account: Option<AccountChoice>,
) -> Result<(), CliError> {
    match command {
        Command::Project { command } => project::project(client, command, account).await?,
        Command::Folder { command } => project::folder(client, command).await?,
        Command::Memory { command } => memory::memory(client, command).await?,
        Command::Skill { command } => skill::skill(client, command, account).await?,
        Command::Move {
            kind,
            thing,
            to,
            from,
        } => {
            placement::move_thing(client, kind, &thing, &to, from.as_deref()).await?;
        }
        Command::Grant { task, grant, state } => {
            switch_grant(client, &task, grant.into(), matches!(state, Switch::On)).await?;
        }
        Command::ComputerUse { command } => computer_use(client, command).await?,
        Command::Daemon { command } => daemon::daemon(client, command).await?,
        _ => {}
    }
    Ok(())
}

/// Shows or changes what the app's Settings cover: the defaults, the hosts
/// sandboxes reach, what Concierge keeps on disk, the diagnostics and the
/// Account.
async fn settings(client: &Client, command: Command) -> Result<(), CliError> {
    match command {
        Command::Defaults { command } => defaults::defaults(client, command).await?,
        Command::Network { command } => network::network(client, command).await?,
        Command::Connectors(args) => connectors::connectors(client, args).await?,
        Command::Storage { show, command } => storage::storage(client, show, command).await?,
        Command::Diagnostics => diagnostics::diagnostics(client).await?,
        Command::Account { command } => account::account(client, command).await?,
        _ => {}
    }
    Ok(())
}

/// Prints a list: Tasks, a Task's Outputs or Projects.
async fn show(client: &Client, command: Command) -> Result<(), CliError> {
    let shown = match command {
        Command::Tasks { all } => {
            render::task_table(&client.list_tasks(all).await?, render::now_millis())
        }
        Command::Outputs { task, work_files } => project::output_list(
            &client.outputs(task.resolve(client).await?).await?,
            work_files,
        ),
        Command::Projects => project::project_table(&client.list_projects().await?),
        Command::Grants => render::grant_table(&client.check_grants().await?),
        _ => return Ok(()),
    };
    out(&shown);
    Ok(())
}

/// Carries out `command`, one that tells one Task to do something, asking
/// `client`.
///
/// # Errors
///
/// No Task matches, or the daemon refuses.
async fn act(client: &Client, command: Command) -> Result<(), CliError> {
    match command {
        Command::Interrupt { task } => client.interrupt(task.resolve(client).await?).await?,
        Command::Mode { task, mode, yes } => set_mode(client, &task, mode.into(), yes).await?,
        Command::Access { task, level } => set_access(client, &task, level.into()).await?,
        Command::Archive { task } => client.archive(task.resolve(client).await?).await?,
        Command::Unarchive { task } => client.unarchive(task.resolve(client).await?).await?,
        Command::Delete { task } => client.delete_task(task.resolve(client).await?).await?,
        _ => {}
    }
    Ok(())
}

/// Sets the Approval mode of `task` to `mode` through `client`, after asking
/// about Never ask unless `yes`.
///
/// # Errors
///
/// No Task matches, the question can't be asked, or the daemon refuses.
async fn set_mode(
    client: &Client,
    task: &TaskRef,
    mode: ApprovalMode,
    yes: bool,
) -> Result<(), CliError> {
    if never_ask::confirm(Some(mode), yes)? {
        client
            .set_approval_mode(task.resolve(client).await?, mode)
            .await?;
    }
    Ok(())
}

/// Sets the Access level of `task` to `level` through `client` and says when
/// it takes effect.
///
/// # Errors
///
/// No Task matches, or the daemon refuses.
async fn set_access(client: &Client, task: &TaskRef, level: AccessLevel) -> Result<(), CliError> {
    let task = task.resolve(client).await?;
    client.set_access_level(task, level).await?;
    let id = task.to_string();
    eprintln!(
        "Task {} is at {} from its next message.",
        id.get(..13).unwrap_or(&id),
        level
    );
    Ok(())
}

/// Carries out a `computer-use` command.
async fn computer_use(client: &Client, command: ComputerUseCommand) -> Result<(), CliError> {
    match command {
        ComputerUseCommand::Stop { task } => {
            let task = task.resolve(client).await?;
            client.stop_computer_use(task).await?;
            let id = task.to_string();
            eprintln!(
                "Stopped Computer use for Task {} until its next turn.",
                id.get(..13).unwrap_or(&id)
            );
        }
    }
    Ok(())
}

/// Switches a Grant on or off for a Task and says when it takes effect.
async fn switch_grant(
    client: &Client,
    task: &TaskRef,
    grant: Grant,
    enabled: bool,
) -> Result<(), CliError> {
    let task = task.resolve(client).await?;
    client.set_grant(task, grant, enabled).await?;
    let id = task.to_string();
    eprintln!(
        "Task {} {} {grant} from its next message.",
        id.get(..13).unwrap_or(&id),
        if enabled { "holds" } else { "no longer holds" },
    );
    Ok(())
}

/// Shows the history of `task`, then follows it until it's idle, or until
/// Ctrl-C with `follow`, asking the daemon through `client`. Returns how the
/// CLI exits.
///
/// A Failed Task that isn't followed fails here, as it does when the
/// reconnect path finds it so.
///
/// # Errors
///
/// The Task is gone, or the daemon can't be asked.
pub(crate) async fn attach_task(
    client: &Client,
    task: TaskId,
    follow: bool,
) -> Result<ExitCode, CliError> {
    let (history, subscription) = match client.attach(task).await {
        Ok(attached) => attached,
        Err(ClientError::Daemon(failure)) if failure.kind == FailureKind::UnknownTask => {
            return Err(CliError::App(format!(
                "There's no Task {task}; it was deleted or never existed."
            )));
        }
        Err(error) => return Err(error.into()),
    };
    let state = subscription.state().clone();
    let mut following = Follow::new(client, subscription);
    following.show_history(&history);
    let busy = !matches!(
        state.task.status,
        TaskStatus::Idle | TaskStatus::Failed { .. }
    );
    if !follow && !busy {
        if let TaskStatus::Failed { message } = &state.task.status {
            eprintln!("{}", render::visible(message));
            return Ok(ExitCode::FAILURE);
        }
        return Ok(ExitCode::SUCCESS);
    }
    following.show_state(&state);
    let until = if follow { Until::Detached } else { Until::Idle };
    following.run(until).await
}

/// What a new Task from `concierge chat` starts with. Anything left `None`
/// is the default for new Tasks (ADR 0032, ADR 0040).
struct NewTask {
    project: Option<ProjectRef>,
    folders: Vec<PathBuf>,
    read_only: Vec<PathBuf>,
    access: Option<AccessLevel>,
    harness: Option<Harness>,
    grants: Option<Vec<Grant>>,
    approval_mode: Option<ApprovalMode>,
    account: Option<AccountChoice>,
}

async fn chat(
    client: &Client,
    task: Option<TaskRef>,
    new: NewTask,
    message: Vec<String>,
) -> Result<ExitCode, CliError> {
    let message = message_text(&message)?;
    let task = if let Some(task) = task {
        task.resolve(client).await?
    } else {
        // With a Project, a read-only Folder may be one of its; the daemon
        // knows which.
        if new.project.is_none() {
            project::check_among(&new.read_only, &new.folders)?;
        }
        let project = match &new.project {
            Some(project) => Some(project.resolve(client).await?),
            None => None,
        };
        let task = client
            .create_task_from(concierge_client::NewTask {
                access: new.access,
                approval_mode: new.approval_mode,
                project,
                folders: new.folders,
                read_only: new.read_only,
                grants: new.grants,
                harness: new.harness,
                account: new.account,
            })
            .await?;
        eprintln!("Task {}", task.id);
        task.id
    };
    let subscription = client.subscribe_task(task).await?;
    refuse_busy(subscription.state())?;
    if client.send_message(task, message, Vec::new()).await? == SendOutcome::Held {
        eprintln!("(another Machine runs a turn in this Task; the message waits for it)");
    }
    Follow::new(client, subscription).run(Until::TurnEnds).await
}

/// Refuses to send to a Task that's still busy with a turn: the new
/// message would interrupt it, or wait unseen behind a permission request or a Question.
fn refuse_busy(state: &TaskState) -> Result<(), CliError> {
    if state.task.status.is_busy() {
        let task = state.task.id;
        return Err(CliError::Usage(format!(
            "Task {task} is still working; `concierge attach {task}` follows it until it's done"
        )));
    }
    Ok(())
}

/// Writes to stdout at once. A closed stdout, as when piped into `head`,
/// isn't worth a panic.
pub(crate) fn out(text: &str) {
    let mut stdout = io::stdout().lock();
    let _closed = stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush());
}

/// The message from the arguments, or from stdin when there are none and
/// stdin isn't a terminal.
fn message_text(words: &[String]) -> Result<String, CliError> {
    let message = if words.is_empty() && !io::stdin().is_terminal() {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(CliError::Stdin)?;
        text
    } else {
        words.join(" ")
    };
    if message.trim().is_empty() {
        return Err(CliError::Usage(
            "say something: concierge chat \"your message\"".to_owned(),
        ));
    }
    Ok(message)
}
