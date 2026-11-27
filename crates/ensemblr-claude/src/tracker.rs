//! What a `claude` offers the user, as Claude Code reports it: the models
//! it can switch to and the slash commands it runs.
//!
//! Claude Code lists both in its answer to the `initialize` handshake, with
//! a description for each. The turn's [`Init`] names the slash commands
//! again, built-ins like `compact` and `context` among them, which the
//! handshake leaves out; a `commands_changed` system message replaces the
//! handshake's list when plugins or skills change. Shapes checked against
//! Claude Code 2.1.292 (`tests/fixtures/session.jsonl`). Nothing here fails
//! on a missing or unknown field: an entry without a name is skipped.

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::{
    DEFAULT_EFFORT_KEY, Event, Init, ModelOption, SessionOptions, SlashCommand,
};
use serde::Deserialize;
use serde_json::Value;

/// Where the turn's [`Init`] names the commands whose UX is bound to the
/// local terminal. Claude Code 2.1.296 sends it there and nowhere else.
const TERMINAL_COMMANDS_KEY: &str = "terminal_slash_commands";

/// Where the handshake names the model a listed alias stands for, which
/// `get_settings`'s `applied` model names the same way.
const RESOLVED_MODEL_KEY: &str = "resolvedModel";

/// Follows what a session offers as Claude Code reports it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tracker {
    models: Vec<ModelOption>,
    /// The handshake's commands, or the latest `commands_changed` list.
    listed: Vec<SlashCommand>,
    /// The names the latest [`Init`] gave.
    named: Vec<String>,
    /// The commands the latest [`Init`] said only work in the terminal.
    terminal: Vec<String>,
    current: SessionOptions,
}

impl Tracker {
    /// Starts from the answer to the `initialize` handshake.
    pub(crate) fn from_handshake(answer: &Value) -> Self {
        let tracker = Self {
            models: entries(answer.get("models")),
            listed: entries(answer.get("commands")),
            ..Self::default()
        };
        tracker.settled()
    }

    /// What the session offers now.
    pub(crate) const fn options(&self) -> &SessionOptions {
        &self.current
    }

    /// Whether the latest command catalog offers the non-interactive goal command.
    pub(crate) fn offers_goal(&self) -> bool {
        self.listed.iter().any(|command| command.name == "goal")
            && !self.terminal.iter().any(|name| name == "goal")
    }

    /// Takes in the answer to `get_settings` from a session left at Claude
    /// Code's own effort: its `applied` effort is then Claude Code's
    /// default for the `applied` model, and each listed model that stands
    /// for that model is marked with it under [`DEFAULT_EFFORT_KEY`]. An
    /// answer without both, or with an effort this crate doesn't know,
    /// marks nothing.
    pub(crate) fn note_default_effort(&mut self, answer: &Value) {
        let applied = |key| {
            answer
                .pointer(&format!("/applied/{key}"))
                .and_then(Value::as_str)
        };
        let (Some(model), Some(effort)) = (applied("model"), applied("effort")) else {
            return;
        };
        if ThinkingLevel::from_word(effort).is_none() {
            return;
        }
        for listed in &mut self.models {
            if listed.extra.get(RESOLVED_MODEL_KEY).and_then(Value::as_str) == Some(model) {
                listed
                    .extra
                    .insert(DEFAULT_EFFORT_KEY.to_owned(), Value::from(effort));
            }
        }
        *self = std::mem::take(self).settled();
    }

    /// Takes in what `event` says about the commands, if anything.
    pub(crate) fn observe(&mut self, event: &Event) {
        match event {
            Event::Init(init) => {
                let terminal = terminal_commands(init);
                if init.slash_commands == self.named && terminal == self.terminal {
                    return;
                }
                self.named.clone_from(&init.slash_commands);
                self.terminal = terminal;
            }
            // One without a list says nothing this crate can read; the
            // commands stay as they were.
            Event::System(system)
                if system.subtype == "commands_changed"
                    && system.extra.get("commands").is_some_and(Value::is_array) =>
            {
                self.listed = entries(system.extra.get("commands"));
            }
            _ => return,
        }
        *self = std::mem::take(self).settled();
    }

    fn settled(self) -> Self {
        let mut commands: Vec<SlashCommand> = Vec::with_capacity(self.listed.len());
        for command in &self.listed {
            if !commands.iter().any(|known| known.name == command.name) {
                commands.push(command.clone());
            }
        }
        for name in &self.named {
            if !name.is_empty() && !commands.iter().any(|known| known.name == *name) {
                commands.push(SlashCommand {
                    name: name.clone(),
                    description: String::new(),
                    argument_hint: String::new(),
                    terminal_only: false,
                });
            }
        }
        for command in &mut commands {
            command.terminal_only = self.terminal.contains(&command.name);
        }
        let current = SessionOptions {
            models: self.models.clone(),
            commands,
        };
        Self { current, ..self }
    }
}

