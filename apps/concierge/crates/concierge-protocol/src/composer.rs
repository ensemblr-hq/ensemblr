//! What the composer offers beside the message: the models and slash
//! commands a Task's `claude` has, and the files "@" can mention.

use std::path::PathBuf;

use concierge_core::ThinkingLevel;
use serde::{Deserialize, Serialize};

/// What a Task's `claude` offers: the models the user can switch to and the
/// slash commands it runs. Claude Code reports both when it starts, so the
/// lists come from the Task's own `claude` once it ran in this daemon, and
/// from the latest one any Task started otherwise. Both are empty when no
/// `claude` has started yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaudeOptions {
    /// The models, in Claude Code's order. The first is usually `default`,
    /// Claude Code's own pick.
    #[serde(default)]
    pub models: Vec<ModelOption>,
    /// The slash commands and skills, each once.
    #[serde(default)]
    pub commands: Vec<CommandOption>,
}

/// A model the user can pick for a Task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelOption {
    /// What [`Request::SetModel`](crate::Request::SetModel) takes, such as
    /// `opus`. `default` stands for Claude Code's own pick, the same as no
    /// model.
    pub value: String,
    /// The name to show. Empty when Claude Code gave none; show `value`.
    #[serde(default)]
    pub display_name: String,
    /// A line about what it's for. May be empty.
    #[serde(default)]
    pub description: String,
    /// The thinking levels it offers, the quickest first. Empty for a
    /// model that takes none, so a Task on it starts without one; `None`
    /// when Claude Code didn't say.
    #[serde(default, with = "crate::wire::optional_thinking_levels")]
    pub thinking_levels: Option<Vec<ThinkingLevel>>,
    /// Whether a Task that names no model runs on this one: the model
    /// Claude Code's `default` stands for, or the one Codex marks as its
    /// default. Never `default` itself, and false on every model when the
    /// Harness didn't say.
    #[serde(default)]
    pub is_default: bool,
    /// The thinking level the Harness runs it at when the Task leaves the
    /// level to the Harness. `None` when the Harness didn't say.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::wire::optional_thinking_level"
    )]
    pub default_level: Option<ThinkingLevel>,
}

impl ModelOption {
    /// `level` fitted to the model `current` (`None` and `default` are
    /// Claude Code's own pick) as `models` lists them (ADR 0040): `level` if
    /// the model offers it, the closest one it does otherwise, and none on a
    /// model that offers none, so `claude` gets no `--effort` it would
    /// refuse. When `models` doesn't say what the model offers, as for a
    /// model it doesn't list, `level` itself.
    #[must_use]
    pub fn fit_level(
        models: &[Self],
        current: Option<&str>,
        level: Option<ThinkingLevel>,
    ) -> Option<ThinkingLevel> {
        let level = level?;
        let value = current.unwrap_or("default");
        let supported = models
            .iter()
            .find(|model| model.value == value)
            .and_then(|model| model.thinking_levels.as_deref());
        match supported {
            Some(supported) => level.closest_supported(supported),
            None => Some(level),
        }
    }
}

/// A slash command or skill the user can run by typing `/` and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandOption {
    /// Its name, without the slash.
    pub name: String,
    /// What it does. Empty for a built-in Claude Code doesn't describe.
    #[serde(default)]
    pub description: String,
    /// What to type after it, such as `<file>`. Empty when it takes
    /// nothing or Claude Code didn't say.
    #[serde(default)]
    pub argument_hint: String,
    /// Whether it only works in Claude Code's interactive terminal, so
    /// running it in a Task does little or nothing.
    #[serde(default)]
    pub terminal_only: bool,
}

/// Where a [`FileMatch`] was found: one of the places the Task reaches at
/// its Access level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A Folder attached to the Task or its Project.
    Folder,
    /// The directory the daemon keeps for the Task's Project.
    Project,
    /// The Task's Scratch.
    Scratch,
    /// One of the Task's Outputs.
    Output,
    /// The home directory, at Home access and Full access.
    Home,
}

/// A file "@" can mention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMatch {
    /// The file, as an absolute path.
    pub path: PathBuf,
    /// Where it was found.
    pub place: Place,
    /// A short form to show: its path relative to the place it was found
    /// in.
    pub shown: String,
    /// The text to insert after "@": the path relative to the Task's
    /// working directory when it is inside it, the absolute path otherwise,
    /// in double quotes when it has whitespace.
    pub mention: String,
}

#[cfg(test)]
mod tests {
    use concierge_core::ThinkingLevel;
    use serde_json::{Value, json};

