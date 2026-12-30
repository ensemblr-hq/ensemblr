//! The arguments of the Workspace ops (Builder B): tabs and focus, the
//! board, pull requests, the diff and its comments, Linear, the
//! Concierge's own ops and the `/invoke`-only gate and issue. Field names
//! and required flags are frozen by the conformance test; the doc comments
//! are what the model reads, and [`Args::check`]'s rules are B's.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::terminal::{ScriptKind, one_terminal};
use super::{invalid, workspace_relative};
use crate::envelope::Envelope;

/// What `open_tab` opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TabVariant {
    /// A file, read only.
    File,
    /// A file's diff.
    Diff,
    /// A review comment.
    Comment,
}

/// `ensemblr_open_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OpenTab {
    /// `file`, `diff` or `comment`.
    pub variant: TabVariant,
    /// The file, relative to the Workspace's root (`file` and `diff`).
    pub file_path: Option<String>,
    /// The turn whose change to show.
    pub turn_id: Option<String>,
    /// The comment's text (`comment`).
    pub comment_body: Option<String>,
    /// A pull request's number.
    pub pr_number: Option<u64>,
}

/// `ensemblr_focus_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FocusTab {
    /// The chat tab to bring forward.
    pub chat_tab_id: String,
}

/// `ensemblr_focus_dock_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FocusDockTab {
    /// The terminal; or name it by `kind`, not both.
    pub terminal_id: Option<String>,
    /// `setup` or `run`; or name it by `terminalId`, not both.
    pub kind: Option<ScriptKind>,
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
}

/// A panel of the Workspace's window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    /// The agents.
    Agents,
    /// The files.
    Files,
    /// The changes.
    Changes,
    /// The checks.
    Checks,
}

