//! What Pi offers, as Claude Code's shapes: its models from
//! `get_available_models`, Anthropic's left out (ADR 0001, ADR 0089), and
//! its slash commands from `get_commands`.

use std::collections::HashMap;

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::{DEFAULT_EFFORT_KEY, ModelOption, SlashCommand};
use serde_json::{Map, Value};

/// Where [`ModelOption::thinking_levels`] reads a model's levels.
const EFFORT_LEVELS_KEY: &str = "supportedEffortLevels";

/// Where a model is marked as the one a session that names none runs on,
/// as Codex marks it.
const IS_DEFAULT_KEY: &str = "isDefault";

/// The thinking levels a reasoning model can offer, those Pi has that
/// Concierge's `ThinkingLevel` names. Pi also has `off` and `minimal`.
const REASONING_LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The levels a reasoning model takes only when its `thinkingLevelMap`
/// names them.
const EXTENDED_LEVELS: [&str; 2] = ["xhigh", "max"];

/// The command of Concierge's extension that has Pi read its sign-ins and
/// models again, which it does by itself only as it starts (ADR 0327).
pub(crate) const RELOAD_MODELS: &str = "concierge-reload-models";

/// The provider Pi signs in to Claude with.
const ANTHROPIC: &str = "anthropic";

/// The models Pi can run, as the user picks them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Models {
    /// Every model left once Anthropic's are gone, in Pi's order.
    pub(crate) options: Vec<ModelOption>,
    /// Each model's context window, by [`value`].
    pub(crate) windows: HashMap<String, u64>,
}

/// What names one of Pi's models: `<provider>/<id>`, which `--model` and
/// [`split`] take back. `None` for a record that isn't a model.
pub(crate) fn value(model: &Value) -> Option<String> {
    let provider = text(model, "provider")?;
    let id = text(model, "id")?;
    Some(format!("{provider}/{id}"))
}

/// The provider and model id of a [`value`], split at its first `/`.
pub(crate) fn split(value: &str) -> Option<(&str, &str)> {
    value
        .split_once('/')
        .filter(|(provider, id)| !provider.is_empty() && !id.is_empty())
}

/// Whether `model` is one of Anthropic's: served by the `anthropic`
/// provider, or a Claude model whoever serves it. Claude stays on `claude`
/// (ADR 0001).
pub(crate) fn is_anthropic(model: &Value) -> bool {
    let claude =
        |field| text(model, field).is_some_and(|name| name.to_lowercase().contains("claude"));
    text(model, "provider").as_deref() == Some(ANTHROPIC) || claude("id") || claude("name")
}

/// A model's context window, when Pi says one.
pub(crate) fn window(model: &Value) -> Option<u64> {
    model
        .get("contextWindow")
        .and_then(Value::as_u64)
        .filter(|window| *window > 0)
}

/// The models in `get_available_models`'s answer, Anthropic's left out.
/// Pi lists only models whose provider it has credentials for.
pub(crate) fn models(answer: &Value) -> Models {
    let mut models = Models::default();
    let listed = answer.get("models").and_then(Value::as_array);
    for model in listed.into_iter().flatten() {
        let Some(value) = value(model) else { continue };
        if is_anthropic(model) {
            continue;
        }
        if let Some(window) = window(model) {
            models.windows.insert(value.clone(), window);
        }
        let mut extra = Map::new();
        extra.insert(EFFORT_LEVELS_KEY.to_owned(), thinking_levels(model));
        for field in ["provider", "contextWindow"] {
            if let Some(field_value) = model.get(field) {
                extra.insert(field.to_owned(), field_value.clone());
            }
        }
        models.options.push(ModelOption {
            display_name: text(model, "name").unwrap_or_else(|| value.clone()),
            description: text(model, "provider").unwrap_or_default(),
            value,
            extra,
        });
    }
    models
}

/// `models` with Pi's defaults marked: `default`, the model a session that
/// names none runs on, as `isDefault`; and on each model that thinks,
/// `thinking`, the level Pi runs at when the session names none, fitted to
/// the model's levels. Either `None`, or a level Concierge has no
/// [`ThinkingLevel`] for (`off`, `minimal`), leaves its mark out.
pub(crate) fn with_defaults(
    models: Vec<ModelOption>,
    default: Option<&str>,
    thinking: Option<&str>,
) -> Vec<ModelOption> {
    let thinking = thinking.and_then(ThinkingLevel::from_word);
    models
        .into_iter()
        .map(|model| {
            let mut extra = model.extra.clone();
            if default == Some(model.value.as_str()) {
                extra.insert(IS_DEFAULT_KEY.to_owned(), Value::Bool(true));
            }
            let levels = model.thinking_levels().unwrap_or_default();
            if let Some(level) = thinking.and_then(|level| level.closest_supported(&levels)) {
                extra.insert(DEFAULT_EFFORT_KEY.to_owned(), Value::from(level.word()));
            }
            ModelOption { extra, ..model }
        })
        .collect()
}

