//! Every `Request`, `Response`, `Update`, `Failure` and `Notice` variant
//! reads back as it was written, under the tag its name gives it.
//!
//! The `tag` functions match without a wildcard, so a new variant doesn't
//! compile until it has an arm here; give it a sample in the list beside it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::paths::Places;
use ensemblr_core::settings::{Infisical, RepoSettings, Scripts};
use ensemblr_core::{
    BaseBranch, BoardColumn, BranchName, Diagnostic, DiagnosticCode, Holder, Lifecycle,
    NameProblem, NameState, Ownership, ProjectId, ProjectName, Severity, Source, WorkspaceId,
    WorkspaceName,
};
use ensemblr_protocol::{
    Capture, ChangeTotals, ClientFrame, DaemonStatus, Failure, FileChange, FileStatus, GhCommand,
    GitCommand, KeptBecause, LineCounts, NewWorkspace, Notice, Outcome, ProjectInfo, RefreshSkip,
    Request, RequestId, Response, ServerFrame, SetupState, SourceRequest, Update, WatchState,
    WorkState, WorkspaceDetail, WorkspaceSummary,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

fn project() -> ProjectId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap()
}

fn workspace() -> WorkspaceId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap()
}

fn branch() -> BranchName {
    BranchName::new("me/bach").unwrap()
}

fn path() -> PathBuf {
    PathBuf::from("/tmp/root/repos/concierge")
}

fn project_info() -> ProjectInfo {
    ProjectInfo {
        id: project(),
        name: ProjectName::new("concierge").unwrap(),
        remote: Some("psoldunov/concierge".to_owned()),
        path: path(),
        cloned: false,
    }
}

fn summary() -> WorkspaceSummary {
    WorkspaceSummary {
        id: workspace(),
        project: project(),
        name: WorkspaceName::new("bach").unwrap(),
        naming: NameState {
            placeholder: true,
            provisional: false,
            named: false,
        },
        branch: branch(),
        ownership: Ownership::Cut,
        base: Some(BaseBranch::new("main").unwrap()),
        column: BoardColumn::InProgress,
        pinned: false,
        lifecycle: Lifecycle::Live,
        state: WorkState::Ready,
        setup: SetupState::Failed { status: Some(1) },
        changes: Some(ChangeTotals {
            files: 2,
            added: 10,
            removed: 3,
            ahead: 1,
            behind: 0,
        }),
    }
}

fn detail() -> WorkspaceDetail {
    WorkspaceDetail {
        summary: summary(),
        path: PathBuf::from("/tmp/root/workspaces/concierge/bach"),
        port: 41_234,
        source: Source::Branch {
            name: branch(),
            duplicate: true,
        },
        setup_log: PathBuf::from("/tmp/data/logs/setup/x.log"),
        settings: RepoSettings::default(),
        settings_diagnostics: vec![Diagnostic {
            severity: Severity::Warning,
            path: "$.scripts.run.dev.icon".to_owned(),
            code: DiagnosticCode::UnknownKey,
        }],
        files: vec![
            FileChange {
                path: "src/main.rs".to_owned(),
                status: FileStatus::Renamed {
                    from: "src/old.rs".to_owned(),
                },
                lines: Some(LineCounts {
                    added: 4,
                    removed: 1,
                }),
            },
            FileChange {
                path: "logo.png".to_owned(),
                status: FileStatus::Untracked,
                lines: None,
            },
        ],
        watch: WatchState::Degraded {
            reason: ensemblr_protocol::WatchProblem::WatchLimit,
        },
    }
}

/// Writes `value`, checks its `field` is `tag`, and reads it back.
fn round_trip<T>(value: &T, field: &str, tag: &str)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(json[field], tag, "{json}");
    let read: T = serde_json::from_value(json).unwrap();
    assert_eq!(&read, value);
}

/// Checks every sample, and that no two share a tag.
fn check_all<T>(samples: &[T], field: &str, tag: fn(&T) -> &'static str)
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    let mut tags = BTreeSet::new();
    for sample in samples {
        round_trip(sample, field, tag(sample));
        assert!(tags.insert(tag(sample)), "two samples of {}", tag(sample));
    }
}

