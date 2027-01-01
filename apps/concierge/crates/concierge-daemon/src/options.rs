//! What the user's `claude` offers the composer: its models and slash
//! commands, as Claude Code's `initialize` handshake lists them (ADR 0026).
//!
//! Each Task follows its own `claude` once one ran in this daemon. Until
//! then it shows the latest any `claude` reported, which the warm spare's
//! handshake usually supplies before the first message.

use concierge_core::{Model, ThinkingLevel};
use concierge_protocol::{ClaudeOptions, CommandOption, Failure, FailureKind, ModelOption};
use ensemblr_harness::{ModelOption as SessionModel, SessionOptions, default_model};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::store::StoreHandle;

/// The meta key of the models the latest `claude` offered. They are a
/// cache for the next start, not history, so they live in the store's meta
/// table like the defaults (ADR 0040).
pub(crate) const CACHE_KEY: &str = "offered_models";

/// The meta key of the models the latest `codex` offered, kept apart from
/// Claude Code's so neither Harness's list replaces the other's (ADR 0087).
pub(crate) const CODEX_CACHE_KEY: &str = "offered_models_codex";

/// The meta key of the models the latest `pi` offered, kept apart from the
/// others' for the same reason (ADR 0089).
pub(crate) const PI_CACHE_KEY: &str = "offered_models_pi";

/// The meta key of the models the latest `muse` offered, kept apart from the
/// others' for the same reason.
pub(crate) const MUSE_CACHE_KEY: &str = "offered_models_muse";

/// The latest options any `claude` reported, for Tasks whose own hasn't
/// run yet.
///
/// A daemon that has just started hasn't heard from any `claude`, so the
/// first Task and the warm spare would start unfitted to what `claude`
/// offers. The models are kept in the store to seed this at the next start.
#[derive(Debug)]
pub(crate) struct Offered {
    latest: watch::Sender<ClaudeOptions>,
    /// Every model value the latest `claude` listed, the older versions
    /// [`from_session`] leaves out of `latest` included. A saved default
    /// model is still on offer while it is here.
    values: Mutex<Vec<String>>,
    /// When the last listing that read the models started (ADR 0327). A
    /// process older than that knows an older list. Held while a listing or a
    /// report is taken in, so neither lands between the other's two steps.
    listed: Mutex<Option<Instant>>,
    /// Where the models are kept for the next start, if anywhere.
    cache: Option<Arc<Cache>>,
}

/// What [`Offered`] keeps in the store.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Cached {
    models: Vec<ModelOption>,
    values: Vec<String>,
}

/// The store's copy of what was offered, written by one task at a time.
#[derive(Debug)]
struct Cache {
    store: StoreHandle,
    /// The meta key it lives under.
    key: &'static str,
    /// The latest copy, as JSON.
    latest: Mutex<String>,
    /// The copy last written, held while one is being written.
    written: tokio::sync::Mutex<String>,
}

impl Default for Offered {
    /// What no Harness has reported to yet, kept nowhere.
    fn default() -> Self {
        Self {
            latest: watch::Sender::new(ClaudeOptions::default()),
            values: Mutex::default(),
            listed: Mutex::default(),
            cache: None,
        }
    }
}

impl Offered {
    /// An `Offered` that starts from what the store holds under `key`, if
    /// it can read it, and keeps the store current. An unreadable copy is
    /// ignored.
    pub(crate) fn cached(store: StoreHandle, key: &'static str) -> Self {
        let seed = match store.meta_now(key) {
            Ok(Some(json)) => serde_json::from_str::<Cached>(&json)
                .inspect_err(|error| {
                    tracing::warn!(%error, "ignoring the cached list of offered models: it can't be read");
                })
                .ok(),
            Ok(None) => None,
            Err(error) => {
                tracing::warn!(%error, "ignoring the cached list of offered models: the store can't be read");
                None
            }
        }
        .unwrap_or_default();
        let json = to_json(&seed);
        Self {
            latest: watch::Sender::new(ClaudeOptions {
                models: seed.models,
                commands: Vec::new(),
            }),
            values: Mutex::new(seed.values),
            listed: Mutex::default(),
            cache: Some(Arc::new(Cache {
                store,
                key,
                latest: Mutex::new(json.clone()),
                written: tokio::sync::Mutex::new(json),
            })),
        }
    }