/// The thinking levels `model` takes, as Pi's `getSupportedThinkingLevels`
/// reads them: none unless it reasons; then each level its
/// `thinkingLevelMap` doesn't map to `null`, with `xhigh` and `max` only
/// when it maps them.
fn thinking_levels(model: &Value) -> Value {
    if model.get("reasoning").and_then(Value::as_bool) != Some(true) {
        return Value::Array(Vec::new());
    }
    let map = model.get("thinkingLevelMap");
    let levels = REASONING_LEVELS
        .into_iter()
        .filter(|level| match map.and_then(|map| map.get(*level)) {
            Some(Value::Null) => false,
            Some(_) => true,
            None => !EXTENDED_LEVELS.contains(level),
        })
        .map(Value::from)
        .collect();
    Value::Array(levels)
}

/// Whether `get_commands`'s `answer` holds [`RELOAD_MODELS`] as an extension's
/// command. Pi would take it for a message to the model otherwise, as it would
/// a prompt template of that name.
pub(crate) fn reloads_models(answer: &Value) -> bool {
    let listed = answer.get("commands").and_then(Value::as_array);
    listed.into_iter().flatten().any(|command| {
        text(command, "name").as_deref() == Some(RELOAD_MODELS)
            && text(command, "source").as_deref() == Some("extension")
    })
}

