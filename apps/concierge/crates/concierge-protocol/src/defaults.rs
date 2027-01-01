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
    /// Whether Muse Tasks follow the user's Contributor mode setting or turn
    /// it off.
    #[serde(default)]
    pub muse_contributor_mode: MuseContributorMode,
    /// How the agents in every Task on this Machine start other agents. Not
    /// only new Tasks follow it: each does from its next turn.
    #[serde(default)]
    pub agents: AgentSettings,
}

/// How the agents in this Machine's Tasks start other agents (ADR 0325).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSettings {
    /// Whether a Task's agent can start agents on another Harness than the
    /// Task's own.
    pub cross_harness: bool,
    /// The Harnesses that keep their own Subagents.
    pub native: NativeSubagents,
}

impl Default for AgentSettings {
    /// Returns what a Machine starts with: everything on.
    fn default() -> Self {
        Self {
            cross_harness: true,
            native: NativeSubagents::default(),
        }
    }
}

/// Which Harnesses keep the Subagents they have themselves. One that doesn't
/// starts agents only through Concierge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeSubagents {
    /// Claude Code's.
    pub claude_code: bool,
    /// Codex's.
    pub codex: bool,
    /// Muse Code's.
    pub muse: bool,
}

impl Default for NativeSubagents {
    /// Returns every Harness keeping its own.
    fn default() -> Self {
        Self {
            claude_code: true,
            codex: true,
            muse: true,
        }
    }
}

impl NativeSubagents {
    /// Returns whether `harness` keeps its own Subagents, or `None` for Pi,
    /// which has none.
    #[must_use]
    pub const fn of(self, harness: Harness) -> Option<bool> {
        match harness {
            Harness::ClaudeCode => Some(self.claude_code),
            Harness::Codex => Some(self.codex),
            Harness::Muse => Some(self.muse),
            Harness::Pi => None,
        }
    }

    /// Returns this with `harness`'s own Subagents `on` or off. Pi changes
    /// nothing.
    #[must_use]
    pub const fn with(self, harness: Harness, on: bool) -> Self {
        match harness {
            Harness::ClaudeCode => Self {
                claude_code: on,
                ..self
            },
            Harness::Codex => Self { codex: on, ..self },
            Harness::Muse => Self { muse: on, ..self },
            Harness::Pi => self,
        }
    }
}

/// What Muse Tasks do about Contributor mode, which lets Meta train on what a
/// subscription sends. Concierge can turn it off, never on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MuseContributorMode {
    /// As set in Muse Code's own settings.
    #[default]
    AsInMuse,
    /// Off for Concierge's Tasks.
    Off,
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

    use super::{AgentSettings, MuseContributorMode, NativeSubagents, NewTaskDefaults};
    use crate::composer::ModelOption;
    use crate::message::{ClientFrame, RequestId};
    use crate::request::Request;
    use crate::response::Response;

    /// Returns defaults with most fields away from their usual values, for the
    /// wire round-trip tests.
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
            muse_contributor_mode: MuseContributorMode::AsInMuse,
            agents: AgentSettings {
                cross_harness: false,
                native: NativeSubagents::default().with(Harness::Codex, false),
            },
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
                "muse_contributor_mode": "as_in_muse",
                "agents": {
                    "cross_harness": false,
                    "native": {"claude_code": true, "codex": false, "muse": true},
                },
            })
        );
    }

    #[test]
    fn each_harness_but_pi_has_its_own_subagents_switch() {
        let all = NativeSubagents::default();
        for harness in Harness::ALL {
            let off = all.with(harness, false);
            let expected = (harness != Harness::Pi).then_some(false);
            assert_eq!(off.of(harness), expected, "{harness}");
            for other in Harness::ALL.into_iter().filter(|other| *other != harness) {
                assert_eq!(off.of(other), all.of(other), "{harness} changed {other}");
            }
        }
    }

    #[test]
    fn an_unknown_thinking_level_is_refused() {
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
    fn a_harness_this_build_does_not_know_is_left_out_of_the_installed_list() {
        let answer: Response = serde_json::from_value(json!({
            "type": "new_task_defaults",
            "defaults": {"access": "full_access", "approval_mode": "ask", "grants": [], "follow_last_choice": true},
            "models": [],
            "installed_harnesses": ["codex", "vibe", "pi"],
            "starred_models": [],
            "harness_models": [],
        }))
        .unwrap();

        assert!(matches!(
            answer,
            Response::NewTaskDefaults { ref installed_harnesses, .. }
                if installed_harnesses == &[Harness::Codex, Harness::Pi]
        ));
    }

    #[test]
    fn a_star_request_round_trips() {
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