    /// Records what a process that started at `started` reported, `session`,
    /// with what earlier reports said of the Harness's defaults where this one
    /// doesn't (see [`with_defaults`]). One older than the last listing knows
    /// an older list, so it changes nothing. Watchers hear only of a change.
    /// Returns whether the models changed.
    pub(crate) fn report(&self, session: &SessionOptions, started: Instant) -> bool {
        self.take_unless_older(session, started, false)
    }

    /// Records what a listing that started at `started` read, as
    /// [`Offered::report`] does. Watchers hear of it even when it changed
    /// nothing, since a Task may show the older list of its own process. Of two
    /// listings that overlap, the one that started last stands. Returns whether
    /// the models changed.
    pub(crate) fn list(&self, session: &SessionOptions, started: Instant) -> bool {
        self.take_unless_older(session, started, true)
    }

    /// Takes in `session`, which a process that started at `started` reported
    /// or, with `listing`, a listing read, unless a newer listing was taken in
    /// before. None is taken in between the two steps. Returns whether the
    /// models changed.
    fn take_unless_older(&self, session: &SessionOptions, started: Instant, listing: bool) -> bool {
        let mut listed = self.last_listed();
        if is_older(started, *listed) {
            return false;
        }
        if listing {
            *listed = Some(started);
        }
        self.take(session, listing)
    }

    /// What a process that started at `started` and reported `session` offers
    /// now: its own commands, and the models of the last listing when that is
    /// newer than the process (ADR 0327) or the process couldn't list any. One
    /// pinned to a model or level doesn't say the Harness's defaults; what
    /// others said fills them in (ADR 0094).
    pub(crate) fn current(&self, session: &SessionOptions, started: Instant) -> ClaudeOptions {
        let own = from_session(session);
        if session.models.is_empty() || self.listed_after(started) {
            ClaudeOptions {
                models: self.models(),
                ..own
            }
        } else {
            with_defaults(own, &self.models())
        }
    }

    /// Whether the models were listed within the last `span`.
    pub(crate) fn listed_within(&self, span: Duration) -> bool {
        self.last_listed()
            .is_some_and(|listed| listed.elapsed() < span)
    }

    /// Whether the models were listed after a process that started at
    /// `started`, which then knows an older list.
    pub(crate) fn listed_after(&self, started: Instant) -> bool {
        is_older(started, *self.last_listed())
    }

    /// Locks and returns when the last listing started.
    fn last_listed(&self) -> MutexGuard<'_, Option<Instant>> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes `session`'s options as the latest, and tells watchers when they
    /// differ or `tell` says so. One that couldn't list its models changes only
    /// the commands. Returns whether the models changed.
    fn take(&self, session: &SessionOptions, tell: bool) -> bool {
        let reported = from_session(session);
        if session.models.is_empty() {
            self.latest.send_if_modified(|latest| {
                let changed = latest.commands != reported.commands;
                latest.commands = reported.commands;
                changed || tell
            });
            return false;
        }
        let options = with_defaults(reported, &self.models());
        let values: Vec<String> = session
            .models
            .iter()
            .map(|model| model.value.clone())
            .collect();
        self.keep(&Cached {
            models: options.models.clone(),
            values: values.clone(),
        });
        *self.values.lock().unwrap_or_else(PoisonError::into_inner) = values;
        let mut models_changed = false;
        self.latest.send_if_modified(|latest| {
            models_changed = latest.models != options.models;
            let changed = *latest != options;
            *latest = options;
            changed || tell
        });
        models_changed
    }

