//! Each Harness's models and slash commands (Concierge ADR 0091, 0094):
//! read from what a Harness offers ([`SessionOptions`]), probed in the home
//! directory before any Session runs, and kept in the `harness_catalogue`
//! table so the next run offers them before its probe answers.

use ensemblr_core::HarnessId;
use ensemblr_core::catalogue::{ANTHROPIC, META, ModelEntry, OPENAI};
use ensemblr_fake_harness::FakeConfig;
use ensemblr_harness::{
    Backend, ModelOption, Session, SessionOptions, SessionStart, SpawnSettings, StartError,
    context_window, default_model,
};
use ensemblr_protocol::SlashCommandInfo;
use rusqlite::params;
use serde_json::{Value, json};

use super::HarnessBackend;
use crate::shared::Shared;
use crate::store::StoreError;

/// Where Claude Code says which model an alias stands for.
const RESOLVED_MODEL: &str = "resolvedModel";

/// The provider the fake's models are listed under.
const FAKE_PROVIDER: &str = "fake";

/// The models `options` lists, as `harness` offers them.
pub(super) fn entries(harness: HarnessId, options: &SessionOptions) -> Vec<ModelEntry> {
    let default = default_model(&options.models);
    options
        .models
        .iter()
        .map(|option| ModelEntry {
            id: option.value.clone(),
            harness,
            provider: provider(harness, option),
            display_name: if option.display_name.is_empty() {
                option.value.clone()
            } else {
                option.display_name.clone()
            },
            levels: option.thinking_levels().unwrap_or_default(),
            default_level: option.default_level(),
            is_default: default == Some(option.value.as_str()),
            context_window: window(harness, option),
        })
        .collect()
}

/// A model's provider: `anthropic` for Claude Code, `openai` for Codex,
/// `meta` for Muse Code, the one Pi names for Pi's.
fn provider(harness: HarnessId, option: &ModelOption) -> String {
    match harness {
        HarnessId::ClaudeCode => ANTHROPIC.to_owned(),
        HarnessId::Codex => OPENAI.to_owned(),
        HarnessId::Pi => option
            .extra
            .get("provider")
            .and_then(Value::as_str)
            .or_else(|| option.value.split_once('/').map(|(provider, _)| provider))
            .unwrap_or_default()
            .to_owned(),
        HarnessId::Muse => META.to_owned(),
        HarnessId::Fake => FAKE_PROVIDER.to_owned(),
    }
}

/// A model's context window: Claude Code's from the model an alias stands
/// for, Pi's and Muse Code's as they say; Codex says none before a turn.
fn window(harness: HarnessId, option: &ModelOption) -> Option<u64> {
    match harness {
        HarnessId::ClaudeCode => {
            let model = option
                .extra
                .get(RESOLVED_MODEL)
                .and_then(Value::as_str)
                .unwrap_or(&option.value);
            Some(context_window(model))
        }
        HarnessId::Pi | HarnessId::Muse => {
            option.extra.get("contextWindow").and_then(Value::as_u64)
        }
        HarnessId::Codex | HarnessId::Fake => None,
    }
}

/// The fake's models: one per script, `fake/<script>`, the first its
/// default.
pub(super) fn fake_entries(config: &FakeConfig) -> Vec<ModelEntry> {
    config
        .scripts
        .keys()
        .enumerate()
        .map(|(index, name)| ModelEntry {
            id: format!("{}/{name}", HarnessId::Fake.word()),
            harness: HarnessId::Fake,
            provider: FAKE_PROVIDER.to_owned(),
            display_name: name.clone(),
            levels: Vec::new(),
            default_level: None,
            is_default: index == 0,
            context_window: None,
        })
        .collect()
}

/// The models a fresh report's `options` list, keeping what `earlier` said
/// of the defaults when the report says nothing of them (Concierge ADR 0094):
/// a live session's report doesn't always name the default model or its
/// level. An earlier level counts only while the model still offers it, or
/// lists no levels at all; a report that withdraws effort support drops it.
pub(super) fn keeping_defaults(
    earlier: &[ModelEntry],
    harness: HarnessId,
    options: &SessionOptions,
) -> Vec<ModelEntry> {
    let fresh = entries(harness, options);
    let names_a_default = fresh.iter().any(|entry| entry.is_default);
    fresh
        .into_iter()
        .zip(&options.models)
        .map(|(mut entry, option)| {
            if let Some(before) = earlier.iter().find(|before| before.id == entry.id) {
                let offered = option.thinking_levels();
                entry.is_default |= !names_a_default && before.is_default;
                entry.default_level = entry.default_level.or_else(|| {
                    before.default_level.filter(|level| {
                        offered.as_ref().is_none_or(|levels| levels.contains(level))
                    })
                });
            }
            entry
        })
        .collect()
}

