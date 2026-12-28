//! Phase 12's wire: every `control` request, answer, update and code
//! survives a round trip through its shared enum, under the tags step 0
//! froze.

use std::path::PathBuf;

use ensemblr_core::control::ConfirmationId;
use ensemblr_core::terminal::TerminalId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    ConfirmationKind, ControlFailure, ControlRequest, ControlResponse, ControlStatus,
    ControlUpdate, Failure, FocusPanel, FocusTarget, OpenView, PendingConfirmation, Request,
    Response, Update,
};
use serde_json::json;

use super::agent::{id, round_trip};

/// A confirmation of a frontier model, with a Workspace and a Session.
fn pending() -> PendingConfirmation {
    PendingConfirmation {
        id: id::<ConfirmationId>(0x70),
        workspace: Some(id::<WorkspaceId>(0x6f)),
        session: Some(id::<SessionId>(0x71)),
        kind: ConfirmationKind::Frontier {
            model: "codex/gpt-5-pro".to_owned(),
        },
    }
}

#[test]
fn every_control_request_is_tagged_control() {
    let answer = Request::Control(ControlRequest::AnswerConfirmation {
        confirmation: id(0x70),
        approve: true,
    });
    assert_eq!(
        round_trip(&answer),
        json!({
            "type": "control",
            "control": "answer_confirmation",
            "confirmation": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70",
            "approve": true,
        })
    );
    for request in [ControlRequest::Subscribe, ControlRequest::Status] {
        round_trip(&Request::Control(request));
    }
    assert!(ControlRequest::Subscribe.subscribes());
    assert!(!ControlRequest::Status.subscribes());
}

/// Checks the control response, update and failure wire forms.
#[test]
fn every_answer_update_and_code_reads_back() {
    round_trip(&Response::Control(ControlResponse::Subscribed {
        pending: vec![pending()],
        notifications: Vec::new(),
        work_on_issue: None,
    }));
    round_trip(&Response::Control(ControlResponse::Status {
        status: ControlStatus {
            port: Some(41_234),
            origins: 3,
            dispatched: 120,
            dispatch_p99_us: 900,
        },
    }));
    let kinds = [
        ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned(),
        },
        ConfirmationKind::Peer { title: None },
    ];
    for kind in kinds {
        round_trip(&Update::Control(ControlUpdate::ConfirmationPending {
            confirmation: PendingConfirmation { kind, ..pending() },
        }));
    }
    round_trip(&Update::Control(ControlUpdate::ConfirmationResolved {
        confirmation: id(0x70),
    }));
    let targets = [
        FocusTarget::Tab { session: id(0x71) },
        FocusTarget::DockTab {
            terminal: id::<TerminalId>(0x72),
        },
        FocusTarget::Panel {
            panel: FocusPanel::Checks,
        },
        FocusTarget::Workspace,
        FocusTarget::OpenView {
            view: OpenView::Diff {
                path: PathBuf::from("src/lib.rs"),
                pr: Some(7),
            },
        },
    ];
    for target in targets {
        round_trip(&Update::Control(ControlUpdate::Focus {
            workspace: id(0x6f),
            target,
        }));
    }
    assert_eq!(
        round_trip(&Failure::Control(ControlFailure::UnknownConfirmation {
            confirmation: id(0x70),
        })),
        json!({
            "code": "control",
            "problem": "unknown_confirmation",
            "confirmation": "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70",
        })
    );
}

#[test]
fn a_card_without_a_workspace_reads_back() {
    let confirmation = PendingConfirmation {
        workspace: None,
        ..pending()
    };
    let wire = round_trip(&Update::Control(ControlUpdate::ConfirmationPending {
        confirmation,
    }));
    assert_eq!(wire["confirmation"]["workspace"], json!(null));
}

#[test]
fn a_create_workspace_card_reads_back() {
    let kind = ConfirmationKind::CreateWorkspace {
        task: "Weekly triage".to_owned(),
        project: "api".to_owned(),
        name: "Rate limit headers".to_owned(),
    };
    assert_eq!(
        round_trip(&kind),
        json!({
            "kind": "create_workspace",
            "task": "Weekly triage",
            "project": "api",
            "name": "Rate limit headers",
        })
    );
}

#[test]
fn a_notifications_task_reads_back_and_may_be_absent() {
    let notification = ensemblr_protocol::ConciergeNotification {
        id: "n-1".to_owned(),
        workspace: id::<WorkspaceId>(0x6f),
        session: None,
        reason: "blocked".to_owned(),
        message: "Which database?".to_owned(),
        task: Some("t-1".to_owned()),
    };
    let mut wire = round_trip(&notification);
    assert_eq!(wire["task"], json!("t-1"));
    wire.as_object_mut().expect("an object").remove("task");
    let saved: ensemblr_protocol::ConciergeNotification =
        serde_json::from_value(wire).expect("an old row");
    assert_eq!(saved.task, None);
}