const fn request_tag(request: &Request) -> &'static str {
    match request {
        Request::Status => "status",
        Request::Stop => "stop",
        Request::ListProjects => "list_projects",
        Request::AddProject { .. } => "add_project",
        Request::CloneProject { .. } => "clone_project",
        Request::RemoveProject { .. } => "remove_project",
        Request::ListWorkspaces { .. } => "list_workspaces",
        Request::CreateWorkspace(_) => "create_workspace",
        Request::RenameWorkspace { .. } => "rename_workspace",
        Request::ProposeName { .. } => "propose_name",
        Request::SetColumn { .. } => "set_column",
        Request::SetPinned { .. } => "set_pinned",
        Request::ArchiveWorkspace { .. } => "archive_workspace",
        Request::RestoreWorkspace { .. } => "restore_workspace",
        Request::DeleteWorkspace { .. } => "delete_workspace",
        Request::WriteScripts { .. } => "write_scripts",
        Request::WriteInfisical { .. } => "write_infisical",
        Request::SetPersonalSetting { .. } => "set_personal_setting",
        Request::SubscribeWorkspaces => "subscribe_workspaces",
        Request::SubscribeWorkspace { .. } => "subscribe_workspace",
        Request::Unsubscribe { .. } => "unsubscribe",
    }
}

#[test]
fn every_request_reads_back_as_it_was_written() {
    let new = |source| {
        Request::CreateWorkspace(NewWorkspace {
            project: project(),
            source,
            base: Some("develop".to_owned()),
            name: Some("Bach".to_owned()),
            prompt: Some("fix the thing".to_owned()),
        })
    };
    check_all(
        &[
            Request::Status,
            Request::Stop,
            Request::ListProjects,
            Request::AddProject { path: path() },
            Request::CloneProject {
                repository: "psoldunov/concierge".to_owned(),
            },
            Request::RemoveProject { project: project() },
            Request::ListWorkspaces {
                project: Some(project()),
                archived: true,
            },
            new(SourceRequest::PullRequest { number: 7 }),
            Request::RenameWorkspace {
                workspace: workspace(),
                name: Some("Brahms".to_owned()),
                branch: None,
            },
            Request::ProposeName {
                workspace: workspace(),
                prompt: "make it fast".to_owned(),
            },
            Request::SetColumn {
                workspace: workspace(),
                column: BoardColumn::InReview,
            },
            Request::SetPinned {
                workspace: workspace(),
                pinned: true,
            },
            Request::ArchiveWorkspace {
                workspace: workspace(),
            },
            Request::RestoreWorkspace {
                workspace: workspace(),
            },
            Request::DeleteWorkspace {
                workspace: workspace(),
            },
            Request::WriteScripts {
                workspace: workspace(),
                scripts: Scripts {
                    setup: Some("just setup".to_owned()),
                    ..Scripts::default()
                },
            },
            Request::WriteInfisical {
                workspace: workspace(),
                infisical: Some(Infisical {
                    project_id: "p".to_owned(),
                    environment: "dev".to_owned(),
                    path: None,
                    recursive: Some(true),
                    site_url: None,
                    project_name: None,
                }),
            },
            Request::SetPersonalSetting {
                project: project(),
                setting: PersonalSetting::BranchPrefix(Some("me/".to_owned())),
            },
            Request::SubscribeWorkspaces,
            Request::SubscribeWorkspace {
                workspace: workspace(),
            },
            Request::Unsubscribe {
                subscription: RequestId(3),
            },
        ],
        "type",
        request_tag,
    );
}

#[test]
fn every_source_of_a_new_workspace_reads_back() {
    for source in [
        SourceRequest::DefaultBranch,
        SourceRequest::Branch {
            name: "feature".to_owned(),
            duplicate: false,
        },
        SourceRequest::PullRequest { number: 7 },
        SourceRequest::Issue { number: 12 },
        SourceRequest::IssueLink {
            title: "Crash".to_owned(),
            url: "https://linear.app/x".to_owned(),
        },
    ] {
        let json = serde_json::to_value(&source).unwrap();
        assert_eq!(
            serde_json::from_value::<SourceRequest>(json).unwrap(),
            source
        );
    }
}