/// `ensemblr_focus_panel`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FocusPanel {
    /// `agents`, `files`, `changes` or `checks`.
    pub panel: Panel,
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_focus_workspace`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FocusWorkspace {
    /// The Workspace to bring forward.
    pub workspace_id: String,
}

/// `ensemblr_create_workspace`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CreateWorkspace {
    /// The Project, from `list_projects`. An automation run leaves it out:
    /// it is the run's own Project.
    pub project_id: Option<String>,
    /// The Workspace's name in plain words, such as `Fix login redirect`.
    /// The branch is derived from the name.
    pub name: String,
    /// The branch to start from; the Project's base when left out. Not
    /// with `source`.
    pub base_branch: Option<String>,
    /// Where the Workspace's branch comes from (an automation run's):
    /// the Project's base, an existing branch, a pull request, a Linear
    /// issue or a forge issue. Left out, it is the Project's base. Not
    /// with `baseBranch`.
    pub source: Option<WorkspaceSource>,
}

/// Where a new Workspace's branch comes from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum WorkspaceSource {
    /// A new branch cut from the Project's base, or from `base`.
    Base {
        /// The branch to cut from; the Project's base when left out.
        base: Option<String>,
    },
    /// Adopt an existing branch.
    Branch {
        /// The branch's name.
        branch: String,
    },
    /// A pull or merge request: its head branch, or, from another
    /// repository, a new branch at its head commit.
    PullRequest {
        /// The pull request's number.
        number: u64,
    },
    /// A new branch for a Linear issue, found across the connected
    /// accounts.
    LinearIssue {
        /// The issue's identifier, such as `TSC-312`.
        identifier: String,
    },
    /// A new branch for an issue on the Project's forge.
    ForgeIssue {
        /// The issue's number.
        number: u64,
    },
}

/// A Workspace's column on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Not started.
    Backlog,
    /// Under way.
    InProgress,
    /// Waiting for review.
    InReview,
    /// Done.
    Done,
    /// Dropped.
    Canceled,
}

/// `ensemblr_set_workspace_status`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetWorkspaceStatus {
    /// The column.
    pub status: Status,
    /// Another Workspace (the Concierge only); your own when left out.
    pub workspace_id: Option<String>,
}

/// How a pull request merges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    /// One commit (the default).
    Squash,
    /// A merge commit.
    Merge,
    /// Rebased onto the base.
    Rebase,
}

/// `ensemblr_merge_pull_request`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MergePullRequest {
    /// `squash` (the ordinary default), `merge` or `rebase`. Carried commits default to merge and refuse squash or rebase.
    pub method: Option<MergeMethod>,
    /// The Workspace to act in. The Concierge, which has none of its own,
    /// names one; every other caller acts in its own and leaves it out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_get_workspace_status`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetWorkspaceStatus {
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_list_projects`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListProjects {}

/// `ensemblr_list_workspaces`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListWorkspaces {}

/// `ensemblr_list_worktrees`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListWorktrees {}

/// `ensemblr_merge_worktree`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MergeWorktree {
    /// The Child worktree to merge back into the root worktree, from
    /// `list_worktrees`. Removing the Child worktree deletes any files git
    /// ignores there, except the shared .context. Copy anything you need
    /// first.
    pub worktree_id: String,
}

/// `ensemblr_discard_worktree`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DiscardWorktree {
    /// The Child worktree to throw away, from `list_worktrees`; its work
    /// stays under a snapshot ref, and files git ignores are deleted.
    pub worktree_id: String,
}

/// `ensemblr_get_workspace_diff`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetWorkspaceDiff {
    /// One file's diff, relative to the Workspace's root; not with `stat`.
    pub file_path: Option<String>,
    /// Only the files and their counts; read this first.
    pub stat: Option<bool>,
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
    /// A Child worktree of the Workspace, diffed against its merge base
    /// with the root branch (ADR 0206); the root worktree when left out.
    pub worktree_id: Option<String>,
}

/// `ensemblr_get_diff_comments`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetDiffComments {
    /// One file's comments, relative to the Workspace's root.
    pub file_path: Option<String>,
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
}

/// One review comment to add.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NewComment {
    /// The file, relative to the Workspace's root.
    pub file_path: String,
    /// The line; the whole file when left out or `null`.
    pub line_number: Option<u32>,
    /// The comment, at most 4000 characters.
    pub body: String,
}

/// `ensemblr_add_diff_comments`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AddDiffComments {
    /// One to 50 comments.
    pub comments: Vec<NewComment>,
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_resolve_diff_comments`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ResolveDiffComments {
    /// One to 50 comment ids.
    pub comment_ids: Vec<String>,
    /// Another Workspace; your own when left out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_linear_list_issues`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LinearListIssues {
    /// The Linear account, when more than one is connected.
    pub account_id: Option<String>,
    /// Words to search for.
    pub query: Option<String>,
    /// One team's issues.
    pub team_id: Option<String>,
    /// Read Linear again rather than the cache.
    pub refresh: Option<bool>,
}

/// `ensemblr_linear_get_issue`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LinearGetIssue {
    /// The Linear account, when more than one is connected.
    pub account_id: Option<String>,
    /// The issue: its id or its key, `ENG-123`.
    pub issue_id: String,
    /// Read Linear again rather than the cache.
    pub refresh: Option<bool>,
}

/// `ensemblr_linear_get_metadata`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LinearGetMetadata {
    /// The Linear account, when more than one is connected.
    pub account_id: Option<String>,
    /// Read Linear again rather than the cache.
    pub refresh: Option<bool>,
}

/// `ensemblr_linear_create_comment`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LinearCreateComment {
    /// The Linear account, when more than one is connected.
    pub account_id: Option<String>,
    /// The issue: its id or its key, `ENG-123`.
    pub issue_id: String,
    /// The comment, at most 8000 characters.
    pub comment_body: String,
}

/// `ensemblr_linear_create_issue`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LinearCreateIssue {
    /// The Linear account, when more than one is connected.
    pub account_id: Option<String>,
    /// Who it goes to.
    pub assignee_id: Option<String>,
    /// The issue's text, at most 32000 characters.
    pub description: Option<String>,
    /// At most 10 labels.
    pub label_ids: Option<Vec<String>>,
    /// 0 (none) to 4 (low).
    pub priority: Option<u8>,
    /// The Linear project.
    pub project_id: Option<String>,
    /// A backlog, triage or unstarted state.
    pub state_id: Option<String>,
    /// The team, from `linear_get_metadata`.
    pub team_id: String,
    /// The title, at most 255 characters.
    pub title: String,
}

