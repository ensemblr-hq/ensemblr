use super::replies::failure_tag;
use super::*;

/// The wire tag of `notice`, written by hand so a new variant fails to compile
/// here. Phase 15's own tags are checked by `settings_round_trip.rs`. Returns
/// the tag.
const fn notice_tag(notice: &Notice) -> &'static str {
    match notice {
        Notice::BaseRefreshSkipped { .. } => "base_refresh_skipped",
        Notice::ForkedFromLocalBase => "forked_from_local_base",
        Notice::NoBaseBranch => "no_base_branch",
        Notice::BranchKept { .. } => "branch_kept",
        Notice::ArchiveScriptFailed { .. } => "archive_script_failed",
        Notice::ArchivedChangesNotApplied => "archived_changes_not_applied",
        Notice::NameKept => "name_kept",
        Notice::ForkedFromHead { .. } => "forked_from_head",
        Notice::Settings(_) => "settings",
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
            Notice::ArchiveScriptFailed { status: Some(2) },
            Notice::ArchivedChangesNotApplied,
            Notice::NameKept,
            Notice::ForkedFromHead {
                reason: ForkedBecause::ReplayConflicted,
            },
        ],
        "code",
        notice_tag,
    );
}

const fn session_change_tag(change: &SessionChange) -> &'static str {
    match change {
        SessionChange::Begin { .. } => "begin",
        SessionChange::Append { .. } => "append",
        SessionChange::Entry { .. } => "entry",
        SessionChange::Summary { .. } => "summary",
        SessionChange::Detail { .. } => "detail",
        SessionChange::Activity(_) => "activity",
    }
}

#[test]
fn every_session_change_reads_back_as_it_was_written() {
    check_all(
        &[
            SessionChange::Begin {
                block: 4,
                kind: LiveKind::Thinking,
            },
            SessionChange::Append {
                block: 4,
                text: "the parser [[t:12]]".to_owned(),
            },
            SessionChange::Entry {
                entry: entry(
                    5,
                    EntryKind::TaskList {
                        items: vec![TaskItem {
                            content: "Write the parser".to_owned(),
                            status: TaskStatus::InProgress,
                            active_form: "Writing the parser".to_owned(),
                        }],
                    },
                ),
                completes: Some(4),
            },
            SessionChange::Summary {
                summary: session_summary(SessionState::Failed {
                    failure: TurnFailure::RateLimit { resets_at: None },
                }),
            },
            SessionChange::Detail {
                detail: Box::new(session_detail()),
            },
        ],
        "type",
        session_change_tag,
    );
}

