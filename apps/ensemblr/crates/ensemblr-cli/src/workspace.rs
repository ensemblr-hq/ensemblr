//! `ensemblr workspace create|list|rename|mode|archive|restore|delete`.

mod issue_source;

use clap::{ArgGroup, Args, Subcommand, ValueEnum};
use ensemblr_client::{Client, ClientError, Failure, NewWorkspace, SourceRequest};
use ensemblr_core::PermissionMode;

use crate::refs::{ProjectRef, WorkspaceRef};
use crate::render::{self, visible};
use crate::{CliError, json, out};

/// What to do with Workspaces.
#[derive(Debug, Subcommand)]
pub(crate) enum WorkspaceCommand {
    /// Create a Workspace: a worktree on a new branch cut from the Base
    /// branch, or on an existing branch, pull request or issue.
    Create(Create),
    /// List live Workspaces, or archived ones.
    List {
        /// Only this Project's.
        #[arg(long, value_name = "PROJECT")]
        project: Option<ProjectRef>,
        /// Archived Workspaces instead of live ones.
        #[arg(long)]
        archived: bool,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Rename a Workspace, its branch, or both. Ensemblr won't rename it by
    /// itself after that.
    #[command(group(ArgGroup::new("new").required(true).multiple(true).args(["name", "branch"])))]
    Rename {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Its new name.
        #[arg(long)]
        name: Option<String>,
        /// Its branch's new name. An adopted branch keeps its name.
        #[arg(long, value_name = "BRANCH")]
        branch: Option<String>,
    },
    /// Set how far a Workspace's agents act without asking.
    Mode {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// `trusted` acts inside the Workspace, `approval` asks for every
        /// write, `read-only` refuses writes, `default` takes config.json's.
        mode: Mode,
    },
    /// Archive a Workspace: keep its changes and `.context/`, and remove its
    /// worktree.
    Archive {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
    },
    /// Put an archived Workspace's worktree and changes back.
    Restore {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
    },
    /// Delete a Workspace for good: its archive, worktree and the branch it
    /// cut. An adopted branch stays.
    Delete {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Yes, delete it; nothing brings it back.
        #[arg(long, required = true)]
        yes: bool,
    },
}

/// A Permission mode, as the command line names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Mode {
    /// Workspace trusted.
    Trusted,
    /// Approval required.
    Approval,
    /// Read only.
    ReadOnly,
    /// config.json's.
    Default,
}

impl Mode {
    const fn permission_mode(self) -> Option<PermissionMode> {
        match self {
            Self::Trusted => Some(PermissionMode::WorkspaceTrusted),
            Self::Approval => Some(PermissionMode::ApprovalRequired),
            Self::ReadOnly => Some(PermissionMode::ReadOnly),
            Self::Default => None,
        }
    }
}

/// `workspace create`'s arguments.
#[derive(Debug, Args)]
pub(crate) struct Create {
    /// Its Project: a name, an id, or the start of an id.
    pub(crate) project: ProjectRef,
    /// Adopt this branch, or with --duplicate cut a new one from it.
    #[arg(long, value_name = "BRANCH", conflicts_with_all = ["pr", "issue", "linear"])]
    pub(crate) branch: Option<String>,
    /// Cut a new branch from --branch's tip, which it merges back into,
    /// instead of adopting it.
    #[arg(long, requires = "branch")]
    pub(crate) duplicate: bool,
    /// Adopt this pull request or merge request's head branch, or, from
    /// your fork or the parent repository, cut a branch at its head.
    #[arg(
        long,
        visible_alias = "mr",
        value_name = "NUMBER",
        conflicts_with_all = ["issue", "linear"]
    )]
    pub(crate) pr: Option<u64>,
    /// Cut a branch for a forge issue number or a connected Kaneo issue link.
    #[arg(long, value_name = "NUMBER|URL", conflicts_with = "linear")]
    pub(crate) issue: Option<String>,
    /// Cut a branch for this Linear issue, such as `TSC-419`, found across
    /// the connected Linear accounts.
    #[arg(long, value_name = "IDENTIFIER")]
    pub(crate) linear: Option<String>,
    /// Its Base branch, instead of the source's or the Project's.
    #[arg(long, value_name = "BRANCH")]
    pub(crate) base: Option<String>,
    /// Its name, instead of a generated one.
    #[arg(long)]
    pub(crate) name: Option<String>,
    /// The first prompt, which names it until you do.
    #[arg(long, value_name = "TEXT")]
    pub(crate) prompt: Option<String>,
    /// Print the Workspace as JSON.
    #[arg(long)]
    pub(crate) json: bool,
}