    use super::{ClaudeOptions, CommandOption, FileMatch, ModelOption, Place};
    use crate::message::{RequestId, ServerFrame, Update};
    use crate::request::Request;
    use crate::response::Response;
    use crate::task::{Author, EntryKind, TaskState};

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn round_trip<T>(value: &T) -> Value
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_value(value).unwrap();
        let back: T = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(&back, value);
        json
    }

    fn options() -> ClaudeOptions {
        ClaudeOptions {
            models: vec![ModelOption {
                value: "opus".to_owned(),
                display_name: "Opus 5.5".to_owned(),
                description: "For complex work".to_owned(),
                thinking_levels: Some(vec![ThinkingLevel::High, ThinkingLevel::Max]),
                is_default: true,
                default_level: Some(ThinkingLevel::High),
            }],
            commands: vec![CommandOption {
                name: "compact".to_owned(),
                description: String::new(),
                argument_hint: String::new(),
                terminal_only: false,
            }],
        }
    }

    #[test]
    fn set_model_names_the_model_or_null_for_the_default() {
        let task = TASK.parse().unwrap();
        let picked = round_trip(&Request::SetModel {
            task,
            model: Some("opus".to_owned()),
        });
        let default = round_trip(&Request::SetModel { task, model: None });

        assert_eq!(
            picked,
            json!({"type": "set_model", "task": TASK, "model": "opus"})
        );
        assert_eq!(default["model"], Value::Null);
    }

    #[test]
    fn a_models_thinking_levels_are_claude_codes_words_and_unknown_ones_are_left_out() {
        let written = round_trip(&options());
        let read: ModelOption = serde_json::from_value(json!({
            "value": "opus",
            "thinking_levels": ["low", "ultra", "max"],
        }))
        .unwrap();
        let none: ModelOption =
            serde_json::from_value(json!({"value": "haiku", "thinking_levels": []})).unwrap();
        let older: ModelOption = serde_json::from_value(json!({"value": "opus"})).unwrap();

        assert_eq!(
            written["models"][0]["thinking_levels"],
            json!(["high", "max"])
        );
        assert_eq!(
            read.thinking_levels,
            Some(vec![ThinkingLevel::Low, ThinkingLevel::Max])
        );
        assert_eq!(none.thinking_levels, Some(Vec::new()));
        assert_eq!(older.thinking_levels, None);
    }

    #[test]
    fn a_model_says_whether_it_is_the_default_and_older_ones_read_as_not() {
        let written = round_trip(&options());
        let older: ModelOption = serde_json::from_value(json!({"value": "opus"})).unwrap();

        assert_eq!(written["models"][0]["is_default"], true);
        assert!(!older.is_default);
    }

    #[test]
    fn a_model_names_its_default_level_and_older_ones_name_none() {
        let written = round_trip(&options());
        let older: ModelOption = serde_json::from_value(json!({"value": "opus"})).unwrap();
        let unsaid = ModelOption {
            default_level: None,
            ..older.clone()
        };

        assert_eq!(written["models"][0]["default_level"], "high");
        assert_eq!(older.default_level, None);
        assert!(round_trip(&unsaid).get("default_level").is_none());
    }

    #[test]
    fn a_command_says_whether_it_only_works_in_the_terminal_and_older_ones_read_as_not() {
        let doctor = round_trip(&CommandOption {
            name: "doctor".to_owned(),
            description: String::new(),
            argument_hint: String::new(),
            terminal_only: true,
        });
        let older: CommandOption = serde_json::from_value(json!({"name": "compact"})).unwrap();

        assert_eq!(doctor["terminal_only"], true);
        assert!(!older.terminal_only);
    }

    #[test]
    fn a_commands_output_names_the_command_only_when_claude_code_did() {
        let named = round_trip(&EntryKind::CommandOutput {
            command: Some("mcp".to_owned()),
            text: "21 MCP server(s)".to_owned(),
        });
        let unnamed = round_trip(&EntryKind::CommandOutput {
            command: None,
            text: "Usage: 12%".to_owned(),
        });

        assert_eq!(
            named,
            json!({"type": "command_output", "command": "mcp", "text": "21 MCP server(s)"})
        );
        assert_eq!(
            unnamed,
            json!({"type": "command_output", "text": "Usage: 12%"})
        );
    }

    #[test]
    fn a_message_without_attachments_reads_as_having_none() {
        let request: Request =
            serde_json::from_value(json!({"type": "send_message", "task": TASK, "text": "hi"}))
                .unwrap();
        let with = round_trip(&Request::SendMessage {
            task: TASK.parse().unwrap(),
            text: "hi".to_owned(),
            attachments: vec!["/home/me/a.pdf".into()],
            without_unmapped: false,
        });

        assert!(
            matches!(request, Request::SendMessage { ref attachments, .. } if attachments.is_empty())
        );
        assert_eq!(with["attachments"], json!(["/home/me/a.pdf"]));
    }

    #[test]
    fn find_files_and_its_answer_round_trip() {
        let request = round_trip(&Request::FindFiles {
            task: TASK.parse().unwrap(),
            query: "rec".to_owned(),
            limit: 20,
        });
        let answer = round_trip(&Response::Files {
            files: vec![FileMatch {
                path: "/home/me/Taxes/receipt 1.pdf".into(),
                place: Place::Folder,
                shown: "receipt 1.pdf".to_owned(),
                mention: "\"/home/me/Taxes/receipt 1.pdf\"".to_owned(),
            }],
        });

        assert_eq!(request["type"], "find_files");
        assert_eq!(answer["files"][0]["place"], "folder");
    }

    #[test]
    fn options_arrive_as_an_update() {
        let update = round_trip(&ServerFrame::Update {
            subscription: RequestId(3),
            update: Update::OptionsChanged { options: options() },
        });

        assert_eq!(update["update"]["type"], "options_changed");
        assert_eq!(update["update"]["options"]["models"][0]["value"], "opus");
    }

    #[test]
    fn a_task_state_without_options_reads_as_offering_nothing() {
        let state = json!({
            "task": {
                "id": TASK, "title": null, "archived": false, "project": null,
                "folders": [], "access": "full_access", "approval_mode": "ask",
                "status": {"state": "idle"}, "created": 1, "last_activity": 1,
            },
            "last_entry": null, "partial": null, "prompts": [],
        });

        let state: TaskState = serde_json::from_value(state).unwrap();

        assert_eq!(state.options, ClaudeOptions::default());
        assert_eq!(state.task.model, None);
    }

    #[test]
    fn a_user_message_lists_its_attachments_and_leaves_them_out_when_none() {
        let with = round_trip(&EntryKind::Message {
            author: Author::User,
            text: "File these".to_owned(),
            attachments: vec!["/scratch/attachments/a.pdf".into()],
            mentions: Vec::new(),
            sender: None,
        });
        let without = round_trip(&EntryKind::Message {
            author: Author::Claude,
            text: "Done".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        });

        assert_eq!(with["attachments"], json!(["/scratch/attachments/a.pdf"]));
        assert!(without.get("attachments").is_none());
    }

    #[test]
    fn a_user_message_lists_what_it_mentions_and_one_from_before_mentions_none() {
        let message = EntryKind::Message {
            author: Author::User,
            text: "Read @notes.md".to_owned(),
            attachments: Vec::new(),
            mentions: vec!["/scratch/notes.md".into()],
            sender: None,
        };
        let with = round_trip(&message);
        let old: EntryKind = serde_json::from_value(
            json!({"type": "message", "author": "user", "text": "Read @notes.md"}),
        )
        .unwrap();

        assert_eq!(with["mentions"], json!(["/scratch/notes.md"]));
        assert_eq!(serde_json::from_value::<EntryKind>(with).unwrap(), message);
        assert!(matches!(old, EntryKind::Message { mentions, .. } if mentions.is_empty()));
    }

    #[test]
    fn a_model_change_is_a_history_entry() {
        let json = round_trip(&EntryKind::ModelChanged {
            model: Some("opus".to_owned()),
        });

        assert_eq!(json, json!({"type": "model_changed", "model": "opus"}));
    }

    #[test]
    fn a_thinking_level_change_is_a_history_entry() {
        let picked = round_trip(&EntryKind::ThinkingLevelChanged {
            level: Some(ThinkingLevel::Xhigh),
        });
        let default = round_trip(&EntryKind::ThinkingLevelChanged { level: None });

        assert_eq!(
            picked,
            json!({"type": "thinking_level_changed", "level": "xhigh"})
        );
        assert_eq!(default["level"], Value::Null);
    }

    #[test]
    fn set_thinking_level_names_the_level_or_null_for_the_default() {
        let task = TASK.parse().unwrap();
        let picked = round_trip(&Request::SetThinkingLevel {
            task,
            level: Some(ThinkingLevel::High),
        });
        let default = round_trip(&Request::SetThinkingLevel { task, level: None });
        let unknown = serde_json::from_value::<Request>(
            json!({"type": "set_thinking_level", "task": TASK, "level": "ultra"}),
        );

        assert_eq!(
            picked,
            json!({"type": "set_thinking_level", "task": TASK, "level": "high"})
        );
        assert_eq!(default["level"], Value::Null);
        assert!(unknown.is_err(), "{unknown:?}");
    }
}
