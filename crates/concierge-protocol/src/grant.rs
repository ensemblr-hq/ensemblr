//! Whether the Grants can be switched on on this machine.

use concierge_core::Grant;
use serde::{Deserialize, Serialize};

use crate::wire;

/// Whether one Grant can be switched on here, as the daemon found out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantStatus {
    /// The Grant.
    #[serde(with = "wire::grant")]
    pub grant: Grant,
    /// Whether this machine can provide it.
    pub availability: GrantAvailability,
}

/// Whether a Grant works on this machine. This is about the machine, not
/// the Task: a Task's Access level can still be too low for an available
/// Grant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum GrantAvailability {
    /// The Grant works.
    Available,
    /// The Grant can't work here.
    Unavailable {
        /// Why, in words a person can act on.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId};
    use serde_json::{Value, json};

    use super::{GrantAvailability, GrantStatus};
    use crate::message::{ClientFrame, FailureKind, RequestId};
    use crate::request::Request;
    use crate::response::Response;
    use crate::task::EntryKind;

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn round_trip<T>(value: &T) -> Value
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_value(value).unwrap();
        serde_json::from_value(json.clone())
            .map(|back: T| assert_eq!(&back, value))
            .unwrap();
        json
    }

    fn task() -> TaskId {
        TASK.parse().unwrap()
    }

    #[test]
    fn a_status_is_written_with_the_grant_as_a_word_and_a_tagged_availability() {
        let available = GrantStatus {
            grant: Grant::BrowserControl,
            availability: GrantAvailability::Available,
        };
        let unavailable = GrantStatus {
            grant: Grant::ComputerUse,
            availability: GrantAvailability::Unavailable {
                reason: "no portal".to_owned(),
            },
        };

        assert_eq!(
            serde_json::to_value(&available).unwrap(),
            json!({"grant": "browser_control", "availability": {"state": "available"}})
        );
        assert_eq!(
            serde_json::to_value(&unavailable).unwrap(),
            json!({
                "grant": "computer_use",
                "availability": {"state": "unavailable", "reason": "no portal"}
            })
        );
        let back: GrantStatus =
            serde_json::from_value(serde_json::to_value(&unavailable).unwrap()).unwrap();
        assert_eq!(back, unavailable);
    }

    #[test]
    fn grants_on_a_new_task_are_words_and_default_to_none() {
        let request = Request::CreateTask(crate::NewTask {
            access: Some(AccessLevel::FullAccess),
            approval_mode: Some(ApprovalMode::Ask),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            grants: Some(vec![Grant::BrowserControl, Grant::ComputerUse]),
            harness: None,
            account: None,
        });

        let json = round_trip(&request);

        assert_eq!(json["grants"], json!(["browser_control", "computer_use"]));
    }

    #[test]
    fn the_grant_requests_survive_the_wire() {
        for request in [
            Request::SetGrant {
                task: task(),
                grant: Grant::BrowserControl,
                enabled: true,
            },
            Request::CheckGrants,
        ] {
            round_trip(&ClientFrame {
                id: RequestId(1),
                request,
            });
        }
    }

    #[test]
    fn switching_a_grant_names_it_as_a_word() {
        let request = Request::SetGrant {
            task: task(),
            grant: Grant::ComputerUse,
            enabled: false,
        };

        assert_eq!(
            round_trip(&request),
            json!({"type": "set_grant", "task": TASK, "grant": "computer_use", "enabled": false})
        );
    }

    #[test]
    fn the_grant_answers_and_failure_kind_have_stable_names() {
        let answer = Response::Grants {
            statuses: vec![GrantStatus {
                grant: Grant::BrowserControl,
                availability: GrantAvailability::Available,
            }],
        };

        let json = round_trip(&answer);

        assert_eq!(json["type"], json!("grants"));
        assert_eq!(json["statuses"][0]["grant"], json!("browser_control"));
        assert_eq!(
            serde_json::to_value(FailureKind::GrantNeedsHigherAccess).unwrap(),
            json!("grant_needs_higher_access")
        );
    }

    #[test]
    fn a_grants_entry_names_what_was_switched_on_and_off_as_words() {
        let entry = EntryKind::GrantsChanged {
            switched_on: vec![Grant::ComputerUse],
            switched_off: Vec::new(),
        };

        assert_eq!(
            round_trip(&entry),
            json!({"type": "grants_changed", "switched_on": ["computer_use"], "switched_off": []})
        );
    }

    #[test]
    fn a_task_and_an_access_entry_from_before_grants_have_none() {
        let entry: EntryKind =
            serde_json::from_value(json!({"type": "access_changed", "access": "home_access"}))
                .unwrap();

        assert_eq!(
            entry,
            EntryKind::AccessChanged {
                access: AccessLevel::HomeAccess,
                grants: Vec::new(),
            }
        );
    }
}
