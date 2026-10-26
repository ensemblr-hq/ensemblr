//! The arguments of the Workspace ops (Builder B): tabs and focus, the
//! board, pull requests, the diff and its comments, Linear, the
//! Concierge's own ops and the `/invoke`-only gate and issue. Field names
//! and required flags are frozen by the conformance test; the doc comments
//! are what the model reads, and [`Args::check`]'s rules are B's.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::terminal::ScriptKind;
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
    /// The Project, from `list_projects`.
    pub project_id: String,
    /// The Workspace's name and branch: what the work is, never a
    /// placeholder such as `task`.
    pub name: String,
    /// The branch to start from; the Project's base when left out.
    pub base_branch: Option<String>,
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
    /// `squash` (the default), `merge` or `rebase`.
    pub method: Option<MergeMethod>,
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

/// `ensemblr_get_architecture_diagram`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetArchitectureDiagram {}

/// `ensemblr_update_architecture_diagram`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UpdateArchitectureDiagram {
    /// The whole diagram, as an object or its JSON text.
    pub diagram: Value,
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
    /// A state that isn't completed or canceled.
    pub state_id: Option<String>,
    /// Who it goes to.
    pub assignee_id: Option<String>,
    /// 0 (none) to 4 (low).
    pub priority: Option<u8>,
    /// The title, at most 255 characters.
    pub title: Option<String>,
    /// The issue's text, at most 32000 characters.
    pub description: Option<String>,
}

/// `ensemblr_recall_memory` (retired, ADR 0112).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RecallMemory {
    /// What to recall.
    pub query: String,
    /// How many memories.
    pub limit: Option<u32>,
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
    /// `app.concierge`.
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

/// `getLinkedIssue` (`/invoke` only).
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
    GetArchitectureDiagram(GetArchitectureDiagram),
    UpdateArchitectureDiagram(UpdateArchitectureDiagram),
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
    RecallMemory(RecallMemory),
    GetAppSettings(GetAppSettings),
    // Boxed: seven maps are 504 bytes once the workspace turns on
    // serde_json's `preserve_order`, and clippy's `large_enum_variant` fails.
    UpdateAppSettings(Box<UpdateAppSettings>),
    CheckPlanModeTool(CheckPlanModeTool),
    GetLinkedIssue(GetLinkedIssue),
}

impl Args {
    /// The rules the schema can't say (B completes them: `open_tab`'s
    /// variant needs, exactly one terminal, the comments' and ids' counts,
    /// Linear's limits, a placeholder Workspace name, a patch's refused
    /// keys).
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        match self {
            Self::GetWorkspaceDiff(args) => {
                if args.file_path.is_some() && args.stat == Some(true) {
                    return Err(invalid("Ask for `filePath` or `stat`, not both."));
                }
                args.file_path.as_deref().map_or(Ok(()), workspace_relative)
            }
            _ => Ok(()),
        }
    }
}