    /// Has the store keep `now`, unless it already does.
    fn keep(&self, now: &Cached) {
        let Some(cache) = &self.cache else {
            return;
        };
        let json = to_json(now);
        {
            let mut latest = cache.latest.lock().unwrap_or_else(PoisonError::into_inner);
            if *latest == json {
                return;
            }
            *latest = json;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let cache = Arc::clone(cache);
        runtime.spawn(async move {
            // Whichever write runs last writes the newest copy, so two
            // reports in quick succession can't leave the older one stored.
            let mut written = cache.written.lock().await;
            let json = cache
                .latest
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if *written == json {
                return;
            }
            match cache
                .store
                .append_with_meta(Vec::new(), vec![(cache.key.to_owned(), json.clone())])
                .await
            {
                Ok(_) => *written = json,
                Err(error) => {
                    tracing::warn!(%error, "couldn't keep the list of offered models for the next start");
                    // Back to what the store holds, so the next report
                    // tries again even when it offers the same models.
                    written
                        .clone_into(&mut cache.latest.lock().unwrap_or_else(PoisonError::into_inner));
                }
            }
        });
    }

    /// The models offered now: empty until a `claude` has started, or the
    /// store has a list from the last run.
    pub(crate) fn models(&self) -> Vec<ModelOption> {
        self.latest.borrow().models.clone()
    }

    /// Every model value the latest `claude` listed, not only the newest of
    /// each family: empty until a `claude` has started or the store has a
    /// list from the last run.
    pub(crate) fn values(&self) -> Vec<String> {
        self.values
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Hears of every later change.
    pub(crate) fn watch(&self) -> watch::Receiver<ClaudeOptions> {
        self.latest.subscribe()
    }
}

/// `value` as JSON. `Cached` is plain data, so this can't fail.
fn to_json(value: &Cached) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The model value Claude Code lists for its own pick. Picking it is
/// picking no model.
const DEFAULT_MODEL: &str = "default";

/// What the "Default" row [`with_defaults`] adds is called.
const DEFAULT_ROW_NAME: &str = "Default";

/// The model a client picked, as the Task keeps it: `None`, and Claude
/// Code's `default`, leave the pick to Claude Code.
pub(crate) fn chosen_model(model: Option<String>) -> Result<Option<Model>, Failure> {
    model
        .filter(|name| name != DEFAULT_MODEL)
        .map(|name| {
            Model::new(name)
                .map_err(|invalid| Failure::new(FailureKind::InvalidRequest, invalid.to_string()))
        })
        .transpose()
}

/// Whether a process or listing that started at `started` knows an older list
/// than the listing that started at `listed`, if there was one.
fn is_older(started: Instant, listed: Option<Instant>) -> bool {
    listed.is_some_and(|listed| started < listed)
}

/// What a session offers, as clients see it: Claude Code's own pick and
/// the newest model of each family, not every older version it lists, the
/// one a Task that names none runs on marked, and each model's default
/// thinking level where the Harness said it.
pub(crate) fn from_session(options: &SessionOptions) -> ClaudeOptions {
    let default = default_model(&options.models);
    ClaudeOptions {
        models: newest_of_each_family(&options.models, default)
            .into_iter()
            .map(|model| ModelOption {
                value: model.value.clone(),
                display_name: model.display_name.clone(),
                description: model.description.clone(),
                thinking_levels: model.thinking_levels(),
                is_default: default == Some(model.value.as_str()),
                default_level: model.default_level(),
            })
            .collect(),
        commands: options
            .commands
            .iter()
            .map(|command| CommandOption {
                name: command.name.clone(),
                description: command.description.clone(),
                argument_hint: command.argument_hint.clone(),
                terminal_only: command.terminal_only,
            })
            .collect(),
    }
}

/// What the composer shows for a session's `options`: what the Harness said
/// before, in `earlier`, about which model a Task that names none runs on
/// and at which level it runs each model, where `options` doesn't say. A
/// session the Task pinned to a model or level can't tell (ADR 0094). Then a
/// "Default" row first, for a Harness that marks its default model but,
/// unlike Claude Code, lists no `default` of its own: picking it is picking
/// no model.
pub(crate) fn with_defaults(options: ClaudeOptions, earlier: &[ModelOption]) -> ClaudeOptions {
    let said_before = |value: &str| earlier.iter().find(|model| model.value == value);
    let marked_now = options.models.iter().any(|model| model.is_default);
    let models: Vec<ModelOption> = options
        .models
        .into_iter()
        .map(|model| {
            let before = said_before(&model.value);
            let is_default = model.is_default
                || (!marked_now
                    && model.value != DEFAULT_MODEL
                    && before.is_some_and(|before| before.is_default));
            // A level said before counts only while the model still offers it.
            let offered = |level: &ThinkingLevel| {
                model
                    .thinking_levels
                    .as_ref()
                    .is_none_or(|levels| levels.contains(level))
            };
            let default_level = model.default_level.or_else(|| {
                before
                    .and_then(|before| before.default_level)
                    .filter(offered)
            });
            ModelOption {
                is_default,
                default_level,
                ..model
            }
        })
        .collect();
    let lists_its_own = models.iter().any(|model| model.value == DEFAULT_MODEL);
    let default_row = models
        .iter()
        .find(|model| model.is_default)
        .filter(|_| !lists_its_own)
        .map(default_row);
    ClaudeOptions {
        models: default_row.into_iter().chain(models).collect(),
        ..options
    }
}

/// The "Default" row that stands for `model`, the Harness's default: its
/// levels and its default level, and its name before its description.
fn default_row(model: &ModelOption) -> ModelOption {
    let name = if model.display_name.is_empty() {
        &model.value
    } else {
        &model.display_name
    };
    let description = if model.description.is_empty() {
        name.clone()
    } else {
        format!("{name} · {}", model.description)
    };
    ModelOption {
        value: DEFAULT_MODEL.to_owned(),
        display_name: DEFAULT_ROW_NAME.to_owned(),
        description,
        thinking_levels: model.thinking_levels.clone(),
        is_default: false,
        default_level: model.default_level,
    }
}

/// `models` without the older versions of a family: the first model
/// listed for each family with the highest version, in Claude Code's
/// order. A model's version is the dotted number that is the second word
/// of its name, 5.5 in "Opus 5.5", and its family the rest of the name, so
/// "Opus 5.5 (1M context)" is a family of its own. Claude Code's own pick,
/// the Harness's `default` model, and a model whose name has no version
/// there, always stay: without the default, nothing is marked and there is
/// no "Default" row to go back to it (ADR 0094).
fn newest_of_each_family<'a>(
    models: &'a [SessionModel],
    default: Option<&str>,
) -> Vec<&'a SessionModel> {
    let mut newest: Vec<(String, Vec<u32>)> = Vec::new();
    for model in models {
        if model.value == DEFAULT_MODEL {
            continue;
        }
        let Some((family, version)) = family_and_version(&model.display_name) else {
            continue;
        };
        match newest.iter_mut().find(|(known, _)| *known == family) {
            Some((_, highest)) if version > *highest => *highest = version,
            Some(_) => {}
            None => newest.push((family, version)),
        }
    }
    let mut kept: Vec<String> = Vec::new();
    models
        .iter()
        .filter(|model| {
            if model.value == DEFAULT_MODEL {
                return true;
            }
            let Some((family, version)) = family_and_version(&model.display_name) else {
                return true;
            };
            let is_newest = newest
                .iter()
                .any(|(known, highest)| *known == family && *highest == version);
            // The default stays, and when it is the newest it is the family's
            // one, so a later alias of the same version isn't offered too.
            let is_default = default == Some(model.value.as_str());
            if is_newest && !kept.contains(&family) {
                kept.push(family);
                return true;
            }
            is_default
        })
        .collect()
}