/// Asks `backend` which models it offers, in `settings`' directory, without
/// sending a message: Codex, Pi and Muse Code list them, Claude Code answers
/// its handshake with them.
pub(super) async fn offered(
    backend: &HarnessBackend,
    settings: &SpawnSettings,
) -> Result<SessionOptions, StartError> {
    match backend {
        HarnessBackend::ClaudeCode(claude) => {
            let mut session = claude.start(settings, SessionStart::new_session()).await?;
            let options = session.options().clone();
            if let Err(error) = session.stop().await {
                tracing::debug!(%error, "the catalogue's claude didn't stop cleanly");
            }
            Ok(options)
        }
        HarnessBackend::Codex(codex) => codex.offered_with(settings).await,
        HarnessBackend::Pi(pi) => pi.offered_with(settings).await,
        HarnessBackend::Muse(muse) => muse.offered_with(settings).await,
        HarnessBackend::Fake(_) => Ok(SessionOptions::default()),
    }
}

/// One Harness's models and slash commands, as the last run kept them.
pub(super) type Kept = (HarnessId, Vec<ModelEntry>, Vec<SlashCommandInfo>);

/// Every Harness's models and slash commands as the last run kept them.
pub(super) fn restore(shared: &Shared) -> Vec<Kept> {
    let read = shared.state.store().read(|sql| {
        let mut rows = sql.prepare("SELECT harness, models, commands FROM harness_catalogue")?;
        let kept = rows
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(kept)
    });
    match read {
        Ok(rows) => rows
            .into_iter()
            .filter_map(|(word, models, commands)| {
                let harness = HarnessId::ALL.into_iter().find(|h| h.word() == word)?;
                let models = serde_json::from_str(&models)
                    .inspect_err(
                        |error| tracing::warn!(%error, %word, "a kept catalogue doesn't read"),
                    )
                    .ok()?;
                // Commands that don't read cost only the draft's `/` list.
                let commands = serde_json::from_str(&commands).unwrap_or_default();
                Some((harness, models, commands))
            })
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the kept catalogue");
            Vec::new()
        }
    }
}

/// The slash commands `options` lists, as a Session's detail shows them.
pub(crate) fn commands(options: &SessionOptions) -> Vec<SlashCommandInfo> {
    options
        .commands
        .iter()
        .map(|command| SlashCommandInfo {
            name: command.name.clone(),
            description: command.description.clone(),
        })
        .collect()
}

/// Keeps `harness`'s `models` and slash commands for the next run.
pub(super) fn save(
    shared: &Shared,
    harness: HarnessId,
    models: &[ModelEntry],
    options: &SessionOptions,
) {
    let saved = encode(models, options).and_then(|(models, commands)| {
        let at = crate::control::dispatch::spend::now();
        shared.state.store().local(|sql| {
            sql.execute(
                "INSERT INTO harness_catalogue (harness, models, commands, probed_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (harness) DO UPDATE SET models = excluded.models,
                     commands = excluded.commands, probed_at = excluded.probed_at",
                params![harness.word(), models, commands, at],
            )?;
            Ok(())
        })
    });
    if let Err(error) = saved {
        tracing::warn!(%error, harness = harness.word(), "couldn't keep a Harness's catalogue");
    }
}