/// `ensemblr_linear_update_issue`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LinearUpdateIssue {
    /// The Linear account, when more than one is connected.
    pub account_id: Option<String>,
    /// The issue: its id or its key, `ENG-123`.
    pub issue_id: String,
    /// An open state, or canceled/duplicate in a factory explore run.
    pub state_id: Option<String>,
    /// Who it goes to.
    pub assignee_id: Option<String>,
    /// 0 (none) to 4 (low).
    pub priority: Option<u8>,
    /// The title, at most 255 characters.
    pub title: Option<String>,
    /// The issue's text, at most 32000 characters.
    pub description: Option<String>,
    /// The parent issue's id or key; empty detaches the issue from its parent.
    pub parent_id: Option<String>,
    /// The original issue id or key, only with a canceled or duplicate state.
    pub duplicate_of: Option<String>,
}

mod kaneo;
pub use kaneo::*;

/// Where an agent's memory belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MemoryScope {
    /// Everything said about this codebase.
    Repository,
    /// What is true of the user, or in every repository.
    All,
}

/// What a memory is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MemoryType {
    /// Who the user is.
    User,
    /// How the user wants work done.
    Feedback,
    /// Work and constraints the repository doesn't record.
    Project,
    /// Where something is kept.
    Reference,
}

/// `ensemblr_save_memory`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SaveMemory {
    /// `a-z`, `0-9`, `-` and `_`, at most 64.
    pub name: String,
    /// What it is about.
    #[serde(rename = "type")]
    pub kind: MemoryType,
    /// One line, at most 200 characters.
    pub description: String,
    /// The memory itself, at most 8 KB.
    pub text: String,
    /// `all` is for what is true of the user or in every repository;
    /// everything said about one codebase is `repository`.
    pub place: MemoryScope,
    /// The ids this text covers, from `recall_memory` or a refused save.
    pub replaces: Option<Vec<String>>,
}

/// `ensemblr_recall_memory`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RecallMemory {
    /// The names to read, at most 10.
    pub names: Option<Vec<String>>,
    /// Words every match has, in its name, description or text.
    pub query: Option<String>,
    /// How many memories: 1 to 20, 10 when left out.
    pub limit: Option<u32>,
}

/// `ensemblr_delete_memory`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DeleteMemory {
    /// The memory's id, from `recall_memory`.
    pub id: String,
    /// Where it lives: `all` is for what is true of the user or in every
    /// repository; everything said about one codebase is `repository`.
    pub place: MemoryScope,
}

/// `ensemblr_get_app_settings`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetAppSettings {}

/// `ensemblr_update_app_settings`: a patch of the editable sections.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UpdateAppSettings {
    /// `app.general`.
    pub general: Option<Map<String, Value>>,
    /// `app.models`.
    pub models: Option<Map<String, Value>>,
    /// `app.providers`.
    pub providers: Option<Map<String, Value>>,
    /// `app.git`.
    pub git: Option<Map<String, Value>>,
    /// `app.appearance`.
    pub appearance: Option<Map<String, Value>>,
    /// `app.concierge`: refused, since Ensemblr has no built-in Concierge
    /// any more; kept so a patch that names it is told so.
    pub concierge: Option<Map<String, Value>>,
    /// `app.experimental`.
    pub experimental: Option<Map<String, Value>>,
}

/// `checkPlanModeTool` (`/invoke` only), as Ensemblr 0.2 takes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CheckPlanModeTool {
    /// The tool, as the Harness names it.
    pub tool: String,
    /// A shell tool's command line.
    pub command: Option<String>,
}

/// `getLinkedIssue`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetLinkedIssue {}

/// The Workspace ops' arguments, a variant per op, each its op's struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    OpenTab(OpenTab),
    FocusTab(FocusTab),
    FocusDockTab(FocusDockTab),
    FocusPanel(FocusPanel),
    FocusWorkspace(FocusWorkspace),
    CreateWorkspace(CreateWorkspace),
    SetWorkspaceStatus(SetWorkspaceStatus),
    MergePullRequest(MergePullRequest),
    GetWorkspaceStatus(GetWorkspaceStatus),
    ListProjects(ListProjects),
    ListWorkspaces(ListWorkspaces),
    ListWorktrees(ListWorktrees),
    MergeWorktree(MergeWorktree),
    DiscardWorktree(DiscardWorktree),
    GetWorkspaceDiff(GetWorkspaceDiff),
    GetDiffComments(GetDiffComments),
    AddDiffComments(AddDiffComments),
    ResolveDiffComments(ResolveDiffComments),
    LinearListIssues(LinearListIssues),
    LinearGetIssue(LinearGetIssue),
    LinearGetMetadata(LinearGetMetadata),
    LinearCreateComment(LinearCreateComment),
    LinearCreateIssue(LinearCreateIssue),
    LinearUpdateIssue(LinearUpdateIssue),
    KaneoListIssues(KaneoListIssues),
    KaneoGetIssue(KaneoGetIssue),
    KaneoGetMetadata(KaneoGetMetadata),
    KaneoCreateComment(KaneoCreateComment),
    KaneoCreateIssue(KaneoCreateIssue),
    KaneoUpdateIssue(KaneoUpdateIssue),
    SaveMemory(SaveMemory),
    RecallMemory(RecallMemory),
    DeleteMemory(DeleteMemory),
    GetAppSettings(GetAppSettings),
    // Boxed: seven maps are 504 bytes once the workspace turns on
    // serde_json's `preserve_order`, and clippy's `large_enum_variant` fails.
    UpdateAppSettings(Box<UpdateAppSettings>),
    CheckPlanModeTool(CheckPlanModeTool),
    GetLinkedIssue(GetLinkedIssue),
}