/// "Opus" and `[5, 5]` from "Opus 5.5", "Opus (1M context)" and `[5, 5]`
/// from "Opus 5.5 (1M context)".
fn family_and_version(name: &str) -> Option<(String, Vec<u32>)> {
    let mut words = name.split_whitespace();
    let first = words.next()?;
    let version = words
        .next()?
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    let family = std::iter::once(first)
        .chain(words)
        .collect::<Vec<_>>()
        .join(" ");
    Some((family, version))
}

#[cfg(test)]
mod tests {
    use concierge_core::ThinkingLevel;
    use concierge_protocol::{ClaudeOptions, FailureKind};
    use ensemblr_harness::{ModelOption as SessionModel, SessionOptions};
    use serde_json::{Map, json};
    use tokio::time::{Duration, Instant};

    use super::{
        CACHE_KEY, Offered, chosen_model, from_session, newest_of_each_family, with_defaults,
    };
    use crate::store::StoreHandle;

    fn listed(value: &str, display_name: &str) -> SessionModel {
        SessionModel {
            value: value.to_owned(),
            display_name: display_name.to_owned(),
            description: String::new(),
            extra: Map::new(),
        }
    }

    #[test]
    fn a_process_older_than_the_last_listing_changes_nothing() {
        let offering = |model: &str| SessionOptions {
            models: vec![listed(model, model)],
            commands: Vec::new(),
        };
        let offered = Offered::default();
        let before = Instant::now();
        let listing = before + Duration::from_secs(1);

        assert!(!offered.listed_within(Duration::from_secs(60)));
        assert!(offered.list(&offering("new"), listing));
        assert!(offered.listed_within(Duration::from_secs(60)));
        assert!(!offered.list(&offering("old"), before));
        let older = offered.report(&offering("old"), before);
        let models = offered.models();
        let newer = offered.report(&offering("newest"), listing + Duration::from_secs(1));

        assert!(!older);
        assert!(
            models.iter().any(|model| model.value == "new"),
            "{models:?}"
        );
        assert!(newer);
    }

