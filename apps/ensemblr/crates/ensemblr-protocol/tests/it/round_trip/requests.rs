use ensemblr_core::automation::pickup::{PickupScope, PickupSettings};

use super::*;

tag_fn! {
    request_tag(request: Request) {
        Request::Status => "status",
        Request::Updates(_) => "updates",
        Request::Cutover(_) => "cutover",
        Request::Stop => "stop",
        Request::ListProjects => "list_projects",
        Request::AddProject { .. } => "add_project",
        Request::CloneProject { .. } => "clone_project",
        Request::CloneHostedProject { .. } => "clone_hosted_project",
        Request::RemoveProject { .. } => "remove_project",
        Request::ListBranches { .. } => "list_branches",
        Request::ListPullRequests { .. } => "list_pull_requests",
        Request::ListIssues { .. } => "list_issues",
        Request::ListWorkspaces { .. } => "list_workspaces",
        Request::CreateWorkspace(_) => "create_workspace",
        Request::RenameWorkspace { .. } => "rename_workspace",
        Request::ProposeName { .. } => "propose_name",
        Request::SetColumn { .. } => "set_column",
        Request::SetPinned { .. } => "set_pinned",
        Request::SetLocked { .. } => "set_locked",
        Request::DeleteUnlockedWorkspace { .. } => "delete_unlocked_workspace",
        Request::ArchiveWorkspace { .. } => "archive_workspace",
        Request::RestoreWorkspace { .. } => "restore_workspace",
        Request::ContinueWorkspace { .. } => "continue_workspace",
        Request::DeleteWorkspace { .. } => "delete_workspace",
        Request::DeleteUntouchedWorkspace { .. } => "delete_untouched_workspace",
        Request::WriteScripts { .. } => "write_scripts",
        Request::WriteInfisical { .. } => "write_infisical",
        Request::WritePickup { .. } => "write_pickup",
        Request::SetPersonalSetting { .. } => "set_personal_setting",
        Request::SubscribeWorkspaces => "subscribe_workspaces",
        Request::SubscribeWorkspace { .. } => "subscribe_workspace",
        Request::Unsubscribe { .. } => "unsubscribe",
        Request::Review(_) => "review",
        Request::StartSession(_) => "start_session",
        Request::SendMessage { .. } => "send_message",
        Request::RestartHarness { .. } => "restart_harness",
        Request::ContinueAtReset { .. } => "continue_at_reset",
        Request::InterruptSession { .. } => "interrupt_session",
        Request::StopBackground { .. } => "stop_background",
        Request::ReadBackgroundOutput { .. } => "read_background_output",
        Request::ChangeGoal { .. } => "change_goal",
        Request::CloseSession { .. } => "close_session",
        Request::ReopenSession { .. } => "reopen_session",
        Request::BranchSession { .. } => "branch_session",
        Request::SetSessionModel { .. } => "set_session_model",
        Request::SetSessionThinking { .. } => "set_session_thinking",
        Request::PromoteSession { .. } => "promote_session",
        Request::RenameSession { .. } => "rename_session",
        Request::MarkRead { .. } => "mark_read",
        Request::AnswerApproval { .. } => "answer_approval",
        Request::AnswerQuestion { .. } => "answer_question",
        Request::EditQueue { .. } => "edit_queue",
        Request::ResumeQueue { .. } => "resume_queue",
        Request::SendQueued { .. } => "send_queued",
        Request::ReadTimeline { .. } => "read_timeline",
        Request::ReadPrompts { .. } => "read_prompts",
        Request::ListHarnesses => "list_harnesses",
        Request::ProbeHarnesses => "probe_harnesses",
        Request::ListModels => "list_models",
        Request::SetPermissionMode { .. } => "set_permission_mode",
        Request::SetBranchName { .. } => "set_branch_name",
        Request::Metrics => "metrics",
        Request::Terminal(_) => "terminal",
        Request::SubscribeSession { .. } => "subscribe_session",
        Request::Settings(_) => "settings",
        Request::ChatTab(_) => "chat_tab",
        Request::Agent(_) => "agent",
        Request::Control(_) => "control",
        Request::Integrations(_) => "integrations",
        Request::Media(_) => "media",
        Request::Dictation(_) => "dictation",
        Request::SetBase { .. } => "set_base",
        Request::CutWorktree { .. } => "cut_worktree",
        Request::MergeWorktree { .. } => "merge_worktree",
        Request::DiscardWorktree { .. } => "discard_worktree",
        Request::Blob(_) => "blob",
        Request::Upload(_) => "upload",
        Request::Move(_) => "move",
        Request::Fleet(_) => "fleet",
        Request::Automation(_) => "automation",
        Request::ListFolder { .. } => "list_folder",
        Request::LogTail { .. } => "log_tail",
    }
}
/// A `write_pickup` whose two values differ.
fn write_pickup() -> Request {
    Request::WritePickup {
        workspace: workspace(),
        was: PickupSettings::default(),
        next: PickupSettings {
            scope: PickupScope {
                linear_teams: vec!["WEB".to_owned()],
                ..PickupScope::default()
            },
            ..PickupSettings::default()
        },
    }
}

