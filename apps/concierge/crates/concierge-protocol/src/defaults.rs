//! What a new Task starts with when its request leaves it out (ADR 0032,
//! ADR 0040).

use concierge_core::{AccessLevel, AccountChoice, ApprovalMode, Grant, Harness, ThinkingLevel};
use serde::{Deserialize, Serialize};

use crate::wire;

/// The Access level, Approval mode, Grants, model and thinking level a new
/// Task starts with when its
/// [`Request::CreateTask`](crate::Request::CreateTask) leaves them out, on
/// this Machine. Automations keep their own: a Run starts with what its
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
    /// The model, as a [`ModelOption::value`](crate::ModelOption::value),
    /// or `None` for Claude Code's default. A model the latest `claude`
    /// no longer offers is kept, and new Tasks start on Claude Code's
    /// default until it is offered again.
    #[serde(default)]
    pub model: Option<String>,
    /// The thinking level, or `None` for Claude Code's default. A Task on
    /// a model that doesn't offer it starts at the closest level the model
    /// does.
    #[serde(default, with = "wire::optional_thinking_level")]
    pub thinking_level: Option<ThinkingLevel>,
    /// The Harness a new Task runs on, or `None` for Claude Code. One this
    /// Machine doesn't have installed is kept, and new Tasks start on
    /// Claude Code until it is.
    #[serde(default, with = "wire::optional_harness")]
    pub harness: Option<Harness>,
    /// The Default Account: where new Chats and Tasks outside a Project
    /// start, as `this-machine` or an Account's id (ADR 0097). The daemon
    /// always answers with the one in force. In
    /// [`Request::SetNewTaskDefaults`](crate::Request::SetNewTaskDefaults),
    /// `None` keeps it, and an Account this Machine isn't signed in to is
    /// refused.
    #[serde(
        default,
        with = "wire::optional_account_choice",
        skip_serializing_if = "Option::is_none"
    )]
    pub account: Option<AccountChoice>,
}

/// A star put on a model in the model picker, or taken off (ADR 0144).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarModel {
    /// The model, as `<harness word>/<model>`:
    /// [`concierge_core::StarredModels::key`].
    pub model: String,
    /// Whether it is starred now.
    pub starred: bool,
}