    #[test]
    fn a_process_that_lists_no_models_leaves_the_last_list() {
        let offered = Offered::default();
        offered.report(
            &SessionOptions {
                models: vec![listed("gpt", "GPT")],
                commands: Vec::new(),
            },
            Instant::now(),
        );
        let before = offered.models();
        let none = SessionOptions::default();

        let changed = offered.report(&none, Instant::now());

        assert!(!changed);
        assert_eq!(offered.models(), before);
        assert_eq!(offered.current(&none, Instant::now()).models, before);
    }

    #[test]
    fn a_process_older_than_the_last_listing_offers_what_that_listed() {
        let offering = |model: &str| SessionOptions {
            models: vec![listed(model, model)],
            commands: Vec::new(),
        };
        let offered = Offered::default();
        let before = Instant::now();
        let listing = before + Duration::from_secs(1);
        offered.list(&offering("new"), listing);

        let older = offered.current(&offering("old"), before);
        let newer = offered.current(&offering("newest"), listing + Duration::from_secs(1));

        let values = |options: &ClaudeOptions| -> Vec<String> {
            let models = options.models.iter();
            models.map(|model| model.value.clone()).collect()
        };
        assert!(values(&older).contains(&"new".to_owned()));
        assert!(!values(&older).contains(&"old".to_owned()));
        assert!(values(&newer).contains(&"newest".to_owned()));
    }

    /// What Claude Code 2.1.292 lists for a Max subscription.
    #[test]
    fn only_the_default_and_the_newest_of_each_family_are_offered() {
        let models = [
            listed("default", "Default (recommended)"),
            listed("opus", "Opus 5.5"),
            listed("fable", "Fable 5.1"),
            listed("sonnet", "Sonnet 5.5"),
            listed("haiku", "Haiku 4.5"),
            listed("claude-sonnet-5", "Sonnet 5"),
            listed("claude-opus-5", "Opus 5"),
            listed("claude-fable-5", "Fable 5"),
            listed("claude-opus-4-8", "Opus 4.8"),
            listed("claude-opus-4-6", "Opus 4.6"),
            listed("claude-sonnet-4-6", "Sonnet 4.6"),
            listed("claude-opus-5-5", "Opus 5.5"),
        ];

        let offered: Vec<&str> = newest_of_each_family(&models, None)
            .iter()
            .map(|model| model.value.as_str())
            .collect();

        assert_eq!(offered, ["default", "opus", "fable", "sonnet", "haiku"]);
    }