/// Each request variant, including a cutover claim, round-trips on the wire.
#[test]
fn every_request_reads_back_as_it_was_written() {
    let new = |source| {
        Request::CreateWorkspace(NewWorkspace {
            id: None,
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
            Request::Updates(ensemblr_protocol::UpdateRequest::Watch { after: None }),
            Request::Cutover(CutoverRequest::Claim),
            Request::Stop,
            Request::ListProjects,
            Request::RemoveProject { project: project() },
            Request::ListBranches { project: project() },
            Request::ListWorkspaces {
                project: Some(project()),
                archived: true,
            },
            new(SourceRequest::PullRequest {
                number: 7,
                accepted: None,
            }),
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
                before: Some(workspace()),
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
            write_pickup(),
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
            Request::Review(ReviewRequest::AppFocused { workspace: None }),
            Request::StartSession(new_session(Some(ThinkingLevel::Low))),
            Request::SendMessage {
                prompt_id: None,
                session: session(),
                message: message(),
                how: SendHow::Steer,
            },
            Request::InterruptSession { session: session() },
            Request::Metrics,
            Request::SubscribeSession { session: session() },
        ],
        "type",
        request_tag,
    );
}

/// The requests that add or clone a project round-trip on the wire.
#[test]
fn every_add_and_clone_request_reads_back_as_it_was_written() {
    check_all(
        &[
            Request::AddProject { path: path() },
            Request::CloneProject {
                repository: "ensemblr-hq/ensemblr".to_owned(),
                destination: Some(path()),
            },
            Request::CloneHostedProject {
                host: "gitlab.corp".to_owned(),
                repository: "team/sub/repo".to_owned(),
                destination: None,
            },
        ],
        "type",
        request_tag,
    );
}

#[test]
fn a_pull_request_list_reads_back_with_its_states_and_search_and_without_them() {
    for (every_state, search) in [(true, "247"), (false, "")] {
        round_trip(
            &Request::ListPullRequests {
                project: project(),
                every_state,
                search: search.to_owned(),
            },
            "type",
            "list_pull_requests",
        );
    }
}

#[test]
fn an_issue_list_reads_back_with_its_search_and_without_one() {
    for search in ["slow search", ""] {
        round_trip(
            &Request::ListIssues {
                project: project(),
                search: search.to_owned(),
            },
            "type",
            "list_issues",
        );
    }
}

#[test]
fn every_phase_6_request_reads_back_as_it_was_written() {
    check_all(
        &[
            Request::CloseSession { session: session() },
            Request::ReopenSession { session: session() },
            Request::BranchSession {
                session: session(),
                at: TimelineSeq(4),
                id: Some(session()),
            },
            Request::SetSessionModel {
                session: session(),
                model: None,
            },
            Request::SetSessionThinking {
                session: session(),
                thinking: Some(ThinkingLevel::Max),
            },
            Request::PromoteSession { session: session() },
            Request::RenameSession {
                session: session(),
                name: "Parser".to_owned(),
            },
            Request::MarkRead { session: session() },
            Request::AnswerApproval {
                session: session(),
                request: "perm-1".to_owned(),
                answer: ApprovalAnswer::AllowForSession,
            },
            Request::AnswerQuestion {
                session: session(),
                request: "perm-2".to_owned(),
                answer: QuestionAnswer::Replies {
                    replies: vec![QuestionReply {
                        picked: vec!["parser".to_owned()],
                        ..QuestionReply::default()
                    }],
                },
            },
            Request::EditQueue {
                session: session(),
                queue: vec![message(), Message::text("and the docs")],
                prompt_ids: vec![
                    Some("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap()),
                    None,
                ],
                base: Some(vec![
                    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap(),
                ]),
            },
            Request::ResumeQueue { session: session() },
            Request::SendQueued {
                session: session(),
                prompt_id: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap(),
            },
            Request::ReadTimeline {
                session: session(),
                before: Some(TimelineSeq(101)),
                after: None,
                limit: 100,
            },
            Request::ReadPrompts { session: session() },
            Request::ListHarnesses,
            Request::ProbeHarnesses,
            Request::ListModels,
            Request::SetPermissionMode {
                workspace: workspace(),
                mode: Some(PermissionMode::ReadOnly),
            },
            Request::SetBranchName {
                workspace: workspace(),
                name: "me/parser".to_owned(),
            },
            Request::SetBase {
                workspace: workspace(),
                base: "origin/develop".to_owned(),
            },
            Request::CutWorktree {
                workspace: workspace(),
                name: "Parser".to_owned(),
            },
            Request::MergeWorktree {
                workspace: workspace(),
                worktree: worktree(),
            },
            Request::DiscardWorktree {
                workspace: workspace(),
                worktree: worktree(),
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
        SourceRequest::PullRequest {
            number: 7,
            accepted: None,
        },
        SourceRequest::PullRequest {
            number: 8,
            accepted: Some(CommitId::from_bytes([0xf1; 20])),
        },
        SourceRequest::Issue {
            repo: Some("octocat/demo".to_owned()),
            number: 12,
        },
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

#[test]
fn a_send_reads_back_with_its_prompt_id_and_without_one_as_before() {
    let request = Request::SendMessage {
        prompt_id: None,
        session: session(),
        message: message(),
        how: SendHow::Auto,
    };
    let written = serde_json::to_value(&request).unwrap();
    assert!(written.get("prompt_id").is_none(), "{written}");
    let read: Request = serde_json::from_value(written).unwrap();
    assert_eq!(read, request);
    let named = Request::SendMessage {
        prompt_id: Some("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d77".parse().unwrap()),
        session: session(),
        message: message(),
        how: SendHow::Auto,
    };
    let written = serde_json::to_value(&named).unwrap();
    assert_eq!(written["prompt_id"], "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d77");
    let read: Request = serde_json::from_value(written).unwrap();
    assert_eq!(read, named);
}

#[test]
fn a_pull_request_list_from_an_older_client_asks_for_every_open_one() {
    let older = serde_json::json!({"type": "list_pull_requests", "project": project()});

    let read: Request = serde_json::from_value(older).unwrap();

    assert_eq!(
        read,
        Request::ListPullRequests {
            project: project(),
            every_state: false,
            search: String::new(),
        }
    );
}

#[test]
fn a_queue_edit_from_an_older_client_reads_without_a_base() {
    let older = serde_json::json!({
        "type": "edit_queue",
        "session": session(),
        "queue": [message()],
    });

    let read: Request = serde_json::from_value(older).unwrap();

    assert!(matches!(read, Request::EditQueue { base: None, .. }));
}

#[test]
fn a_branch_request_without_an_id_lets_the_daemon_pick_one() {
    let written = serde_json::to_value(Request::BranchSession {
        session: session(),
        at: TimelineSeq(4),
        id: None,
    })
    .unwrap();
    let mut older = written.clone();
    let stripped = strip_id(&mut older);
    assert!(stripped, "the request names its id: {written}");
    let read: Request = serde_json::from_value(older).unwrap();
    assert_eq!(
        read,
        Request::BranchSession {
            session: session(),
            at: TimelineSeq(4),
            id: None,
        }
    );
}

/// Takes the `id` field out of a request's JSON, wherever its tagging put
/// the fields; whether there was one.
fn strip_id(value: &mut serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("id").is_some() || map.values_mut().any(strip_id)
        }
        _ => false,
    }
}

#[test]
fn an_untouched_delete_round_trips_separately_from_an_unconditional_delete() {
    round_trip(
        &Request::DeleteUntouchedWorkspace {
            workspace: workspace(),
        },
        "type",
        "delete_untouched_workspace",
    );
}

/// Checks the wire tags and fields for setting a lock and deleting a bulk selection.
#[test]
fn archive_lock_requests_round_trip() {
    check_all(
        &[
            Request::SetLocked {
                workspace: workspace(),
                locked: true,
            },
            Request::DeleteUnlockedWorkspace {
                workspace: workspace(),
            },
        ],
        "type",
        request_tag,
    );
}

#[test]
fn harness_recovery_requests_round_trip() {
    let restart = Request::RestartHarness { session: session() };
    round_trip(&restart, "type", request_tag(&restart));
    for on in [false, true] {
        let request = Request::ContinueAtReset {
            session: session(),
            on,
        };
        round_trip(&request, "type", request_tag(&request));
    }
}
