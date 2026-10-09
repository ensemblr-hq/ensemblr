//! Computer use as an overlay host sees it (ADR 0008, ADR 0022).
//!
//! A UI that can show the consent prompt and the overlay registers with
//! [`Request::SubscribeComputerUse`](crate::Request::SubscribeComputerUse).
//! While none is registered, Computer use refuses to start. Each turn that
//! uses Computer use goes:
//!
//! 1. [`Update::ComputerUseConsent`](crate::Update::ComputerUseConsent):
//!    the host asks the user, and answers with
//!    [`Request::AnswerComputerUseConsent`](crate::Request::AnswerComputerUseConsent).
//!    [`Update::ComputerUseConsentResolved`](crate::Update::ComputerUseConsentResolved)
//!    tells every host the question is closed: answered, timed out, or
//!    withdrawn because the turn ended.
//! 2. After an allow, [`Update::ComputerUseOverlay`](crate::Update::ComputerUseOverlay)
//!    with `visible: true`: the host shows the overlay and acknowledges
//!    with [`Request::OverlayShown`](crate::Request::OverlayShown) within
//!    three seconds, or Computer use doesn't start.
//! 3. The session runs until the turn ends,
//!    [`Request::StopComputerUse`](crate::Request::StopComputerUse), the
//!    kill switch, or the last host leaving. Then
//!    [`Update::ComputerUseOverlay`](crate::Update::ComputerUseOverlay)
//!    with `visible: false`.

use concierge_core::TaskId;
use serde::{Deserialize, Serialize};

use crate::wire;

/// A consent question waiting for an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsentRequest {
    /// The Task that wants to use Computer use.
    #[serde(with = "wire::id")]
    pub task: TaskId,
    /// The question, for the answer to name.
    pub request: String,
}

/// An overlay that should be on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayInfo {
    /// The Task whose session it covers.
    #[serde(with = "wire::id")]
    pub task: TaskId,
    /// The keys that stop the session, as the desktop describes the
    /// shortcut it bound. `None` before the kill switch is bound, or from a
    /// daemon that doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kill_switch: Option<String>,
}

/// What an overlay host starts from when it registers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComputerUseState {
    /// The consent questions waiting.
    pub consents: Vec<ConsentRequest>,
    /// The sessions whose overlay should be visible.
    pub overlays: Vec<OverlayInfo>,
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use serde_json::json;

    use super::{ComputerUseState, ConsentRequest, OverlayInfo};
    use crate::message::{ClientFrame, RequestId, ServerFrame, Update};
    use crate::request::Request;
    use crate::response::Response;

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn task() -> TaskId {
        TASK.parse().unwrap()
    }

    #[test]
    fn computer_use_requests_survive_the_wire() {
        let requests = [
            Request::SubscribeComputerUse,
            Request::AnswerComputerUseConsent {
                task: task(),
                request: "c1".to_owned(),
                allow: true,
            },
            Request::OverlayShown { task: task() },
            Request::StopComputerUse { task: task() },
        ];
        for request in requests {
            let frame = ClientFrame {
                id: RequestId(1),
                request,
            };
            let json = serde_json::to_value(&frame).unwrap();
            assert_eq!(serde_json::from_value::<ClientFrame>(json).unwrap(), frame);
        }
        assert_eq!(
            serde_json::to_value(Request::OverlayShown { task: task() }).unwrap(),
            json!({"type": "overlay_shown", "task": TASK})
        );
    }

    #[test]
    fn computer_use_updates_and_state_survive_the_wire() {
        let updates = [
            Update::ComputerUseConsent {
                task: task(),
                request: "c1".to_owned(),
            },
            Update::ComputerUseConsentResolved {
                task: task(),
                request: "c1".to_owned(),
            },
            Update::ComputerUseOverlay {
                task: task(),
                visible: true,
                kill_switch: Some("Ctrl+Alt+Shift+Esc".to_owned()),
            },
            Update::ComputerUseOverlay {
                task: task(),
                visible: false,
                kill_switch: None,
            },
        ];
        for update in updates {
            let frame = ServerFrame::Update {
                subscription: RequestId(2),
                update,
            };
            let json = serde_json::to_value(&frame).unwrap();
            assert_eq!(serde_json::from_value::<ServerFrame>(json).unwrap(), frame);
        }
        let subscribed = Response::ComputerUseSubscribed {
            state: ComputerUseState {
                consents: vec![ConsentRequest {
                    task: task(),
                    request: "c1".to_owned(),
                }],
                overlays: vec![OverlayInfo {
                    task: task(),
                    kill_switch: Some("Ctrl+Alt+Shift+Esc".to_owned()),
                }],
            },
        };
        let json = serde_json::to_value(&subscribed).unwrap();
        assert_eq!(
            json,
            json!({
                "type": "computer_use_subscribed",
                "state": {
                    "consents": [{"task": TASK, "request": "c1"}],
                    "overlays": [{"task": TASK, "kill_switch": "Ctrl+Alt+Shift+Esc"}],
                },
            })
        );
        assert_eq!(
            serde_json::from_value::<Response>(json).unwrap(),
            subscribed
        );
    }

    #[test]
    fn an_overlay_from_a_daemon_that_names_no_kill_switch_still_parses() {
        let overlay: OverlayInfo = serde_json::from_value(json!({"task": TASK})).unwrap();
        assert_eq!(overlay.kill_switch, None);

        let update: Update = serde_json::from_value(
            json!({"type": "computer_use_overlay", "task": TASK, "visible": true}),
        )
        .unwrap();
        assert_eq!(
            update,
            Update::ComputerUseOverlay {
                task: task(),
                visible: true,
                kill_switch: None,
            }
        );
    }
}