/// Names a Workspace may not take: they say nothing about the work.
pub const PLACEHOLDER_NAMES: [&str; 12] = [
    "workspace",
    "task",
    "temp",
    "tmp",
    "test",
    "new",
    "untitled",
    "wip",
    "todo",
    "work",
    "scratch",
    "foo",
];

/// The most comments or comment ids one call takes.
pub const COMMENTS_MAX: usize = 50;
/// The longest review comment.
pub const COMMENT_BODY_MAX: usize = 4_000;
/// The longest Linear comment.
pub const LINEAR_COMMENT_MAX: usize = 8_000;
/// The longest Linear title.
pub const LINEAR_TITLE_MAX: usize = 255;
/// The longest Linear description.
pub const LINEAR_DESCRIPTION_MAX: usize = 32_000;
/// The most labels a new Linear issue takes.
pub const LINEAR_LABELS_MAX: usize = 10;
/// The lowest Linear priority (4, low); 0 is none.
pub const LINEAR_PRIORITY_MAX: u8 = 4;

impl Args {
    /// The rules the schema can't say: `open_tab`'s variant needs, exactly
    /// one terminal, the comments' and ids' counts, Linear's limits, a
    /// placeholder Workspace name, and a patch's refused
    /// keys.
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        match self {
            Self::OpenTab(args) => open_tab(args),
            Self::FocusDockTab(args) => one_terminal(args.terminal_id.as_deref(), args.kind),
            Self::CreateWorkspace(args) => workspace_name(&args.name).and(create_source(args)),
            Self::GetWorkspaceDiff(args) => diff(args),
            Self::GetDiffComments(args) => relative(args.file_path.as_deref()),
            Self::AddDiffComments(args) => new_comments(args),
            Self::ResolveDiffComments(args) => count("commentIds", args.comment_ids.len()),
            Self::KaneoCreateComment(args) => {
                text("commentBody", &args.body.comment_body, LINEAR_COMMENT_MAX)
            }
            Self::KaneoCreateIssue(args) => new_issue(&args.body),
            Self::KaneoUpdateIssue(args) => issue_change(&args.body),
            Self::LinearCreateComment(args) => {
                text("commentBody", &args.comment_body, LINEAR_COMMENT_MAX)
            }
            Self::LinearCreateIssue(args) => new_issue(args),
            Self::LinearUpdateIssue(args) => issue_change(args),
            Self::UpdateAppSettings(args) => app_settings(args),
            Self::RecallMemory(args) => recall(args),
            Self::CheckPlanModeTool(args) if args.tool.trim().is_empty() => {
                Err(invalid("Name the `tool` to check."))
            }
            _ => Ok(()),
        }
    }
}

fn diff(args: &GetWorkspaceDiff) -> Result<(), Envelope> {
    if args.file_path.is_some() && args.stat == Some(true) {
        return Err(invalid("Ask for `filePath` or `stat`, not both."));
    }
    relative(args.file_path.as_deref())
}

fn new_comments(args: &AddDiffComments) -> Result<(), Envelope> {
    count("comments", args.comments.len())?;
    args.comments.iter().try_for_each(|comment| {
        workspace_relative(&comment.file_path)?;
        text("body", &comment.body, COMMENT_BODY_MAX)
    })
}