/// The names in `init`'s `terminal_slash_commands`; none when it has no
/// such list.
fn terminal_commands(init: &Init) -> Vec<String> {
    init.extra
        .get(TERMINAL_COMMANDS_KEY)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The entries of a JSON array that read as `T`; anything else, and every
/// entry that doesn't read, is left out.
fn entries<T: for<'de> Deserialize<'de>>(list: Option<&Value>) -> Vec<T> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| T::deserialize(entry).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ThinkingLevel;
    use ensemblr_harness::{Event, SlashCommand};
    use serde_json::{Value, json};

    use super::Tracker;
    use crate::incoming::{self, Incoming};

    const RECORDED: &str = include_str!("../tests/fixtures/session.jsonl");

    /// The recorded answer to the `initialize` handshake.
    fn handshake() -> Value {
        RECORDED
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|line| line["type"] == "control_response")
            .map(|line| line["response"]["response"].clone())
            .unwrap()
    }

    fn recorded_events(subtype: &str) -> Vec<Event> {
        RECORDED
            .lines()
            .filter(|line| line.contains(&format!("\"subtype\":\"{subtype}\"")))
            .filter_map(|line| match incoming::parse_line(line).unwrap() {
                Incoming::Event(event) => Some(*event),
                _ => None,
            })
            .collect()
    }

    fn names(tracker: &Tracker) -> Vec<&str> {
        tracker
            .options()
            .commands
            .iter()
            .map(|command| command.name.as_str())
            .collect()
    }

    /// A command-catalog refresh removes goal support even after Init named it.
    #[test]
    fn goal_support_follows_the_latest_command_catalog() {
        let mut tracker =
            Tracker::from_handshake(&serde_json::json!({"commands": [{"name":"goal"}]}));
        assert!(tracker.offers_goal());

        for line in [
            r#"{"type":"system","subtype":"init","session_id":"s","slash_commands":["goal"]}"#,
            r#"{"type":"system","subtype":"commands_changed","commands":[]}"#,
        ] {
            let Incoming::Event(event) = incoming::parse_line(line).unwrap() else {
                panic!("expected an event");
            };
            tracker.observe(&event);
        }

        assert!(!tracker.offers_goal());
    }

    #[test]
    fn the_handshake_lists_models_with_their_names_and_descriptions() {
        let tracker = Tracker::from_handshake(&handshake());
        let models = &tracker.options().models;

        let values: Vec<&str> = models.iter().map(|model| model.value.as_str()).collect();
        assert_eq!(values, ["default", "opus", "fable"]);
        assert_eq!(models[1].display_name, "Opus 5.5");
        assert_eq!(models[1].description, "For complex work and everyday tasks");
        assert_eq!(models[1].extra["resolvedModel"], "claude-opus-5-5");
    }

    /// Claude Code 2.1.304's answer to `get_settings` in a session on
    /// Claude Code's own model and effort, where the user's settings pick
    /// `xhigh` for Opus 5.5.
    #[test]
    fn the_applied_effort_is_the_default_of_every_model_that_stands_for_the_applied_one() {
        let mut tracker = Tracker::from_handshake(&handshake());

        tracker.note_default_effort(&json!({
            "effective": {"modelSettings": {"claude-opus-5-5": {"effortLevel": "xhigh"}}},
            "applied": {"model": "claude-opus-5-5", "effort": "xhigh", "advisor": null},
        }));

        let defaults: Vec<(&str, Option<ThinkingLevel>)> = tracker
            .options()
            .models
            .iter()
            .map(|model| (model.value.as_str(), model.default_level()))
            .collect();
        assert_eq!(
            defaults,
            [
                ("default", Some(ThinkingLevel::Xhigh)),
                ("opus", Some(ThinkingLevel::Xhigh)),
                ("fable", None),
            ]
        );
    }

    #[test]
    fn settings_without_a_known_applied_effort_mark_nothing() {
        for answer in [
            json!({"applied": {"model": "claude-opus-5-5", "effort": null}}),
            json!({"applied": {"model": "claude-opus-5-5", "effort": "ultra"}}),
            json!({"applied": {"effort": "high"}}),
            json!({}),
        ] {
            let mut tracker = Tracker::from_handshake(&handshake());
            tracker.note_default_effort(&answer);
            assert!(
                tracker
                    .options()
                    .models
                    .iter()
                    .all(|model| model.default_level().is_none()),
                "{answer}"
            );
        }
    }

    #[test]
    fn the_handshake_says_which_thinking_levels_each_model_offers() {
        let tracker = Tracker::from_handshake(&handshake());

        for model in &tracker.options().models {
            assert_eq!(
                model.thinking_levels(),
                Some(ThinkingLevel::ALL.to_vec()),
                "{}",
                model.value
            );
        }
    }

    #[test]
    fn thinking_levels_come_in_order_and_skip_words_this_crate_does_not_know() {
        let tracker = Tracker::from_handshake(&json!({
            "models": [
                {"value": "opus", "supportedEffortLevels": ["max", "ultra", "low", 3]},
                {"value": "haiku", "supportsEffort": false},
                {"value": "custom"},
            ],
        }));
        let models = &tracker.options().models;

        assert_eq!(
            models[0].thinking_levels(),
            Some(vec![ThinkingLevel::Low, ThinkingLevel::Max])
        );
        assert_eq!(models[1].thinking_levels(), Some(Vec::new()));
        assert_eq!(models[2].thinking_levels(), None);
    }

    #[test]
    fn the_handshake_lists_commands_with_their_descriptions() {
        let tracker = Tracker::from_handshake(&handshake());

        assert_eq!(
            tracker.options().commands,
            [SlashCommand {
                name: "example-skill".to_owned(),
                description: "An example skill".to_owned(),
                argument_hint: String::new(),
                terminal_only: false,
            }]
        );
    }

    #[test]
    fn built_ins_only_the_init_names_are_added_without_a_description() {
        let mut tracker = Tracker::from_handshake(&handshake());
        let init = recorded_events("init").remove(0);

        tracker.observe(&init);

        assert_eq!(names(&tracker), ["example-skill", "compact", "context"]);
        let compact = &tracker.options().commands[1];
        assert_eq!(compact.description, "");
        assert_eq!(
            tracker.options().commands[0].description,
            "An example skill"
        );
    }

    #[test]
    fn commands_changed_replaces_the_list_and_keeps_each_name_once() {
        let mut tracker = Tracker::from_handshake(&json!({
            "commands": [{"name": "gone", "description": "removed later"}],
        }));
        let init = recorded_events("init").remove(0);
        tracker.observe(&init);

        for changed in recorded_events("commands_changed") {
            tracker.observe(&changed);
        }

        assert_eq!(names(&tracker), ["example-skill", "compact", "context"]);
    }

    #[test]
    fn a_handshake_missing_or_malformed_fields_offers_what_it_can() {
        let empty = Tracker::from_handshake(&json!({}));
        let odd = Tracker::from_handshake(&json!({
            "models": [{"displayName": "no value"}, {"value": "haiku", "new": 1}, 7],
            "commands": "not a list",
        }));

        assert_eq!(empty.options(), &super::SessionOptions::default());
        assert_eq!(odd.options().models.len(), 1);
        assert_eq!(odd.options().models[0].value, "haiku");
        assert_eq!(odd.options().models[0].display_name, "");
        assert_eq!(odd.options().commands, []);
    }

    #[test]
    fn a_null_text_field_reads_as_empty_and_keeps_the_entry() {
        let tracker = Tracker::from_handshake(&json!({
            "models": [{"value": "opus", "displayName": null, "description": null}],
            "commands": [{"name": "review", "description": null, "argumentHint": null}],
        }));

        let model = &tracker.options().models[0];
        assert_eq!(
            (model.value.as_str(), model.display_name.as_str()),
            ("opus", "")
        );
        assert_eq!(model.description, "");
        assert_eq!(
            tracker.options().commands,
            [SlashCommand {
                name: "review".to_owned(),
                description: String::new(),
                argument_hint: String::new(),
                terminal_only: false,
            }]
        );
    }

    #[test]
    fn commands_changed_without_a_list_keeps_the_commands() {
        let mut tracker = Tracker::from_handshake(&handshake());
        let without_list = incoming::parse_line(
            r#"{"type":"system","subtype":"commands_changed","session_id":"s"}"#,
        )
        .unwrap();
        let Incoming::Event(without_list) = without_list else {
            panic!("not an event: {without_list:?}");
        };

        tracker.observe(&without_list);

        assert_eq!(names(&tracker), ["example-skill"]);
    }

    #[test]
    fn the_init_marks_the_commands_that_only_work_in_the_terminal() {
        let mut tracker = Tracker::from_handshake(&json!({
            "commands": [{"name": "review", "description": "Reviews a change"}],
        }));
        let init = incoming::parse_line(
            r#"{"type":"system","subtype":"init","session_id":"s","slash_commands":["review","doctor","color","mcp"],"terminal_slash_commands":["doctor","color","focus","reload-plugins"]}"#,
        )
        .unwrap();
        let Incoming::Event(init) = init else {
            panic!("not an event: {init:?}");
        };

        tracker.observe(&init);

        let terminal: Vec<(&str, bool)> = tracker
            .options()
            .commands
            .iter()
            .map(|command| (command.name.as_str(), command.terminal_only))
            .collect();
        assert_eq!(
            terminal,
            [
                ("review", false),
                ("doctor", true),
                ("color", true),
                ("mcp", false)
            ]
        );
    }
}