const fn response_tag(response: &Response) -> &'static str {
    match response {
        Response::Done => "done",
        Response::Status { .. } => "status",
        Response::Projects { .. } => "projects",
        Response::Project { .. } => "project",
        Response::Workspaces { .. } => "workspaces",
        Response::Workspace { .. } => "workspace",
        Response::Archived { .. } => "archived",
        Response::WorkspacesSubscribed { .. } => "workspaces_subscribed",
        Response::WorkspaceSubscribed { .. } => "workspace_subscribed",
    }
}

#[test]
fn every_response_reads_back_as_it_was_written() {
    check_all(
        &[
            Response::Done,
            Response::Status {
                status: DaemonStatus {
                    version: "0.1.0".to_owned(),
                    pid: 42,
                    places: Places::under(Path::new("/tmp/next")),
                },
            },
            Response::Projects {
                projects: vec![project_info()],
            },
            Response::Project {
                project: project_info(),
            },
            Response::Workspaces {
                workspaces: vec![summary()],
            },
            Response::Workspace {
                summary: summary(),
                notices: vec![Notice::SetupSkipped],
            },
            Response::Archived {
                summary: summary(),
                bytes_reclaimed: 1_200_000_000,
                notices: vec![Notice::BranchKept {
                    reason: KeptBecause::Adopted,
                }],
            },
            Response::WorkspacesSubscribed {
                projects: vec![project_info()],
                workspaces: vec![summary()],
            },
            Response::WorkspaceSubscribed {
                detail: Box::new(detail()),
            },
        ],
        "type",
        response_tag,
    );
}

const fn update_tag(update: &Update) -> &'static str {
    match update {
        Update::ProjectChanged { .. } => "project_changed",
        Update::ProjectRemoved { .. } => "project_removed",
        Update::WorkspaceChanged { .. } => "workspace_changed",
        Update::WorkspaceRemoved { .. } => "workspace_removed",
        Update::Detail { .. } => "detail",
    }
}

#[test]
fn every_update_reads_back_as_it_was_written() {
    check_all(
        &[
            Update::ProjectChanged {
                project: project_info(),
            },
            Update::ProjectRemoved { project: project() },
            Update::WorkspaceChanged { summary: summary() },
            Update::WorkspaceRemoved {
                workspace: workspace(),
            },
            Update::Detail {
                detail: Box::new(detail()),
            },
        ],
        "type",
        update_tag,
    );
}

const fn failure_tag(failure: &Failure) -> &'static str {
    match failure {
        Failure::InvalidRequest { .. } => "invalid_request",
        Failure::Unsupported => "unsupported",
        Failure::Internal => "internal",
        Failure::UnknownProject { .. } => "unknown_project",
        Failure::UnknownWorkspace { .. } => "unknown_workspace",
        Failure::UnknownSubscription => "unknown_subscription",
        Failure::WorkspaceBusy { .. } => "workspace_busy",
        Failure::NotARepository { .. } => "not_a_repository",
        Failure::NotRepositoryRoot { .. } => "not_repository_root",
        Failure::ProjectHasWorkspaces { .. } => "project_has_workspaces",
        Failure::CloneDestinationExists { .. } => "clone_destination_exists",
        Failure::GhUnavailable => "gh_unavailable",
        Failure::GhFailed { .. } => "gh_failed",
        Failure::GitFailed { .. } => "git_failed",
        Failure::BranchNotFound { .. } => "branch_not_found",
        Failure::BranchCheckedOut { .. } => "branch_checked_out",
        Failure::BranchExists { .. } => "branch_exists",
        Failure::BranchPinned { .. } => "branch_pinned",
        Failure::InvalidBranchName { .. } => "invalid_branch_name",
        Failure::InvalidName { .. } => "invalid_name",
        Failure::BaseBranchMissing => "base_branch_missing",
        Failure::PullRequestNotFound { .. } => "pull_request_not_found",
        Failure::PullRequestFromFork { .. } => "pull_request_from_fork",
        Failure::IssueNotFound { .. } => "issue_not_found",
        Failure::DestinationExists { .. } => "destination_exists",
        Failure::AlreadyArchived => "already_archived",
        Failure::NotArchived => "not_archived",
        Failure::CaptureFailed { .. } => "capture_failed",
        Failure::NoLiveWorkspace => "no_live_workspace",
        Failure::SettingsUnparseable { .. } => "settings_unparseable",
        Failure::ForbiddenPlace { .. } => "forbidden_place",
    }
}

