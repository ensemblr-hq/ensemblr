//! Phase 11's commands (TSC-323), flattened into the CLI's own: `ensemblr
//! mode`, `plan` and `queue` (Builder B, `agent/modes.rs`), `ensemblr
//! checkpoint` and `link` (Builder C, `agent/files.rs`). The CLI can do
//! anything the app can (ADR 0105); each prints the codes' English
//! fallbacks (ADR 0115).

mod files;
mod modes;

use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use ensemblr_client::Client;

use crate::CliError;
use crate::refs::{SessionRef, WorkspaceRef};

/// Phase 11's commands.
#[derive(Debug, Subcommand)]
pub(crate) enum AgentCommand {
    /// Turn a Session's Plan Mode or AFK on, or both off.
    Mode {
        /// The Session: its id, or the start of its id.
        session: SessionRef,
        /// `plan`, `afk` or `off`.
        mode: ModeWord,
    },
    /// A Session's plan: show it, or decide on it.
    Plan {
        #[command(subcommand)]
        command: PlanCommand,
    },
    /// A Workspace's checkpoints: list them, or restore one.
    Checkpoint {
        #[command(subcommand)]
        command: CheckpointCommand,
    },
    /// Set a Session's linked directories; none clears them.
    Link {
        /// The Session.
        session: SessionRef,
        /// The directories, absolute.
        dirs: Vec<PathBuf>,
    },
    /// The compute queue: list its jobs, cancel one, or start one now.
    Queue {
        #[command(subcommand)]
        command: QueueCommand,
    },
}

/// What `ensemblr mode` sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModeWord {
    /// Plan Mode on, AFK off.
    Plan,
    /// AFK on, Plan Mode off.
    Afk,
    /// Both off.
    Off,
}

/// `ensemblr plan …`.
#[derive(Debug, Subcommand)]
pub(crate) enum PlanCommand {
    /// Print the plan.
    Show {
        /// The Session.
        session: SessionRef,
    },
    /// Approve it: a turn implements it.
    Approve {
        /// The Session.
        session: SessionRef,
    },
    /// Ask for changes.
    Refine {
        /// The Session.
        session: SessionRef,
    },
    /// Hand it to a new Session in the same Workspace.
    Handoff {
        /// The Session.
        session: SessionRef,
        /// The new Session's model; the same one by default.
        #[arg(long)]
        model: Option<String>,
    },
}

/// `ensemblr checkpoint …`.
#[derive(Debug, Subcommand)]
pub(crate) enum CheckpointCommand {
    /// List a Workspace's checkpoints, newest first.
    List {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Put a Workspace's files back to before a turn, as unstaged changes.
    Restore {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// The checkpoint: its turn id.
        turn: String,
        /// Also branch the conversation there.
        #[arg(long)]
        branch: bool,
    },
}

/// `ensemblr queue …`.
#[derive(Debug, Subcommand)]
pub(crate) enum QueueCommand {
    /// List the jobs.
    List {
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Cancel a job.
    Cancel {
        /// Its id.
        job: String,
    },
    /// Start a queued job now.
    StartNow {
        /// Its id.
        job: String,
    },
}

/// Runs `command` against the daemon.
pub(crate) async fn run(client: &Client, command: AgentCommand) -> Result<(), CliError> {
    match command {
        AgentCommand::Mode { session, mode } => modes::mode(client, &session, mode).await,
        AgentCommand::Plan { command } => modes::plan(client, command).await,
        AgentCommand::Queue { command } => modes::queue(client, command).await,
        AgentCommand::Checkpoint { command } => files::checkpoint(client, command).await,
        AgentCommand::Link { session, dirs } => files::link(client, &session, dirs).await,
    }
}
