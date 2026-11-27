//! What a Harness offers the user: the models it can switch to and the
//! slash commands it runs.
//!
//! Claude Code lists both in its answer to the `initialize` handshake, with
//! a description for each; the other Harnesses' crates fill the same types
//! from their own protocols. Nothing here fails on a missing or unknown
//! field: a text field that is `null` reads as empty, and fields this
//! crate doesn't read land in `extra`.

use ensemblr_base::ThinkingLevel;
pub use ensemblr_base::harness_activity::{GoalCapability, SessionCapabilities};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

/// The models and slash commands a session offers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionOptions {
    /// The models the user can switch to, in Claude Code's order. The first
    /// is usually `default`, Claude Code's own pick.
    pub models: Vec<ModelOption>,
    /// The slash commands and skills the user can run, each once. Those
    /// only the turn's [`Init`](crate::Init) names come last, without a description.
    pub commands: Vec<SlashCommand>,
}

/// A model the user can pick.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModelOption {
    /// What to pass to `--model` or `set_model`: an alias such as `opus`,
    /// or `default`.
    pub value: String,
    /// The name to show.
    #[serde(default, rename = "displayName", deserialize_with = "text")]
    pub display_name: String,
    /// A line about what it's for.
    #[serde(default, deserialize_with = "text")]
    pub description: String,
    /// Everything else Claude Code says about it, such as the model the
    /// alias resolves to and the effort levels it supports.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Where Claude Code lists a model's effort levels in the handshake.
const EFFORT_LEVELS_KEY: &str = "supportedEffortLevels";
/// Where Claude Code says whether a model takes an effort level at all.
const SUPPORTS_EFFORT_KEY: &str = "supportsEffort";
/// Where Claude Code says which model an alias stands for.
const RESOLVED_MODEL_KEY: &str = "resolvedModel";
/// Where Codex marks the model a thread that names none starts on.
const IS_DEFAULT_KEY: &str = "isDefault";
/// Where Codex names the effort it runs a model at when the thread names
/// none. The other Harnesses' crates write the level they learn there too.
pub const DEFAULT_EFFORT_KEY: &str = "defaultReasoningEffort";
/// The value Claude Code lists for its own pick.
const DEFAULT_VALUE: &str = "default";

/// The value of the model a session that names none runs on: the one
/// marked `isDefault`, else the first other model that stands for the same
/// model as Claude Code's `default`. `None` when the list says neither.
#[must_use]
pub fn default_model(models: &[ModelOption]) -> Option<&str> {
    if let Some(marked) = models
        .iter()
        .find(|model| model.extra.get(IS_DEFAULT_KEY) == Some(&Value::Bool(true)))
    {
        return Some(&marked.value);
    }
    let target = models
        .iter()
        .find(|model| model.value == DEFAULT_VALUE)
        .and_then(resolved_model)?;
    models
        .iter()
        .find(|model| model.value != DEFAULT_VALUE && resolved_model(model) == Some(target))
        .map(|model| model.value.as_str())
}

/// The model `model` stands for, when Claude Code says.
fn resolved_model(model: &ModelOption) -> Option<&str> {
    model.extra.get(RESOLVED_MODEL_KEY).and_then(Value::as_str)
}

impl ModelOption {
    /// The thinking levels the model offers, the quickest first: none when
    /// the handshake's `supportsEffort` is `false`, else those its
    /// `supportedEffortLevels` lists, leaving out a level this crate
    /// doesn't know. `None` when Claude Code said neither.
    #[must_use]
    pub fn thinking_levels(&self) -> Option<Vec<ThinkingLevel>> {
        if self.extra.get(SUPPORTS_EFFORT_KEY) == Some(&Value::Bool(false)) {
            return Some(Vec::new());
        }
        let listed: Vec<ThinkingLevel> = self
            .extra
            .get(EFFORT_LEVELS_KEY)?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(ThinkingLevel::from_word)
            .collect();
        Some(
            ThinkingLevel::ALL
                .into_iter()
                .filter(|level| listed.contains(level))
                .collect(),
        )
    }

    /// The thinking level the Harness runs the model at when the session
    /// names none, as its [`DEFAULT_EFFORT_KEY`] says. `None` when nothing
    /// says, or it says a level this crate doesn't know.
    #[must_use]
    pub fn default_level(&self) -> Option<ThinkingLevel> {
        self.extra
            .get(DEFAULT_EFFORT_KEY)
            .and_then(Value::as_str)
            .and_then(ThinkingLevel::from_word)
    }
}

/// A slash command or skill the user can run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SlashCommand {
    /// Its name, without the slash.
    pub name: String,
    /// What it does. Empty when Claude Code didn't say.
    #[serde(default, deserialize_with = "text")]
    pub description: String,
    /// What to type after it, such as `<file>`. Empty when it takes nothing
    /// or Claude Code didn't say.
    #[serde(default, rename = "argumentHint", deserialize_with = "text")]
    pub argument_hint: String,
    /// Whether it only works in Claude Code's interactive terminal, as the
    /// turn's [`Init`](crate::Init) says in `terminal_slash_commands`.
    #[serde(skip)]
    pub terminal_only: bool,
}

/// A text field that may be `null`, which reads as empty.
fn text<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Option::<String>::deserialize(deserializer).map(Option::unwrap_or_default)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ModelOption, default_model};

    fn listed(value: &str, extra: &serde_json::Value) -> ModelOption {
        ModelOption {
            value: value.to_owned(),
            display_name: String::new(),
            description: String::new(),
            extra: extra.as_object().cloned().unwrap_or_default(),
        }
    }

    #[test]
    fn claude_codes_default_is_the_model_it_resolves_to() {
        let models = [
            listed("default", &json!({"resolvedModel": "claude-opus-5-5"})),
            listed("fable", &json!({"resolvedModel": "claude-fable-5-1"})),
            listed("opus", &json!({"resolvedModel": "claude-opus-5-5"})),
        ];
        assert_eq!(default_model(&models), Some("opus"));
    }

    #[test]
    fn a_model_marked_as_the_default_is_the_default() {
        let models = [
            listed("gpt-6-luna", &json!({"isDefault": false})),
            listed("gpt-6.1-sol", &json!({"isDefault": true})),
        ];
        assert_eq!(default_model(&models), Some("gpt-6.1-sol"));
    }

    #[test]
    fn no_default_when_the_list_doesnt_say() {
        let unresolved = [
            listed("default", &json!({})),
            listed("opus", &json!({"resolvedModel": "claude-opus-5-5"})),
        ];
        assert_eq!(default_model(&unresolved), None);
        let unlisted = [
            listed("default", &json!({"resolvedModel": "claude-opus-4-1"})),
            listed("opus", &json!({"resolvedModel": "claude-opus-5-5"})),
        ];
        assert_eq!(default_model(&unlisted), None);
        assert_eq!(default_model(&[]), None);
    }

    #[test]
    fn a_models_default_level_is_the_known_level_its_harness_names() {
        use ensemblr_base::ThinkingLevel;
        let named = listed("gpt-6-sol", &json!({"defaultReasoningEffort": "xhigh"}));
        let unknown = listed("gpt-6-sol", &json!({"defaultReasoningEffort": "minimal"}));
        let unsaid = listed("opus", &json!({}));

        assert_eq!(named.default_level(), Some(ThinkingLevel::Xhigh));
        assert_eq!(unknown.default_level(), None);
        assert_eq!(unsaid.default_level(), None);
    }
}