#[test]
fn every_entry_kind_reads_back_as_it_was_written() {
    let kinds = [
        EntryKind::UserPrompt {
            text: message().text,
            steered: true,
            tokens: message().tokens,
            tray: message().tray,
            linked: vec![PathBuf::from("/home/user/code/sibling")],
            checkpoint: Some("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d72".parse().unwrap()),
            prompt_id: None,
            continued_by: None,
        },
        EntryKind::Text {
            text: "Done.".to_owned(),
            incomplete: true,
        },
        EntryKind::Thinking {
            text: "Hmm.".to_owned(),
            incomplete: false,
        },
        EntryKind::ToolCall {
            call: "call-1".to_owned(),
            tool: "Read".to_owned(),
            input: serde_json::json!({"file_path": "src/lib.rs"}),
        },
        EntryKind::ToolResult {
            call: "call-1".to_owned(),
            output: "pub fn parse() {}".to_owned(),
            is_error: false,
            truncated: true,
        },
        EntryKind::SubagentStarted {
            call: "call-3".to_owned(),
            description: "Find the callers".to_owned(),
        },
        EntryKind::SubagentEnded {
            call: "call-3".to_owned(),
            outcome: SubagentOutcome::Completed,
            summary: "One caller.".to_owned(),
        },
        EntryKind::TaskList { items: vec![] },
        EntryKind::ApprovalRequested {
            request: "perm-1".to_owned(),
            tool: "Bash".to_owned(),
            input: serde_json::json!({"command": "cargo clean"}),
            reason: AskReason::ApprovalRequired,
        },
        EntryKind::ApprovalWithdrawn {
            request: "perm-1".to_owned(),
        },
        EntryKind::ApprovalAnswered {
            request: "perm-1".to_owned(),
            answer: ApprovalAnswer::Deny,
        },
        EntryKind::ToolRefused {
            request: "perm-3".to_owned(),
            tool: "Write".to_owned(),
            reason: RefuseReason::ReadOnly,
        },
        EntryKind::QuestionAsked {
            request: "perm-2".to_owned(),
            questions: vec![question()],
        },
        EntryKind::QuestionAnswered {
            request: "perm-2".to_owned(),
            answers: vec![Some("parser".to_owned())],
            declined: false,
        },
        EntryKind::Plan {
            title: "Parser".to_owned(),
            path: ".context/plans/20261025-1400-parser.md".to_owned(),
            revision: 2,
            markdown: "# Parser\n".to_owned(),
        },
        EntryKind::PlanDecided {
            decision: PlanDecision::HandedOff { to: session() },
        },
        EntryKind::Notice {
            notice: SessionNotice::SteerQueued,
            detail: None,
        },
        EntryKind::Failure {
            failure: TurnFailure::Interrupted,
            detail: None,
        },
    ];
    check_all(&kinds, "type", EntryKind::code);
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

/// Phase 8 made the first prompt and a sent message a `Message`, which a
/// client on the old version never sends (the handshake refuses it); what
/// is left out of the new shapes still reads with its default.
#[test]
fn what_phase_8_added_defaults_when_left_out() {
    let start: Request = serde_json::from_value(serde_json::json!({
        "type": "start_session", "workspace": workspace(), "model": "fake/mix-a",
        "prompt": {"text": "go"},
    }))
    .unwrap();
    let send: Request = serde_json::from_value(serde_json::json!({
        "type": "send_message", "session": session(), "message": {"text": "continue"},
    }))
    .unwrap();
    let read: Request = serde_json::from_value(serde_json::json!({
        "type": "read_timeline", "session": session(), "before": null, "limit": 100,
    }))
    .unwrap();
    let column: Request = serde_json::from_value(serde_json::json!({
        "type": "set_column", "workspace": workspace(), "column": "done",
    }))
    .unwrap();
    let page: TimelinePage =
        serde_json::from_value(serde_json::json!({"entries": [], "more": true})).unwrap();
    let prompt: TimelineEntry = serde_json::from_value(serde_json::json!({
        "seq": 1, "turn": 1, "at": 0, "parent_call": null,
        "kind": {"type": "user_prompt", "text": "go"},
    }))
    .unwrap();

    assert_eq!(start, Request::StartSession(new_session(None)));
    assert_eq!(
        send,
        Request::SendMessage {
            prompt_id: None,
            session: session(),
            message: Message::text("continue"),
            how: SendHow::Auto,
        }
    );
    assert!(matches!(read, Request::ReadTimeline { after: None, .. }));
    assert!(matches!(column, Request::SetColumn { before: None, .. }));
    assert!(!page.more_after);
    assert_eq!(
        prompt.kind,
        EntryKind::UserPrompt {
            text: "go".to_owned(),
            steered: false,
            tokens: Vec::new(),
            tray: Vec::new(),
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
            continued_by: None,
        }
    );
}

const fn chat_tab_tag(request: &ChatTabRequest) -> &'static str {
    match request {
        ChatTabRequest::StoreAttachment { .. } => "store_attachment",
        ChatTabRequest::SearchFiles { .. } => "search_files",
        ChatTabRequest::MoveSession { .. } => "move_session",
        ChatTabRequest::ListSummaries { .. } => "list_summaries",
        ChatTabRequest::ListCommands { .. } => "list_commands",
    }
}

