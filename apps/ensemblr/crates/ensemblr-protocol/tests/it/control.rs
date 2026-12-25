//! Phase 12's wire: every `control` request, answer, update and code
//! survives a round trip through its shared enum, under the tags step 0
//! froze.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use std::path::PathBuf;

use ensemblr_core::control::ConfirmationId;
use ensemblr_core::terminal::TerminalId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    ConfirmationKind, ControlFailure, ControlRequest, ControlResponse, ControlStatus,
    ControlUpdate, Failure, FocusPanel, FocusTarget, OpenView, PendingConfirmation, Request,
    Response, Update,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn id<T: std::str::FromStr>(last: u8) -> T
where
    T::Err: std::fmt::Debug,
{
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{last:02x}")
        .parse()
        .expect("a sample id")
}

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) -> Value {
    let written = serde_json::to_value(value).expect("it serializes");
    let read: T = serde_json::from_value(written.clone()).expect("it reads back");
    assert_eq!(&read, value);
    written
}

fn pending() -> PendingConfirmation {
    PendingConfirmation {
        id: id::<ConfirmationId>(0x70),
        workspace: id::<WorkspaceId>(0x6f),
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
        ConfirmationKind::AppSettings {
            sections: vec!["models".to_owned()],
            changes: vec![ensemblr_protocol::SettingChange {
                key: "app.models.defaultModel".to_owned(),
                value: Some("sonnet".into()),
            }],
        },
    ];
    for kind in kinds {
        round_trip(&Update::Control(ControlUpdate::ConfirmationPending {
            confirmation: PendingConfirmation { kind, ..pending() },
        }));
    }
    // A daemon that predates `changes` still reads.
    let old: ConfirmationKind =
        serde_json::from_str(r#"{"kind":"app_settings","sections":["git"]}"#).unwrap();
    assert_eq!(
        old,
        ConfirmationKind::AppSettings {
            sections: vec!["git".to_owned()],
            changes: Vec::new(),
        }
    );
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
    round_trip(&Failure::Control(ControlFailure::Unavailable));
}