#[test]
fn every_failure_reads_back_as_it_was_written() {
    check_all(
        &[
            Failure::InvalidRequest {
                field: "name".to_owned(),
            },
            Failure::Unsupported,
            Failure::Internal,
            Failure::UnknownProject { project: project() },
            Failure::UnknownWorkspace {
                workspace: workspace(),
            },
            Failure::UnknownSubscription,
            Failure::WorkspaceBusy {
                workspace: workspace(),
            },
            Failure::NotARepository { path: path() },
            Failure::NotRepositoryRoot {
                path: path().join("src"),
                root: path(),
            },
            Failure::ProjectHasWorkspaces { count: 2 },
            Failure::CloneDestinationExists { path: path() },
            Failure::GhUnavailable,
            Failure::GhFailed {
                command: GhCommand::PrView,
                status: Some(1),
            },
            Failure::GitFailed {
                command: GitCommand::WorktreeAdd,
                status: None,
            },
            Failure::BranchNotFound { branch: branch() },
            Failure::BranchCheckedOut {
                branch: branch(),
                holder: Holder::Workspace {
                    workspace: workspace(),
                },
            },
            Failure::BranchExists { branch: branch() },
            Failure::BranchPinned { branch: branch() },
            Failure::InvalidBranchName {
                branch: "a..b".to_owned(),
            },
            Failure::InvalidName {
                problem: NameProblem::LeadingDot,
            },
            Failure::BaseBranchMissing,
            Failure::PullRequestNotFound { number: 7 },
            Failure::PullRequestFromFork { number: 8 },
            Failure::IssueNotFound { number: 9 },
            Failure::DestinationExists { path: path() },
            Failure::AlreadyArchived,
            Failure::NotArchived,
            Failure::CaptureFailed {
                what: Capture::Snapshot,
            },
            Failure::NoLiveWorkspace,
            Failure::SettingsUnparseable { path: path() },
            Failure::ForbiddenPlace { path: path() },
        ],
        "code",
        failure_tag,
    );
}

const fn notice_tag(notice: &Notice) -> &'static str {
    match notice {
        Notice::BaseRefreshSkipped { .. } => "base_refresh_skipped",
        Notice::ForkedFromLocalBase => "forked_from_local_base",
        Notice::NoBaseBranch => "no_base_branch",
        Notice::BranchKept { .. } => "branch_kept",
        Notice::SetupSkipped => "setup_skipped",
        Notice::ArchiveScriptFailed { .. } => "archive_script_failed",
        Notice::ArchivedChangesNotApplied => "archived_changes_not_applied",
        Notice::NameKept => "name_kept",
    }
}

#[test]
fn every_notice_reads_back_as_it_was_written() {
    check_all(
        &[
            Notice::BaseRefreshSkipped {
                reason: RefreshSkip::Offline,
            },
            Notice::ForkedFromLocalBase,
            Notice::NoBaseBranch,
            Notice::BranchKept {
                reason: KeptBecause::Adopted,
            },
            Notice::SetupSkipped,
            Notice::ArchiveScriptFailed { status: Some(2) },
            Notice::ArchivedChangesNotApplied,
            Notice::NameKept,
        ],
        "code",
        notice_tag,
    );
}

#[test]
fn frames_carry_their_id_and_their_outcome() {
    let request = ClientFrame {
        id: RequestId(9),
        request: Request::Status,
    };
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        serde_json::json!({"id": 9, "request": {"type": "status"}})
    );
    round_trip(
        &ServerFrame::Response {
            id: RequestId(9),
            outcome: Outcome::Err(Failure::Unsupported),
        },
        "frame",
        "response",
    );
    round_trip(
        &ServerFrame::Response {
            id: RequestId(10),
            outcome: Outcome::Ok(Response::Done),
        },
        "frame",
        "response",
    );
    round_trip(
        &ServerFrame::Update {
            subscription: RequestId(9),
            update: Update::WorkspaceRemoved {
                workspace: workspace(),
            },
        },
        "frame",
        "update",
    );
}
