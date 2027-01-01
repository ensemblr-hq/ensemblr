//! The models and MCP servers a Muse process lists, as Claude Code's shapes.

use ensemblr_base::{ThinkingLevel, capitalised};
use ensemblr_harness::{
    DEFAULT_EFFORT_KEY, McpServerConfig, McpServerState, McpServerStatus, McpTool, ModelOption,
    SessionOptions,
};
use serde_json::{Map, Value};

/// Where [`ModelOption::thinking_levels`] reads a model's levels.
const EFFORT_LEVELS_KEY: &str = "supportedEffortLevels";

/// How the id of each of Muse's own models starts.
const ID_PREFIX: &str = "muse-";

/// `label` as people read it. Muse labels its coding models with their bare
/// ids, so `muse-spark-1.3-contributor` is "Spark 1.3 Contributor". The
/// pattern alone decides, so a model Muse adds needs no change here. A label
/// that isn't such an id stays as it is.
fn readable_name(label: &str) -> String {
    label
        .strip_prefix(ID_PREFIX)
        .filter(|rest| !rest.is_empty())
        .map_or_else(
            || label.to_owned(),
            |rest| {
                rest.split('-')
                    .map(capitalised)
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        )
}

/// The words of the efforts a `model/list` row offers, or `None` when Muse
/// says it doesn't know them.
fn efforts(model: &Value) -> Option<Vec<&str>> {
    match model.get("variants").and_then(Value::as_array) {
        Some(words) => Some(words.iter().filter_map(Value::as_str).collect()),
        None => model
            .get("reasoningEffortVariants")
            .and_then(Value::as_array)
            .filter(|tiers| !tiers.is_empty())
            .map(|tiers| {
                tiers
                    .iter()
                    .filter_map(|tier| tier.get("tier").and_then(Value::as_str))
                    .collect()
            }),
    }
}

/// One `model/list` row as a [`ModelOption`] whose value is the bare model
/// id, or `None` for a row without one.
fn model_option(model: &Value) -> Option<ModelOption> {
    let text = |name: &str| model.get(name).and_then(Value::as_str);
    let id = text("modelId")?;
    let mut extra = Map::new();
    if let Some(words) = efforts(model) {
        let levels = words
            .into_iter()
            .filter(|word| ThinkingLevel::from_word(word).is_some())
            .map(Value::from)
            .collect();
        extra.insert(EFFORT_LEVELS_KEY.to_owned(), Value::Array(levels));
    }
    for (from, to) in [
        ("defaultReasoningEffort", DEFAULT_EFFORT_KEY),
        ("isDefault", "isDefault"),
        ("contextLimit", "contextWindow"),
    ] {
        if let Some(value) = model.get(from).filter(|value| !value.is_null()) {
            extra.insert(to.to_owned(), value.clone());
        }
    }
    Some(ModelOption {
        value: id.to_owned(),
        display_name: readable_name(text("displayLabel").unwrap_or(id)),
        description: text("description").unwrap_or_default().to_owned(),
        extra,
    })
}

/// The models in `model/list`'s answer, the default marked `isDefault`.
/// Commands come later, from [`crate::skills::commands`].
pub(crate) fn models(answer: &Value) -> SessionOptions {
    SessionOptions {
        models: answer
            .get("models")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(model_option)
            .collect(),
        commands: Vec::new(),
    }
}

/// The state a server's inventory `word` names.
fn state(word: Option<&str>) -> McpServerState {
    match word {
        Some("connected") => McpServerState::Connected,
        Some("failed") => McpServerState::Failed,
        Some("needsAuth" | "authenticationRequired") => McpServerState::NeedsAuth,
        Some("starting" | "connecting" | "pending") | None => McpServerState::Pending,
        Some("disabled") => McpServerState::Disabled,
        Some(other) => McpServerState::Other(other.to_owned()),
    }
}

/// The servers in `mcpServer/readInventory`'s answer, in its order. Muse
/// says neither where a server is defined nor how it is reached.
pub(crate) fn mcp_status(answer: &Value) -> Vec<McpServerStatus> {
    let text = |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    answer
        .get("servers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|server| {
            Some(McpServerStatus {
                name: text(server, "name")?,
                state: state(server.get("state").and_then(Value::as_str)),
                error: text(server, "error"),
                error_code: None,
                scope: None,
                source: None,
                config: McpServerConfig::Other { kind: None },
                tools: server
                    .get("tools")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|name| McpTool {
                        name: name.to_owned(),
                        description: None,
                        read_only: false,
                        destructive: false,
                    })
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ThinkingLevel;
    use ensemblr_harness::{McpServerState, default_model};
    use serde_json::json;

    use super::{mcp_status, models};

    #[test]
    fn a_listed_model_keeps_its_levels_default_and_window() {
        let answer = json!({"providerId": "meta", "models": [
            {"modelId": "muse-ember-1.0", "displayLabel": "Muse Ember", "description": null,
             "contextLimit": 100_000, "isDefault": false,
             "variants": ["minimal", "low", "high"], "defaultReasoningEffort": "high"},
            {"modelId": "muse-spark-1.3", "displayLabel": "Muse Spark", "contextLimit": null,
             "isDefault": true, "variants": "unknown"},
        ]});

        let options = models(&answer);

        assert_eq!(default_model(&options.models), Some("muse-spark-1.3"));
        let ember = &options.models[0];
        assert_eq!(ember.value, "muse-ember-1.0");
        assert_eq!(ember.display_name, "Muse Ember");
        assert_eq!(ember.description, "");
        assert_eq!(
            ember.thinking_levels(),
            Some(vec![ThinkingLevel::Low, ThinkingLevel::High])
        );
        assert_eq!(ember.default_level(), Some(ThinkingLevel::High));
        assert_eq!(ember.extra["contextWindow"], 100_000);
        assert_eq!(options.models[1].thinking_levels(), None);
        assert!(!options.models[1].extra.contains_key("contextWindow"));
    }

    #[test]
    fn a_model_labelled_with_its_id_gets_a_readable_name() {
        let named = |model: serde_json::Value| {
            models(&json!({"models": [model]})).models[0]
                .display_name
                .clone()
        };
        let labelled = |id: &str| named(json!({"modelId": id, "displayLabel": id}));

        assert_eq!(labelled("muse-wonder-1.0"), "Wonder 1.0");
        assert_eq!(
            labelled("muse-spark-1.3-contributor"),
            "Spark 1.3 Contributor"
        );
        assert_eq!(labelled("muse-not-out-yet-12.5"), "Not Out Yet 12.5");
        assert_eq!(named(json!({"modelId": "muse-ember-1.1"})), "Ember 1.1");
        assert_eq!(labelled("other-model-2"), "other-model-2");
        assert_eq!(labelled("muse-"), "muse-");
        assert_eq!(
            named(json!({"modelId": "muse-image-2.0", "displayLabel": "Muse Image 2"})),
            "Muse Image 2"
        );
    }

    #[test]
    fn described_tiers_count_when_there_are_no_variants() {
        let answer = json!({"models": [
            {"modelId": "m", "reasoningEffortVariants": [{"tier": "medium"}]},
        ]});

        assert_eq!(
            models(&answer).models[0].thinking_levels(),
            Some(vec![ThinkingLevel::Medium])
        );
    }

    #[test]
    fn the_inventory_is_each_server_with_its_state_and_tools() {
        let servers = mcp_status(&json!({"servers": [
            {"name": "broken", "state": "failed", "tools": [], "error": "unavailable"},
            {"name": "ens", "state": "connected", "tools": ["ping"]},
            {"state": "connected"},
        ]}));

        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].state, McpServerState::Failed);
        assert_eq!(servers[0].error.as_deref(), Some("unavailable"));
        assert_eq!(servers[1].state, McpServerState::Connected);
        assert_eq!(servers[1].tools[0].name, "ping");
    }
}