fn new_issue(args: &LinearCreateIssue) -> Result<(), Envelope> {
    text("title", &args.title, LINEAR_TITLE_MAX)?;
    longest(
        "description",
        args.description.as_deref(),
        LINEAR_DESCRIPTION_MAX,
    )?;
    priority(args.priority)?;
    match &args.label_ids {
        Some(labels) if labels.len() > LINEAR_LABELS_MAX => Err(invalid(format!(
            "An issue takes at most {LINEAR_LABELS_MAX} labels."
        ))),
        _ => Ok(()),
    }
}

/// Refuses an issue update in `args` that changes nothing or passes a limit.
///
/// # Errors
/// Returns the invalid-arguments answer.
fn issue_change(args: &LinearUpdateIssue) -> Result<(), Envelope> {
    if let Some(original) = &args.duplicate_of {
        if args.state_id.is_none() {
            return Err(invalid("`duplicateOf` needs `stateId`."));
        }
        text("duplicateOf", original, LINEAR_TITLE_MAX)?;
    }
    let fields = [
        args.state_id.is_some(),
        args.assignee_id.is_some(),
        args.priority.is_some(),
        args.title.is_some(),
        args.description.is_some(),
        args.parent_id.is_some(),
    ];
    if !fields.contains(&true) {
        return Err(invalid(
            "Change at least one of `stateId`, `assigneeId`, `priority`, `title`, \
             `description` or `parentId`.",
        ));
    }
    if let Some(title) = &args.title {
        text("title", title, LINEAR_TITLE_MAX)?;
    }
    longest(
        "description",
        args.description.as_deref(),
        LINEAR_DESCRIPTION_MAX,
    )?;
    priority(args.priority)
}

fn open_tab(args: &OpenTab) -> Result<(), Envelope> {
    relative(args.file_path.as_deref())?;
    match args.variant {
        TabVariant::File | TabVariant::Diff if args.file_path.is_none() => Err(invalid(
            "A `file` or `diff` tab needs the `filePath` to open.",
        )),
        TabVariant::Comment
            if args
                .comment_body
                .as_deref()
                .is_none_or(|body| body.trim().is_empty()) =>
        {
            Err(invalid("A `comment` tab needs its `commentBody`."))
        }
        _ => Ok(()),
    }
}

/// Validates that `name` describes the Workspace and returns an argument
/// error for an empty name or placeholder.
fn workspace_name(name: &str) -> Result<(), Envelope> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || PLACEHOLDER_NAMES
            .iter()
            .any(|placeholder| trimmed.eq_ignore_ascii_case(placeholder))
    {
        return Err(invalid(format!(
            "`{trimmed}` doesn't say what the work is. Name the Workspace after the change it \
             makes, in plain words such as `Fix login redirect`. The branch is derived from \
             the name."
        )));
    }
    Ok(())
}

/// `source` goes alone, and what it names is not empty or zero.
fn create_source(args: &CreateWorkspace) -> Result<(), Envelope> {
    let Some(source) = &args.source else {
        return Ok(());
    };
    if args.base_branch.is_some() {
        return Err(invalid(
            "`source` and `baseBranch` are two ways to say where the branch starts. Pass one: \
             `source: {\"kind\": \"base\", \"base\": \"main\"}` names a base branch.",
        ));
    }
    let empty = match source {
        WorkspaceSource::Branch { branch } => branch.trim().is_empty().then_some("branch"),
        WorkspaceSource::LinearIssue { identifier } => {
            identifier.trim().is_empty().then_some("identifier")
        }
        WorkspaceSource::Base { base } => base
            .as_deref()
            .is_some_and(|base| base.trim().is_empty())
            .then_some("base"),
        WorkspaceSource::PullRequest { number } | WorkspaceSource::ForgeIssue { number } => {
            (*number == 0).then_some("number")
        }
    };
    empty.map_or(Ok(()), |field| {
        Err(invalid(format!(
            "`source.{field}` is empty or zero. Name it, or leave `source` out."
        )))
    })
}

fn relative(path: Option<&str>) -> Result<(), Envelope> {
    path.map_or(Ok(()), workspace_relative)
}

fn count(field: &str, count: usize) -> Result<(), Envelope> {
    if (1..=COMMENTS_MAX).contains(&count) {
        Ok(())
    } else {
        Err(invalid(format!(
            "`{field}` takes from 1 to {COMMENTS_MAX} entries; this has {count}."
        )))
    }
}

