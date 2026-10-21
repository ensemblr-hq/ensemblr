//! What a Harness offers the user: the models it can switch to and the
//! slash commands it runs.
//!
//! Claude Code lists both in its answer to the `initialize` handshake, with
//! a description for each; the other Harnesses' crates fill the same types
//! from their own protocols. Nothing here fails on a missing or unknown
//! field: a text field that is `null` reads as empty, and fields this
//! crate doesn't read land in `extra`.

use concierge_core::ThinkingLevel;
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
