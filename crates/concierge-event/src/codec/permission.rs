//! Permission prompts, why they asked and how they ended, as the log writes
//! them down (ADR 0084).

use concierge_core::{AskReason, TaskId};
use serde::{Deserialize, Serialize};

use super::StoredActivity;
use crate::event::{PermissionOutcome, TaskActivity};

impl StoredActivity {
    /// A recorded prompt read back, or `None` for anything but a prompt and
    /// for one whose reason or outcome a newer Concierge wrote.
    pub(super) fn to_permission_asked(&self) -> Option<TaskActivity> {
        let Self::PermissionAsked {
            task,
            call,
            tool,
            reason,
            trigger,
            deleter,
            outcome,
            subagent,
        } = self
        else {
            return None;
        };
        Some(TaskActivity::PermissionAsked {
            task: TaskId::from_uuid(*task),
            call: call.clone(),
            tool: tool.clone(),
            reason: reason.to_reason()?,
            trigger: trigger.clone(),
            deleter: deleter.clone(),
            outcome: outcome.to_outcome()?,
            subagent: subagent.clone(),
        })
    }
}

/// Why a Task asked. A reason a newer Concierge wrote reads as
/// [`StoredAskReason::Unknown`], and the prompt it belongs to is left out
/// of the history rather than shown with the wrong reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredAskReason {
    ApprovalMode,
    PermanentDelete,
    OutsideAccessLevel,
    ConnectorAsksFirst,
    #[serde(other)]
    Unknown,
}

/// How a prompt ended. One a newer Concierge wrote reads as
/// [`StoredPermissionOutcome::Unknown`], and the prompt is left out like
/// one with an unknown reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredPermissionOutcome {
    Allowed,
    AllowedForTask,
    Denied,
    Withdrawn,
    #[serde(other)]
    Unknown,
}

impl StoredAskReason {
    pub(super) const fn from_reason(reason: AskReason) -> Self {
        match reason {
            AskReason::ApprovalMode => Self::ApprovalMode,
            AskReason::PermanentDelete => Self::PermanentDelete,
            AskReason::OutsideAccessLevel => Self::OutsideAccessLevel,
            AskReason::ConnectorAsksFirst => Self::ConnectorAsksFirst,
        }
    }

    pub(super) const fn to_reason(self) -> Option<AskReason> {
        Some(match self {
            Self::ApprovalMode => AskReason::ApprovalMode,
            Self::PermanentDelete => AskReason::PermanentDelete,
            Self::OutsideAccessLevel => AskReason::OutsideAccessLevel,
            Self::ConnectorAsksFirst => AskReason::ConnectorAsksFirst,
            Self::Unknown => return None,
        })
    }
}

impl StoredPermissionOutcome {
    pub(super) const fn from_outcome(outcome: PermissionOutcome) -> Self {
        match outcome {
            PermissionOutcome::Allowed => Self::Allowed,
            PermissionOutcome::AllowedForTask => Self::AllowedForTask,
            PermissionOutcome::Denied => Self::Denied,
            PermissionOutcome::Withdrawn => Self::Withdrawn,
        }
    }

    pub(super) const fn to_outcome(self) -> Option<PermissionOutcome> {
        Some(match self {
            Self::Allowed => PermissionOutcome::Allowed,
            Self::AllowedForTask => PermissionOutcome::AllowedForTask,
            Self::Denied => PermissionOutcome::Denied,
            Self::Withdrawn => PermissionOutcome::Withdrawn,
            Self::Unknown => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{ApprovalMode, AskReason, TaskId};
    use uuid::Uuid;

    use super::super::{StoredEvent, from_json, to_json};
    use crate::event::{Event, PermissionOutcome, TaskActivity, TaskEvent};

    fn task() -> TaskId {
        TaskId::from_uuid(Uuid::from_u128(1))
    }

    fn json_of(event: &Event) -> String {
        to_json(&StoredEvent::from_event(event)).unwrap()
    }

    fn read(json: &str) -> Option<Event> {
        from_json::<StoredEvent>(json).unwrap().to_event().unwrap()
    }

    fn asked(outcome: PermissionOutcome) -> Event {
        Event::Activity(TaskActivity::PermissionAsked {
            task: task(),
            call: Some("toolu_1".to_owned()),
            tool: "Bash".to_owned(),
            reason: AskReason::PermanentDelete,
            trigger: Some("rm -r build".to_owned()),
            deleter: Some("rm".to_owned()),
            outcome,
            subagent: None,
        })
    }

    #[test]
    fn a_prompt_survives_a_round_trip_with_each_way_it_can_end() {
        for outcome in [
            PermissionOutcome::Allowed,
            PermissionOutcome::AllowedForTask,
            PermissionOutcome::Denied,
            PermissionOutcome::Withdrawn,
        ] {
            let event = asked(outcome);

            assert_eq!(read(&json_of(&event)), Some(event), "{outcome:?}");
        }
    }

    #[test]
    fn a_prompt_is_written_with_its_reason_and_outcome_in_snake_case() {
        let json = json_of(&asked(PermissionOutcome::AllowedForTask));

        assert!(json.contains(r#""kind":"permission_asked""#), "{json}");
        assert!(json.contains(r#""reason":"permanent_delete""#), "{json}");
        assert!(json.contains(r#""outcome":"allowed_for_task""#), "{json}");
    }

    #[test]
    fn a_prompt_with_a_reason_or_outcome_from_a_newer_concierge_is_left_out() {
        let json = json_of(&asked(PermissionOutcome::Allowed));
        let newer_reason = json.replace("permanent_delete", "looks_suspicious");
        let newer_outcome = json.replace(r#""outcome":"allowed""#, r#""outcome":"deferred""#);

        assert_eq!(read(&newer_reason), None);
        assert_eq!(read(&newer_outcome), None);
    }

    #[test]
    fn never_ask_survives_a_round_trip_and_a_mode_from_a_newer_concierge_reads_as_ask() {
        let event = Event::Task(TaskEvent::ApprovalModeChanged {
            task: task(),
            approval_mode: ApprovalMode::NeverAsk,
        });
        let json = json_of(&event);
        let newer = json.replace("never_ask", "ask_on_weekends");

        assert!(json.contains(r#""approval_mode":"never_ask""#), "{json}");
        assert_eq!(read(&json), Some(event));
        assert_eq!(
            read(&newer),
            Some(Event::Task(TaskEvent::ApprovalModeChanged {
                task: task(),
                approval_mode: ApprovalMode::Ask,
            }))
        );
    }
}