/// Carries out a `workspace` command.
pub(crate) async fn workspace(client: &Client, command: WorkspaceCommand) -> Result<(), CliError> {
    match command {
        WorkspaceCommand::Create(arguments) => create(client, arguments).await,
        WorkspaceCommand::List {
            project,
            archived,
            json,
        } => {
            let project = match project {
                Some(project) => Some(project.resolve(client).await?),
                None => None,
            };
            let workspaces = client.list_workspaces(project, archived).await?;
            if json {
                out(&json::pretty(&workspaces)?)
            } else {
                let projects = client.list_projects().await?;
                out(&render::workspace_table(&workspaces, &projects, archived))
            }
        }
        command => change(client, command).await,
    }
}

/// Creates a Workspace from `arguments` using `client` and prints its summary.
/// # Errors
/// Returns issue resolution, daemon or output failures.
async fn create(client: &Client, arguments: Create) -> Result<(), CliError> {
    let Create {
        project,
        branch,
        duplicate,
        pr,
        issue,
        linear,
        base,
        name,
        prompt,
        json,
    } = arguments;
    let source = match (branch, pr, issue, linear) {
        (Some(name), ..) => SourceRequest::Branch { name, duplicate },
        (None, Some(number), ..) => SourceRequest::PullRequest {
            number,
            accepted: None,
        },
        (None, None, Some(input), _) => issue_source::source(client, &input).await?,
        (None, None, None, Some(identifier)) => {
            let (account, issue) = client.resolve_linear_issue(identifier, None).await?;
            SourceRequest::LinearIssue { account, issue }
        }
        (None, None, None, None) => SourceRequest::DefaultBranch,
    };
    let new = NewWorkspace {
        id: None,
        project: project.resolve(client).await?,
        source,
        base,
        name,
        prompt,
    };
    let created = client.create_workspace(new).await.map_err(refused)?;
    eprint!("{}", render::notices(&created.notices));
    if json {
        return out(&json::pretty(&created.summary)?);
    }
    let projects = client.list_projects().await?;
    out(&render::workspace_table(
        &[created.summary],
        &projects,
        false,
    ))
}

/// `error` from a create, with where to agree to another user's pull request.
fn refused(error: ClientError) -> CliError {
    match error {
        ClientError::Daemon(Failure::ForkAsks { number, .. }) => CliError::Usage(format!(
            "pull request #{number} comes from a repository that isn't yours; agree to run its \
             code in the app, under Create Workspace from…"
        )),
        other => other.into(),
    }
}

/// Renames, archives, restores or deletes a Workspace, and says so on
/// standard error.
async fn change(client: &Client, command: WorkspaceCommand) -> Result<(), CliError> {
    match command {
        WorkspaceCommand::Rename {
            workspace,
            name,
            branch,
        } => {
            let id = workspace.resolve(client).await?;
            let renamed = client.rename_workspace(id, name, branch).await?;
            eprint!("{}", render::notices(&renamed.notices));
            eprintln!(
                "Renamed to {}, on branch {}.",
                visible(renamed.summary.name.as_str()),
                visible(renamed.summary.branch.as_str())
            );
        }
        WorkspaceCommand::Mode { workspace, mode } => {
            let id = workspace.resolve(client).await?;
            let changed = client
                .set_permission_mode(id, mode.permission_mode())
                .await?;
            let word = serde_json::to_value(changed.summary.permission_mode)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default();
            eprintln!("{} is {word} now.", visible(changed.summary.name.as_str()));
        }
        WorkspaceCommand::Archive { workspace } => {
            let id = workspace.resolve(client).await?;
            let archived = client.archive_workspace(id).await?;
            eprint!("{}", render::notices(&archived.notices));
            eprintln!(
                "Archived {}; freed {}.",
                visible(archived.summary.name.as_str()),
                render::readable_size(archived.bytes_reclaimed)
            );
        }
        WorkspaceCommand::Restore { workspace } => {
            let id = workspace.resolve(client).await?;
            let restored = client.restore_workspace(id).await?;
            eprint!("{}", render::notices(&restored.notices));
            eprintln!("Restored {}.", visible(restored.summary.name.as_str()));
        }
        WorkspaceCommand::Delete { workspace, yes } => {
            // clap refuses the command without --yes; this keeps it so.
            if !yes {
                return Err(CliError::Usage("deleting needs --yes".to_owned()));
            }
            let id = workspace.resolve(client).await?;
            client.delete_workspace(id).await?;
            eprintln!("Deleted the Workspace.");
        }
        WorkspaceCommand::Create(_) | WorkspaceCommand::List { .. } => {}
    }
    Ok(())
}