    #[test]
    fn a_version_is_compared_by_number_and_an_unknown_name_stays() {
        let models = [
            listed("claude-opus-4-9", "Opus 4.9"),
            listed("claude-opus-4-10", "Opus 4.10"),
            listed("opus[1m]", "Opus 4.10 (1M context)"),
            listed("claude-opus-4-9[1m]", "Opus 4.9 (1M context)"),
            listed("custom", "My proxy model"),
            listed("bare", ""),
        ];

        let offered: Vec<&str> = newest_of_each_family(&models, None)
            .iter()
            .map(|model| model.value.as_str())
            .collect();

        assert_eq!(offered, ["claude-opus-4-10", "opus[1m]", "custom", "bare"]);
    }

    /// Pi set to an older model of a family: it stays beside the newest, so
    /// it can be marked and the "Default" row can stand for it.
    #[test]
    fn the_harness_default_stays_though_its_family_has_a_newer_one() {
        let models = [
            listed("claude-3-7-sonnet", "Claude 3.7 Sonnet"),
            listed("claude-3-5-sonnet", "Claude 3.5 Sonnet"),
        ];

        let offered: Vec<&str> = newest_of_each_family(&models, Some("claude-3-5-sonnet"))
            .iter()
            .map(|model| model.value.as_str())
            .collect();

        assert_eq!(offered, ["claude-3-7-sonnet", "claude-3-5-sonnet"]);
    }

    fn session_with(models: &[(&str, &str)]) -> SessionOptions {
        SessionOptions {
            models: models
                .iter()
                .map(|(value, name)| listed(value, name))
                .collect(),
            commands: Vec::new(),
        }
    }

    #[test]
    fn watchers_hear_of_a_change_and_not_of_the_same_report_again() {
        let offered = Offered::default();
        let mut watcher = offered.watch();
        let opus = session_with(&[("opus", "Opus 5.5")]);

        offered.report(&opus, Instant::now());
        assert!(watcher.has_changed().unwrap());
        watcher.mark_unchanged();
        offered.report(&opus, Instant::now());

        assert!(!watcher.has_changed().unwrap());
        assert_eq!(*offered.watch().borrow(), from_session(&opus));
    }

    #[test]
    fn every_reported_model_value_stays_known_though_older_versions_are_not_offered() {
        let offered = Offered::default();
        assert_eq!(offered.values(), Vec::<String>::new());

        offered.report(
            &session_with(&[
                ("default", "Default (recommended)"),
                ("opus", "Opus 5.5"),
                ("claude-opus-4-6", "Opus 4.6"),
            ]),
            Instant::now(),
        );

        let shown: Vec<String> = offered.models().into_iter().map(|m| m.value).collect();
        assert_eq!(shown, ["default", "opus"]);
        assert_eq!(offered.values(), ["default", "opus", "claude-opus-4-6"]);
    }

    #[test]
    fn the_model_claude_codes_default_stands_for_is_marked() {
        let resolving = |value: &str, name: &str, resolved: &str| SessionModel {
            extra: serde_json::json!({"resolvedModel": resolved})
                .as_object()
                .cloned()
                .unwrap(),
            ..listed(value, name)
        };
        let session = SessionOptions {
            models: vec![
                resolving("default", "Default (recommended)", "claude-opus-5-5"),
                resolving("opus", "Opus 5.5", "claude-opus-5-5"),
                resolving("claude-opus-5-5", "Opus 5.5", "claude-opus-5-5"),
                resolving("fable", "Fable 5.1", "claude-fable-5-1"),
            ],
            commands: Vec::new(),
        };

        let marked: Vec<(String, bool)> = from_session(&session)
            .models
            .into_iter()
            .map(|model| (model.value, model.is_default))
            .collect();

        assert_eq!(
            marked,
            [
                ("default".to_owned(), false),
                ("opus".to_owned(), true),
                ("fable".to_owned(), false),
            ]
        );
    }