/// The models one installed Harness offered the last time it ran here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessModels {
    /// The Harness.
    #[serde(with = "wire::harness")]
    pub harness: Harness,
    /// Its models, as the composer lists them.
    pub models: Vec<crate::ModelOption>,
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};
    use serde_json::json;

    use super::NewTaskDefaults;
    use crate::composer::ModelOption;
    use crate::message::{ClientFrame, RequestId};
    use crate::request::Request;
    use crate::response::Response;

    fn defaults() -> NewTaskDefaults {
        NewTaskDefaults {
            access: AccessLevel::HomeAccess,
            approval_mode: ApprovalMode::Auto,
            grants: vec![Grant::BrowserControl],
            follow_last_choice: false,
            model: Some("opus".to_owned()),
            thinking_level: Some(ThinkingLevel::Xhigh),
            harness: Some(Harness::Codex),
            account: None,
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
                "model": "opus",
                "thinking_level": "xhigh",
                "harness": "codex",
            })
        );
    }

    #[test]
    fn defaults_from_before_models_and_levels_read_as_claude_codes_default() {
        let read: NewTaskDefaults = serde_json::from_value(json!({
            "access": "full_access",
            "approval_mode": "ask",
            "follow_last_choice": true,
        }))
        .unwrap();

        assert_eq!(
            (read.model, read.thinking_level, read.harness),
            (None, None, None)
        );
        let unknown = serde_json::from_value::<NewTaskDefaults>(json!({
            "access": "full_access",
            "approval_mode": "ask",
            "follow_last_choice": true,
            "thinking_level": "ultra",
        }));
        assert!(unknown.is_err());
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
            models: vec![ModelOption {
                value: "opus".to_owned(),
                display_name: "Opus 5.5".to_owned(),
                description: String::new(),
                thinking_levels: Some(vec![ThinkingLevel::Low, ThinkingLevel::Max]),
                is_default: false,
                default_level: None,
            }],
            installed_harnesses: vec![Harness::ClaudeCode],
            starred_models: vec!["codex/gpt-6".to_owned()],
            harness_models: vec![crate::HarnessModels {
                harness: Harness::Codex,
                models: Vec::new(),
            }],
        };
        let json = serde_json::to_value(&answer).unwrap();
        assert_eq!(json["type"], json!("new_task_defaults"));
        let back: Response = serde_json::from_value(json).unwrap();
        assert_eq!(back, answer);
    }

    #[test]
    fn a_new_task_names_its_harness_by_its_word() {
        let request: Request =
            serde_json::from_value(json!({"type": "create_task", "harness": "codex"})).unwrap();
        let unknown =
            serde_json::from_value::<Request>(json!({"type": "create_task", "harness": "vibe"}));

        assert!(matches!(
            request,
            Request::CreateTask(crate::NewTask {
                harness: Some(Harness::Codex),
                ..
            })
        ));
        assert!(unknown.is_err());
    }

    #[test]
    fn pi_is_named_by_its_word_on_the_wire() {
        let request: Request =
            serde_json::from_value(json!({"type": "create_task", "harness": "pi"})).unwrap();

        assert!(matches!(
            request,
            Request::CreateTask(crate::NewTask {
                harness: Some(Harness::Pi),
                ..
            })
        ));
        assert_eq!(
            serde_json::to_value(Request::SetHarness {
                task: "0192a3b4-c5d6-7e8f-9a0b-1c2d3e4f5a6b".parse().unwrap(),
                harness: Harness::Pi,
            })
            .unwrap()["harness"],
            "pi"
        );
    }

    #[test]
    fn set_harness_names_the_harness_by_its_word() {
        let task = "0192a3b4-c5d6-7e8f-9a0b-1c2d3e4f5a6b";
        let request = Request::SetHarness {
            task: task.parse().unwrap(),
            harness: Harness::Codex,
        };

        let json = serde_json::to_value(&request).unwrap();
        let unknown = serde_json::from_value::<Request>(
            json!({"type": "set_harness", "task": task, "harness": "vibe"}),
        );

        assert_eq!(
            json,
            json!({"type": "set_harness", "task": task, "harness": "codex"})
        );
        assert_eq!(serde_json::from_value::<Request>(json).unwrap(), request);
        assert!(unknown.is_err());
    }

    #[test]
    fn an_answer_from_before_harnesses_lists_none_installed() {
        let answer: Response = serde_json::from_value(json!({
            "type": "new_task_defaults",
            "defaults": {"access": "full_access", "approval_mode": "ask", "follow_last_choice": true},
        }))
        .unwrap();
        let newer: Response = serde_json::from_value(json!({
            "type": "new_task_defaults",
            "defaults": {"access": "full_access", "approval_mode": "ask", "follow_last_choice": true},
            "installed_harnesses": ["codex", "vibe", "pi"],
        }))
        .unwrap();

        assert!(matches!(
            answer,
            Response::NewTaskDefaults { ref installed_harnesses, .. } if installed_harnesses.is_empty()
        ));
        assert!(matches!(
            newer,
            Response::NewTaskDefaults { ref installed_harnesses, .. }
                if installed_harnesses == &[Harness::Codex, Harness::Pi]
        ));
    }

    #[test]
    fn an_answer_from_before_stars_has_none_and_a_star_round_trips() {
        let answer: Response = serde_json::from_value(json!({
            "type": "new_task_defaults",
            "defaults": {"access": "full_access", "approval_mode": "ask", "follow_last_choice": true},
        }))
        .unwrap();
        assert!(matches!(
            answer,
            Response::NewTaskDefaults { ref starred_models, ref harness_models, .. }
                if starred_models.is_empty() && harness_models.is_empty()
        ));
        let frame = ClientFrame {
            id: RequestId(4),
            request: Request::StarModel(crate::StarModel {
                model: "pi/google/gemini-3-pro".to_owned(),
                starred: true,
            }),
        };
        let back: ClientFrame =
            serde_json::from_value(serde_json::to_value(&frame).unwrap()).unwrap();
        assert_eq!(back, frame);
    }

    #[test]
    fn a_new_task_that_names_no_grants_leaves_them_to_the_defaults() {
        let request: Request = serde_json::from_value(json!({"type": "create_task"})).unwrap();
        assert_eq!(
            request,
            Request::CreateTask(crate::NewTask {
                access: None,
                approval_mode: None,
                project: None,
                folders: Vec::new(),
                read_only: Vec::new(),
                grants: None,
                harness: None,
                account: None,
            })
        );
        let none: Request =
            serde_json::from_value(json!({"type": "create_task", "grants": []})).unwrap();
        assert!(
            matches!(none, Request::CreateTask(crate::NewTask { grants: Some(ref grants), .. }) if grants.is_empty())
        );
    }
}