#[test]
fn every_chat_tab_request_and_answer_reads_back_as_it_was_written() {
    let requests = [
        ChatTabRequest::StoreAttachment {
            workspace: workspace(),
            source: AttachmentSource::Workspace {
                path: PathBuf::from("src/lib.rs"),
            },
        },
        ChatTabRequest::SearchFiles {
            workspace: workspace(),
            query: "libr".to_owned(),
            limit: 50,
        },
        ChatTabRequest::MoveSession {
            session: session(),
            before: None,
        },
        ChatTabRequest::ListSummaries {
            workspace: workspace(),
        },
        ChatTabRequest::ListCommands {
            workspace: workspace(),
            harness: Some(HarnessId::ClaudeCode),
        },
    ];
    for request in requests {
        let tag = chat_tab_tag(&request);
        let request = Request::ChatTab(request);
        round_trip(&request, "type", "chat_tab");
        round_trip(&request, "chat_tab", tag);
    }
    let sources = [
        (
            AttachmentSource::External {
                path: PathBuf::from("/tmp/paste-1.png"),
                remove_after: true,
            },
            "external",
        ),
        (
            AttachmentSource::Text {
                text: "cargo test\n".to_owned(),
                kind: AttachmentKind::TerminalSelection,
                name: "Run · dev-server.txt".to_owned(),
            },
            "text",
        ),
    ];
    for (source, tag) in sources {
        round_trip(&source, "from", tag);
    }
    let matches = Response::ChatTab(ChatTabResponse::FileMatches {
        matches: vec![FileMatch {
            path: PathBuf::from("src/lib.rs"),
            dir: false,
            positions: vec![4, 5, 6],
        }],
        state: IndexState::Capped { cap: 200_000 },
    });
    round_trip(&matches, "chat_tab", "file_matches");
    let summaries = Response::ChatTab(ChatTabResponse::Summaries {
        summaries: vec![SavedSummary {
            session: Some(session()),
            title: "Fixed the parser".to_owned(),
            captured_at: 1_700_000_000_000,
            path: PathBuf::from(".context/summaries/a.md"),
        }],
    });
    round_trip(&summaries, "chat_tab", "summaries");
    let commands = Response::ChatTab(ChatTabResponse::Commands {
        commands: vec![SlashCommandInfo {
            name: "ponytail".to_owned(),
            description: "Lazy senior dev mode".to_owned(),
        }],
    });
    round_trip(&commands, "chat_tab", "commands");
    round_trip(
        &AttachmentProblem::Unreadable {
            path: PathBuf::from("/tmp/gone.png"),
        },
        "problem",
        "unreadable",
    );
    round_trip(&IndexState::Building, "state", "building");
    let refused = Failure::Attachment {
        problem: AttachmentProblem::TooLarge {
            bytes: 60_000_000,
            cap: 52_428_800,
        },
    };
    assert_eq!(failure_tag(&refused), "attachment");
    round_trip(&refused, "code", "attachment");
}

#[test]
fn every_readiness_reads_back_as_it_was_written() {
    let tag = |readiness: &Readiness| match readiness {
        Readiness::Ready { .. } => "ready",
        Readiness::Unprobed => "unprobed",
        Readiness::NotInstalled => "not_installed",
        Readiness::NotExecutable { .. } => "not_executable",
        Readiness::VersionUnreadable => "version_unreadable",
        Readiness::NotSignedIn => "not_signed_in",
        Readiness::NoModels => "no_models",
        Readiness::ModelsUnreadable => "models_unreadable",
        Readiness::ProbeTimedOut => "probe_timed_out",
    };
    check_all(
        &[
            Readiness::Ready {
                version: "2.1.309".to_owned(),
                fit: ensemblr_protocol::VersionFit::Newer,
            },
            Readiness::Unprobed,
            Readiness::NotInstalled,
            Readiness::NotExecutable { path: path() },
            Readiness::VersionUnreadable,
            Readiness::NotSignedIn,
            Readiness::NoModels,
            Readiness::ModelsUnreadable,
            Readiness::ProbeTimedOut,
        ],
        "state",
        tag,
    );
}