    fn with_extra(value: &str, name: &str, extra: &serde_json::Value) -> SessionModel {
        SessionModel {
            description: format!("About {name}"),
            extra: extra.as_object().cloned().unwrap(),
            ..listed(value, name)
        }
    }

    fn summary(options: &ClaudeOptions) -> Vec<(String, bool, Option<ThinkingLevel>)> {
        options
            .models
            .iter()
            .map(|model| (model.value.clone(), model.is_default, model.default_level))
            .collect()
    }

    /// What Codex's `model/list` says, as `ensemblr-codex` hands it over.
    fn codex() -> SessionOptions {
        SessionOptions {
            models: vec![
                with_extra(
                    "gpt-6.1-sol",
                    "GPT-6.1-Sol",
                    &json!({"isDefault": true, "defaultReasoningEffort": "medium",
                            "supportedEffortLevels": ["low", "medium", "high"]}),
                ),
                with_extra(
                    "gpt-6-luna",
                    "GPT-6-Luna",
                    &json!({"defaultReasoningEffort": "low",
                            "supportedEffortLevels": ["low", "medium"]}),
                ),
            ],
            commands: Vec::new(),
        }
    }

    #[test]
    fn a_harness_without_a_default_of_its_own_gets_a_row_for_the_one_it_marks() {
        let shown = with_defaults(from_session(&codex()), &[]);

        assert_eq!(
            summary(&shown),
            [
                ("default".to_owned(), false, Some(ThinkingLevel::Medium)),
                ("gpt-6.1-sol".to_owned(), true, Some(ThinkingLevel::Medium)),
                ("gpt-6-luna".to_owned(), false, Some(ThinkingLevel::Low)),
            ]
        );
        let row = &shown.models[0];
        assert_eq!(row.display_name, "Default");
        assert_eq!(row.description, "GPT-6.1-Sol · About GPT-6.1-Sol");
        assert_eq!(row.thinking_levels, shown.models[1].thinking_levels);
        // Picking it is picking no model.
        assert_eq!(chosen_model(Some(row.value.clone())).unwrap(), None);
    }

    #[test]
    fn a_harness_that_marks_no_default_gets_no_default_row() {
        let session = session_with(&[("openai/gpt-5.5", "GPT-5.5")]);

        let shown = with_defaults(from_session(&session), &[]);

        assert_eq!(
            summary(&shown),
            [("openai/gpt-5.5".to_owned(), false, None)]
        );
    }

    #[test]
    fn claude_codes_own_default_row_is_kept_and_none_is_added() {
        let session = SessionOptions {
            models: vec![
                with_extra(
                    "default",
                    "Default (recommended)",
                    &json!({"resolvedModel": "claude-opus-5-5", "defaultReasoningEffort": "xhigh"}),
                ),
                with_extra(
                    "opus",
                    "Opus 5.5",
                    &json!({"resolvedModel": "claude-opus-5-5", "defaultReasoningEffort": "xhigh"}),
                ),
            ],
            commands: Vec::new(),
        };

        let shown = with_defaults(from_session(&session), &[]);

        assert_eq!(
            summary(&shown),
            [
                ("default".to_owned(), false, Some(ThinkingLevel::Xhigh)),
                ("opus".to_owned(), true, Some(ThinkingLevel::Xhigh)),
            ]
        );
        assert_eq!(shown.models[0].display_name, "Default (recommended)");
    }