/// A recall takes at most 10 names and from 1 to 20 matches.
fn recall(args: &RecallMemory) -> Result<(), Envelope> {
    if args.names.as_ref().is_some_and(|names| names.len() > 10) {
        return Err(invalid("`names` takes at most 10 entries."));
    }
    if args.limit.is_some_and(|limit| !(1..=20).contains(&limit)) {
        return Err(invalid("`limit` takes from 1 to 20."));
    }
    Ok(())
}

/// `value` isn't empty and is at most `limit` characters.
fn text(field: &str, value: &str, limit: usize) -> Result<(), Envelope> {
    if value.trim().is_empty() {
        return Err(invalid(format!("`{field}` is empty.")));
    }
    longest(field, Some(value), limit)
}

fn longest(field: &str, value: Option<&str>, limit: usize) -> Result<(), Envelope> {
    match value.map(|value| value.chars().count()) {
        Some(length) if length > limit => Err(invalid(format!(
            "`{field}` is {length} characters; it takes at most {limit}."
        ))),
        _ => Ok(()),
    }
}

fn priority(priority: Option<u8>) -> Result<(), Envelope> {
    match priority {
        Some(priority) if priority > LINEAR_PRIORITY_MAX => {
            Err(invalid("`priority` is 0 (none) to 4 (low)."))
        }
        _ => Ok(()),
    }
}