/// The slash commands in `get_commands`'s `answer`: extensions' commands,
/// prompt templates and skills (`skill:<name>`), each once, without
/// [`RELOAD_MODELS`], which isn't the user's.
pub(crate) fn commands(answer: &Value) -> Vec<SlashCommand> {
    let mut commands: Vec<SlashCommand> = Vec::new();
    let listed = answer.get("commands").and_then(Value::as_array);
    for command in listed.into_iter().flatten() {
        let Some(name) =
            text(command, "name").filter(|name| !name.is_empty() && name != RELOAD_MODELS)
        else {
            continue;
        };
        if commands.iter().any(|known| known.name == name) {
            continue;
        }
        commands.push(SlashCommand {
            name,
            description: text(command, "description").unwrap_or_default(),
            argument_hint: String::new(),
            terminal_only: false,
        });
    }
    commands
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ThinkingLevel;
    use ensemblr_harness::ModelOption;
    use serde_json::json;

    use super::{commands, is_anthropic, models, reloads_models, split, value, with_defaults};

    /// Trimmed from Pi 1.3.0's answer, with an Anthropic model and a
    /// Claude model served elsewhere added.
    fn listed() -> serde_json::Value {
        json!({"models": [
            {"id": "gpt-6-luna", "name": "GPT-6 Luna", "provider": "openai-codex",
             "reasoning": true, "contextWindow": 272_000},
            {"id": "glm-5-2", "name": "GLM 5.2", "provider": "mistral", "reasoning": true,
             "thinkingLevelMap": {"off": "none", "minimal": null, "low": null, "medium": null,
                                  "high": "high", "xhigh": null, "max": "max"}},
            {"id": "gpt-6-sol", "name": "GPT-6 Sol", "provider": "openai-codex",
             "reasoning": true, "thinkingLevelMap": {"off": "none", "minimal": "low",
             "low": "low", "medium": "medium", "high": "high", "xhigh": "xhigh", "max": "max"}},
            {"id": "claude-sonnet-5", "name": "Claude Sonnet 5", "provider": "anthropic",
             "reasoning": true, "contextWindow": 1_000_000},
            {"id": "anthropic/claude-opus-5", "name": "Opus via a router", "provider": "openrouter",
             "reasoning": true},
            {"id": "devstral-medium-latest", "name": "Devstral Medium", "provider": "mistral",
             "reasoning": false, "contextWindow": 128_000},
            {"name": "no id"},
        ]})
    }

    #[test]
    fn models_leave_out_anthropics_and_offer_the_levels_pi_says_they_take() {
        let models = models(&listed());

        let values: Vec<&str> = models.options.iter().map(|m| m.value.as_str()).collect();
        assert_eq!(
            values,
            [
                "openai-codex/gpt-6-luna",
                "mistral/glm-5-2",
                "openai-codex/gpt-6-sol",
                "mistral/devstral-medium-latest"
            ]
        );
        assert_eq!(models.options[0].display_name, "GPT-6 Luna");
        assert_eq!(models.options[0].description, "openai-codex");
        assert_eq!(
            models.options[0].thinking_levels(),
            Some(vec![
                ThinkingLevel::Low,
                ThinkingLevel::Medium,
                ThinkingLevel::High
            ])
        );
        assert_eq!(
            models.options[1].thinking_levels(),
            Some(vec![ThinkingLevel::High, ThinkingLevel::Max])
        );
        assert_eq!(
            models.options[2].thinking_levels(),
            Some(ThinkingLevel::ALL.to_vec())
        );
        assert_eq!(models.options[3].thinking_levels(), Some(Vec::new()));
        assert_eq!(models.windows["mistral/devstral-medium-latest"], 128_000);
        assert!(!models.windows.contains_key("anthropic/claude-sonnet-5"));
    }

    #[test]
    fn the_default_model_is_marked_and_each_thinking_model_gets_the_level_fitted_to_it() {
        let marked = with_defaults(
            models(&listed()).options,
            Some("mistral/glm-5-2"),
            Some("medium"),
        );

        let defaults: Vec<(&str, Option<ThinkingLevel>)> = marked
            .iter()
            .filter(|model| model.extra.get("isDefault") == Some(&json!(true)))
            .map(|model| (model.value.as_str(), model.default_level()))
            .collect();
        assert_eq!(defaults, [("mistral/glm-5-2", Some(ThinkingLevel::High))]);
        let levels: Vec<Option<ThinkingLevel>> =
            marked.iter().map(ModelOption::default_level).collect();
        assert_eq!(
            levels,
            [
                Some(ThinkingLevel::Medium),
                Some(ThinkingLevel::High),
                Some(ThinkingLevel::Medium),
                None
            ]
        );
    }

    #[test]
    fn nothing_is_marked_without_a_default_or_for_a_level_concierge_has_no_name_for() {
        let unmarked = with_defaults(models(&listed()).options, None, Some("minimal"));

        assert_eq!(unmarked, models(&listed()).options);
    }

    #[test]
    fn a_model_is_anthropics_by_its_provider_or_its_name() {
        assert!(is_anthropic(&json!({"provider": "anthropic", "id": "x"})));
        assert!(is_anthropic(
            &json!({"provider": "bedrock", "id": "us.anthropic.Claude-x"})
        ));
        assert!(is_anthropic(
            &json!({"provider": "p", "id": "x", "name": "CLAUDE"})
        ));
        assert!(!is_anthropic(
            &json!({"provider": "mistral", "id": "codestral"})
        ));
    }

    #[test]
    fn a_models_value_splits_back_at_its_first_slash() {
        let model = json!({"provider": "openrouter", "id": "mistralai/devstral"});
        let named = value(&model).unwrap();

        assert_eq!(named, "openrouter/mistralai/devstral");
        assert_eq!(split(&named), Some(("openrouter", "mistralai/devstral")));
        assert_eq!(split("no-slash"), None);
        assert_eq!(split("/id"), None);
    }

    #[test]
    fn only_an_extensions_command_reads_the_models_again() {
        let listing = |source: &str| json!({"commands": [{"name": "concierge-reload-models", "source": source}]});

        assert!(reloads_models(&listing("extension")));
        assert!(!reloads_models(&listing("prompt")));
        assert!(!reloads_models(&json!({"commands": []})));
    }

    #[test]
    fn commands_are_listed_once_each() {
        let answer = json!({"commands": [
            {"name": "claude-bridge", "description": "Show what claude-bridge loaded", "source": "extension"},
            {"name": "skill:code-review", "description": "Reviews code", "source": "skill"},
            {"name": "claude-bridge", "source": "extension"},
            {"name": "", "source": "prompt"},
            {"name": "concierge-reload-models", "source": "extension"},
        ]});

        let commands = commands(&answer);

        let names: Vec<&str> = commands.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["claude-bridge", "skill:code-review"]);
        assert_eq!(commands[1].description, "Reviews code");
    }
}