    /// A session the Task started on a model and level of its own: Pi then
    /// can't say which model or level it would have picked.
    #[test]
    fn what_a_pinned_session_cant_say_comes_from_what_was_said_before() {
        let offered = Offered::default();
        offered.report(
            &SessionOptions {
                models: vec![
                    with_extra(
                        "openai/gpt-5.5",
                        "GPT-5.5",
                        &json!({"isDefault": true, "defaultReasoningEffort": "medium",
                            "supportedEffortLevels": ["low", "medium", "high"]}),
                    ),
                    with_extra(
                        "openai/gpt-4.1",
                        "GPT-4.1",
                        &json!({"defaultReasoningEffort": "high",
                            "supportedEffortLevels": ["low", "high"]}),
                    ),
                ],
                commands: Vec::new(),
            },
            Instant::now(),
        );

        offered.report(
            &SessionOptions {
                models: vec![
                    with_extra(
                        "openai/gpt-5.5",
                        "GPT-5.5",
                        &json!({"supportedEffortLevels": ["low", "medium", "high"]}),
                    ),
                    with_extra(
                        "openai/gpt-4.1",
                        "GPT-4.1",
                        &json!({"supportedEffortLevels": ["low"]}),
                    ),
                ],
                commands: Vec::new(),
            },
            Instant::now(),
        );

        assert_eq!(
            summary(&offered.watch().borrow()),
            [
                ("default".to_owned(), false, Some(ThinkingLevel::Medium)),
                (
                    "openai/gpt-5.5".to_owned(),
                    true,
                    Some(ThinkingLevel::Medium)
                ),
                ("openai/gpt-4.1".to_owned(), false, None),
            ]
        );
    }

    #[test]
    fn a_new_default_replaces_the_one_said_before() {
        let offered = Offered::default();
        offered.report(&codex(), Instant::now());
        let mut moved = codex();
        for model in &mut moved.models {
            model.extra.insert(
                "isDefault".to_owned(),
                serde_json::Value::Bool(model.value == "gpt-6-luna"),
            );
        }

        offered.report(&moved, Instant::now());

        let marked: Vec<String> = offered
            .models()
            .into_iter()
            .filter(|model| model.is_default)
            .map(|model| model.value)
            .collect();
        assert_eq!(marked, ["gpt-6-luna"]);
        assert_eq!(
            offered.models()[0].description,
            "GPT-6-Luna · About GPT-6-Luna"
        );
    }

    #[test]
    fn picking_default_or_nothing_leaves_the_model_to_claude_code() {
        assert_eq!(chosen_model(None).unwrap(), None);
        assert_eq!(chosen_model(Some("default".to_owned())).unwrap(), None);
        assert_eq!(
            chosen_model(Some("opus".to_owned()))
                .unwrap()
                .unwrap()
                .as_str(),
            "opus"
        );
    }

    #[test]
    fn a_model_name_that_could_be_a_flag_is_refused() {
        let refused = chosen_model(Some("--bare".to_owned())).unwrap_err();

        assert_eq!(refused.kind, FailureKind::InvalidRequest);
    }

    fn store() -> (tempfile::TempDir, StoreHandle, std::thread::JoinHandle<()>) {
        let directory = tempfile::tempdir().unwrap();
        let (store, thread) = StoreHandle::open(&directory.path().join("concierge.db")).unwrap();
        (directory, store, thread)
    }

    #[tokio::test]
    async fn what_was_reported_is_kept_for_the_next_start() {
        let (_directory, store, _thread) = store();
        let offered = Offered::cached(store.clone(), CACHE_KEY);
        assert_eq!(offered.models(), []);

        offered.report(
            &session_with(&[
                ("default", "Default (recommended)"),
                ("opus", "Opus 5.5"),
                ("claude-opus-4-6", "Opus 4.6"),
            ]),
            Instant::now(),
        );
        while store.meta(CACHE_KEY).await.unwrap().is_none() {
            tokio::task::yield_now().await;
        }

        let restarted = Offered::cached(store, CACHE_KEY);
        let shown: Vec<String> = restarted.models().into_iter().map(|m| m.value).collect();
        assert_eq!(shown, ["default", "opus"]);
        assert_eq!(restarted.values(), ["default", "opus", "claude-opus-4-6"]);
    }

    #[tokio::test]
    async fn an_unreadable_copy_is_ignored() {
        let (_directory, store, _thread) = store();
        store
            .append_with_meta(
                Vec::new(),
                vec![(CACHE_KEY.to_owned(), "{not json".to_owned())],
            )
            .await
            .unwrap();

        let offered = Offered::cached(store, CACHE_KEY);

        assert_eq!(offered.models(), []);
        assert_eq!(offered.values(), Vec::<String>::new());
    }
}