fn encode(models: &[ModelEntry], options: &SessionOptions) -> Result<(String, String), StoreError> {
    let commands: Vec<Value> = options
        .commands
        .iter()
        .map(|command| {
            json!({
                "name": command.name,
                "description": command.description,
                "argumentHint": command.argument_hint,
            })
        })
        .collect();
    let encode = |error: serde_json::Error| StoreError::Encode(error.to_string());
    Ok((
        serde_json::to_string(models).map_err(encode)?,
        serde_json::to_string(&commands).map_err(encode)?,
    ))
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ThinkingLevel;
    use ensemblr_core::HarnessId;
    use ensemblr_harness::{ModelOption, SessionOptions};
    use serde_json::{Map, Value, json};

    use super::{entries, keeping_defaults};

    /// A model `value` as a Harness lists it, with `extra`'s fields beside
    /// its id.
    fn option(value: &str, extra: &Value) -> ModelOption {
        ModelOption {
            value: value.to_owned(),
            display_name: String::new(),
            description: String::new(),
            extra: extra.as_object().cloned().unwrap_or_else(Map::new),
        }
    }

    #[test]
    fn each_harness_lists_its_models_under_its_provider_with_their_ladders() {
        let claude = SessionOptions {
            models: vec![
                option("default", &json!({"resolvedModel": "claude-opus-5"})),
                option(
                    "opus",
                    &json!({"resolvedModel": "claude-opus-5", "supportedEffortLevels": ["low", "high"]}),
                ),
            ],
            commands: Vec::new(),
        };
        let pi = SessionOptions {
            models: vec![option(
                "mistral/devstral",
                &json!({"provider": "mistral", "contextWindow": 256_000, "isDefault": true}),
            )],
            commands: Vec::new(),
        };

        let claude = entries(HarnessId::ClaudeCode, &claude);
        let pi = entries(HarnessId::Pi, &pi);

        assert_eq!(claude[1].provider, "anthropic");
        assert_eq!(claude[1].display_name, "opus");
        assert_eq!(claude[1].levels, [ThinkingLevel::Low, ThinkingLevel::High]);
        assert!(claude[1].is_default && !claude[0].is_default);
        assert!(claude[1].context_window.is_some());
        assert_eq!(pi[0].provider, "mistral");
        assert_eq!(pi[0].context_window, Some(256_000));
        assert!(pi[0].is_default);
        let codex = entries(
            HarnessId::Codex,
            &SessionOptions {
                models: vec![option("gpt-6", &json!({}))],
                commands: Vec::new(),
            },
        );
        assert_eq!(codex[0].provider, "openai");
    }

    #[test]
    fn a_report_that_names_no_default_keeps_the_earlier_ones() {
        let options = |extra: &Value| SessionOptions {
            models: vec![option("gpt-6", extra), option("gpt-6-mini", &json!({}))],
            commands: Vec::new(),
        };
        let earlier = entries(
            HarnessId::Codex,
            &options(&json!({"isDefault": true, "defaultReasoningEffort": "high"})),
        );

        let kept = keeping_defaults(&earlier, HarnessId::Codex, &options(&json!({})));

        assert!(kept[0].is_default);
        assert_eq!(kept[0].default_level, Some(ThinkingLevel::High));
        assert!(!kept[1].is_default);
    }

    #[test]
    fn a_default_level_the_model_no_longer_offers_is_dropped() {
        let options = |extra: &Value| SessionOptions {
            models: vec![option("opus", extra)],
            commands: Vec::new(),
        };
        let earlier = entries(
            HarnessId::ClaudeCode,
            &options(&json!({
                "supportedEffortLevels": ["low", "high"],
                "defaultReasoningEffort": "high",
            })),
        );
        assert_eq!(earlier[0].default_level, Some(ThinkingLevel::High));

        let kept = keeping_defaults(
            &earlier,
            HarnessId::ClaudeCode,
            &options(&json!({"supportedEffortLevels": ["low"]})),
        );

        assert_eq!(kept[0].default_level, None);
    }

    #[test]
    fn a_withdrawn_effort_support_drops_the_default_level_for_good() {
        let options = |extra: &Value| SessionOptions {
            models: vec![option("opus", extra)],
            commands: Vec::new(),
        };
        let offers_high = options(&json!({"supportedEffortLevels": ["low", "high"]}));
        let earlier = entries(
            HarnessId::ClaudeCode,
            &options(&json!({
                "supportedEffortLevels": ["low", "high"],
                "defaultReasoningEffort": "high",
            })),
        );

        for withdrawal in [
            json!({"supportsEffort": false}),
            json!({"supportedEffortLevels": []}),
        ] {
            let withdrawn =
                keeping_defaults(&earlier, HarnessId::ClaudeCode, &options(&withdrawal));
            let again = keeping_defaults(&withdrawn, HarnessId::ClaudeCode, &offers_high);

            assert_eq!(withdrawn[0].default_level, None, "{withdrawal}");
            assert_eq!(again[0].default_level, None, "{withdrawal}");
        }
    }
}