/// A patch that changes something, and nothing agents may not change: the
/// read-only tool lists stay the user's, and the `concierge` section is
/// refused (phase 13).
fn app_settings(args: &UpdateAppSettings) -> Result<(), Envelope> {
    let sections = [
        &args.general,
        &args.models,
        &args.providers,
        &args.git,
        &args.appearance,
        &args.concierge,
        &args.experimental,
    ];
    if sections.iter().all(|section| section.is_none()) {
        return Err(invalid(
            "The patch changes nothing: name at least one section.",
        ));
    }
    if args.concierge.is_some() {
        return Err(invalid(
            "Ensemblr has no built-in Concierge any more (ADR 0112): the Concierge app's own \
             settings decide. Leave `concierge` out of the patch.",
        ));
    }
    let refused = args
        .providers
        .iter()
        .flat_map(Map::keys)
        .find(|key| key.ends_with("ReadOnlyTools"));
    match refused {
        Some(key) => Err(invalid(format!(
            "`providers.{key}` is the user's to change, not an agent's. Leave it out of the patch."
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::args::parse;
    use crate::envelope::Code;
    use crate::op::Op;

    fn refused(op: Op, args: serde_json::Value) -> bool {
        matches!(parse(op, args), Err(envelope) if envelope.code == Code::InvalidArgs)
    }

    #[test]
    fn open_tab_needs_what_its_variant_shows_inside_the_workspace() {
        assert!(refused(Op::OpenTab, json!({"variant": "file"})));
        assert!(refused(Op::OpenTab, json!({"variant": "comment"})));
        assert!(refused(
            Op::OpenTab,
            json!({"variant": "diff", "filePath": "../x"})
        ));
        assert!(refused(
            Op::OpenTab,
            json!({"variant": "file", "path": "/etc/passwd"})
        ));
        assert!(!refused(
            Op::OpenTab,
            json!({"variant": "diff", "file": "src/lib.rs"})
        ));
        assert!(!refused(
            Op::OpenTab,
            json!({"variant": "comment", "commentBody": "x"})
        ));
    }

    #[test]
    fn a_placeholder_workspace_name_is_refused() {
        for name in ["", "  ", "Task", "temp", "WORKSPACE"] {
            let args = json!({"projectId": "p", "name": name});
            assert!(refused(Op::CreateWorkspace, args), "{name}");
        }
        let args = json!({"projectId": "p", "name": "fix-login"});
        assert!(!refused(Op::CreateWorkspace, args));
    }

    #[test]
    fn a_create_workspace_source_goes_alone_and_names_something() {
        let named = json!({"name": "Fix login", "source": {"kind": "base"}});
        assert!(!refused(Op::CreateWorkspace, named));
        for source in [
            json!({"kind": "base", "base": "main"}),
            json!({"kind": "branch", "branch": "feature"}),
            json!({"kind": "pullRequest", "number": 12}),
            json!({"kind": "linearIssue", "identifier": "TSC-312"}),
            json!({"kind": "forgeIssue", "number": 7}),
        ] {
            let args = json!({"name": "Fix login", "source": source});
            assert!(!refused(Op::CreateWorkspace, args), "{source}");
        }
        let both = json!({"name": "Fix login", "baseBranch": "main", "source": {"kind": "base"}});
        assert!(
            refused(Op::CreateWorkspace, both),
            "source and baseBranch together"
        );
        for source in [
            json!({"kind": "branch", "branch": " "}),
            json!({"kind": "pullRequest", "number": 0}),
            json!({"kind": "linearIssue", "identifier": ""}),
            json!({"kind": "forgeIssue", "number": 0}),
        ] {
            let args = json!({"name": "Fix login", "source": source});
            assert!(refused(Op::CreateWorkspace, args), "{source}");
        }
        for source in [
            json!({"kind": "tarball"}),
            json!({"kind": "pullRequest", "number": 1, "x": 1}),
        ] {
            let args = json!({"name": "Fix login", "source": source});
            assert!(parse(Op::CreateWorkspace, args).is_err(), "{source}");
        }
    }

    #[test]
    fn the_concierge_section_is_refused() {
        let args = json!({"concierge": {"model": "x"}});
        assert!(refused(Op::UpdateAppSettings, args));
        let args = json!({"general": {"language": "en"}});
        assert!(!refused(Op::UpdateAppSettings, args));
    }

    #[test]
    fn comments_are_counted_and_their_bodies_bounded() {
        assert!(refused(Op::AddDiffComments, json!({"comments": []})));
        let long = "x".repeat(4_001);
        let one = json!({"comments": [{"filePath": "a.rs", "body": long}]});
        assert!(refused(Op::AddDiffComments, one));
        let ids: Vec<String> = (0..51).map(|n| n.to_string()).collect();
        assert!(refused(Op::ResolveDiffComments, json!({"commentIds": ids})));
        let fine = json!({"comments": [{"filePath": "a.rs", "lineNumber": null, "body": "b"}]});
        assert!(!refused(Op::AddDiffComments, fine));
    }

    #[test]
    fn a_duplicate_without_a_state_is_refused() {
        assert!(refused(
            Op::LinearUpdateIssue,
            json!({"issueId": "ENG-1", "duplicateOf": "ENG-2"})
        ));
        assert!(!refused(
            Op::LinearUpdateIssue,
            json!({"issueId": "ENG-1", "stateId": "canceled", "duplicateOf": "ENG-2"})
        ));
    }

    #[test]
    fn linear_limits_hold_and_an_update_changes_something() {
        let issue = |title: &str, priority: u8| json!({"teamId": "t", "title": title, "priority": priority});
        assert!(refused(Op::LinearCreateIssue, issue("", 1)));
        assert!(refused(Op::LinearCreateIssue, issue(&"x".repeat(256), 1)));
        assert!(refused(Op::LinearCreateIssue, issue("ok", 5)));
        assert!(!refused(Op::LinearCreateIssue, issue("ok", 4)));
        assert!(refused(Op::LinearUpdateIssue, json!({"issueId": "ENG-1"})));
        assert!(!refused(
            Op::LinearUpdateIssue,
            json!({"issueId": "ENG-1", "priority": 2})
        ));
        let body = "x".repeat(8_001);
        let comment = json!({"issueId": "ENG-1", "commentBody": body});
        assert!(refused(Op::LinearCreateComment, comment));
    }

    #[test]
    fn a_settings_patch_keeps_away_from_the_users_own_keys() {
        assert!(refused(Op::UpdateAppSettings, json!({})));
        assert!(refused(Op::UpdateAppSettings, json!({"computeQueue": {}})));
        assert!(refused(Op::UpdateAppSettings, json!({"agentControl": {}})));
        let trust = json!({"providers": {"claudeReadOnlyTools": ["mcp__x__y"]}});
        assert!(refused(Op::UpdateAppSettings, trust));
        assert!(!refused(
            Op::UpdateAppSettings,
            json!({"git": {"setUpstreamOnPush": false}})
        ));
    }

    #[test]
    fn a_dock_tab_is_named_exactly_one_way() {
        assert!(refused(Op::FocusDockTab, json!({})));
        assert!(refused(
            Op::FocusDockTab,
            json!({"terminalId": "t", "kind": "run"})
        ));
        assert!(!refused(Op::FocusDockTab, json!({"kind": "setup"})));
    }
}
