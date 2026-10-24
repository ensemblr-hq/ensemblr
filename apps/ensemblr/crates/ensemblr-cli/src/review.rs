//! `ensemblr changes|diff|comment|pr` (phase 10, Builder B): thin, enough
//! for tests and the bench client. A merge without `--yes` prints the
//! preview and exits 2, sending nothing.
#![expect(
    clippy::unused_async,
    reason = "step 0: Builder B writes these; delete this with the stub"
)]
#![expect(dead_code, reason = "step 0: Builder B reads the arguments")]

use std::process::ExitCode;

use clap::{Args, Subcommand, ValueEnum};
use ensemblr_client::Client;

use crate::CliError;
use crate::refs::WorkspaceRef;

/// Phase 10's commands, flattened into the top level.
#[derive(Debug, Subcommand)]
pub(crate) enum ReviewCommand {
    /// List a Workspace's changed files.
    Changes {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Which changes.
        #[command(flatten)]
        source: Source,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show one file's diff.
    Diff {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// The file, relative to the worktree.
        path: String,
        /// Which changes.
        #[command(flatten)]
        source: Source,
        /// Print it as patch text.
        #[arg(long)]
        patch: bool,
    },
    /// Review comments.
    Comment {
        #[command(subcommand)]
        command: CommentCommand,
    },
    /// The Workspace's pull request.
    Pr {
        #[command(subcommand)]
        command: PrCommand,
    },
}

/// Which changes a listing or a diff shows; All changes by default.
#[derive(Debug, Args)]
pub(crate) struct Source {
    /// Only what isn't committed.
    #[arg(long, conflicts_with = "commit")]
    pub(crate) uncommitted: bool,
    /// One commit, against its first parent.
    #[arg(long, value_name = "COMMIT")]
    pub(crate) commit: Option<String>,
}

/// What to do with comments.
#[derive(Debug, Subcommand)]
pub(crate) enum CommentCommand {
    /// Comment on a file, or a line of it (`PATH:LINE`, 1-based).
    Add {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// The file, or `file:line`.
        at: String,
        /// What the comment says.
        text: String,
    },
    /// List the Workspace's comments.
    List {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Resolve comments.
    Resolve {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// The comments' ids.
        #[arg(required = true)]
        comments: Vec<String>,
    },
}

/// How a pull request merges.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Method {
    /// One squashed commit.
    Squash,
    /// A merge commit.
    Merge,
    /// Rebased onto the base.
    Rebase,
}

/// What to do with the pull request.
#[derive(Debug, Subcommand)]
pub(crate) enum PrCommand {
    /// Its state, checks and git status.
    Status {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// Print it as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Push the branch.
    Push {
        /// The Workspace.
        workspace: WorkspaceRef,
    },
    /// Merge it: without `--yes`, print what would happen and exit 2.
    Merge {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// How.
        #[arg(long, value_enum, default_value_t = Method::Squash)]
        method: Method,
        /// Merge despite failing or pending checks, where policy allows.
        #[arg(long)]
        admin: bool,
        /// Merge, rather than only show what would happen.
        #[arg(long)]
        yes: bool,
    },
}

/// Runs `command`.
pub(crate) async fn review(client: &Client, command: ReviewCommand) -> Result<ExitCode, CliError> {
    let _ = client;
    drop(command);
    Err(CliError::Usage(
        "not yet: phase 10's Builder B writes this".to_owned(),
    ))
}
