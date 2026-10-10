//! What a new Task starts with when its request leaves it out (ADR 0032,
//! ADR 0040).

use concierge_core::{AccessLevel, ApprovalMode, Grant};
use serde::{Deserialize, Serialize};

use crate::wire;

/// The Access level, Approval mode and Grants a new Task starts with when
/// its [`Request::CreateTask`](crate::Request::CreateTask) leaves them out,
/// on this Machine. Automations keep their own: a Run starts with what its
/// Automation says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewTaskDefaults {
    /// The Access level.
    #[serde(with = "wire::access_level")]
    pub access: AccessLevel,
    /// The Approval mode.
    #[serde(with = "wire::approval_mode")]
    pub approval_mode: ApprovalMode,
    /// The Grants switched on from the start. Every one is permitted by
    /// `access`.
    #[serde(default, with = "wire::grants")]
    pub grants: Vec<Grant>,
    /// Whether switching a Task's Access level or Approval mode makes it
    /// the default too, as ADR 0032 has it. On unless the user turned it
    /// off. Grants never follow a Task.
    pub follow_last_choice: bool,
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode, Grant};
    use serde_json::json;

    use super::NewTaskDefaults;
    use crate::message::{ClientFrame, RequestId};
    use crate::request::Request;
    use crate::response::Response;

    fn defaults() -> NewTaskDefaults {
        NewTaskDefaults {
            access: AccessLevel::HomeAccess,
            approval_mode: ApprovalMode::Auto,
            grants: vec![Grant::BrowserControl],
            follow_last_choice: false,
        }
    }

    #[test]
    fn the_defaults_are_written_as_words() {
        assert_eq!(
            serde_json::to_value(defaults()).unwrap(),
            json!({
                "access": "home_access",
                "approval_mode": "auto",
                "grants": ["browser_control"],
                "follow_last_choice": false,
            })
        );
    }

    #[test]
    fn the_requests_and_answer_about_defaults_survive_the_wire() {
        for request in [
            Request::NewTaskDefaults,
            Request::SetNewTaskDefaults {
                defaults: defaults(),
            },
        ] {
            let frame = ClientFrame {
                id: RequestId(3),
                request,
            };
            let json = serde_json::to_value(&frame).unwrap();
            let back: ClientFrame = serde_json::from_value(json).unwrap();
            assert_eq!(back, frame);
        }
        let answer = Response::NewTaskDefaults {
            defaults: defaults(),
        };
        let json = serde_json::to_value(&answer).unwrap();
        assert_eq!(json["type"], json!("new_task_defaults"));
        let back: Response = serde_json::from_value(json).unwrap();
        assert_eq!(back, answer);
    }

    #[test]
    fn a_new_task_that_names_no_grants_leaves_them_to_the_defaults() {
        let request: Request = serde_json::from_value(json!({"type": "create_task"})).unwrap();
        assert_eq!(
            request,
            Request::CreateTask {
                access: None,
                approval_mode: None,
                project: None,
                folders: Vec::new(),
                grants: None,
            }
        );
        let none: Request =
            serde_json::from_value(json!({"type": "create_task", "grants": []})).unwrap();
        assert!(
            matches!(none, Request::CreateTask { grants: Some(ref grants), .. } if grants.is_empty())
        );
    }
}
