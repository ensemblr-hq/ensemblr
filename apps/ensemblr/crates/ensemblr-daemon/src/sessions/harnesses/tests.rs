use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_base::ThinkingLevel;
use ensemblr_claude::{Cli, CliBackend};
use ensemblr_codex::{Codex, CodexBackend};
use ensemblr_core::catalogue::ModelEntry;
use ensemblr_core::config::UserConfig;
use ensemblr_core::paths::Places;
use ensemblr_core::{HarnessId, WorkspaceId};
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_harness::SessionOptions;
use ensemblr_protocol::{Failure, Readiness, SlashCommandInfo};

use super::{Choice, Found, HarnessBackend, Harnesses, PROBE_PATIENCE, Unpicked};
use crate::config::Config;

fn config(fake: bool) -> Config {
    let script = |name: &str| {
        let script =
            Script::parse(Path::new(name), "{\"step\":\"text\",\"literal\":\"ok\"}").unwrap();
        (name.trim_end_matches(".jsonl").to_owned(), script)
    };
    Config {
        fake: fake.then(|| FakeConfig::new(BTreeMap::from([script("b.jsonl"), script("a.jsonl")]))),
        ..Config::new(Places::under(Path::new("/nowhere"))).without_file_watching()
    }
}

fn entry(id: &str, harness: HarnessId, levels: &[ThinkingLevel]) -> ModelEntry {
    ModelEntry {
        id: id.to_owned(),
        harness,
        provider: "openai".to_owned(),
        display_name: id.to_owned(),
        levels: levels.to_vec(),
        default_level: None,
        is_default: false,
        context_window: None,
    }
}

/// A daemon's Harnesses with Codex found Ready, offering `gpt-6`, and
/// Claude Code not signed in.
fn with_codex() -> Harnesses {
    let harnesses = Harnesses::new(&config(false));
    let ready = Found {
        readiness: Readiness::Ready {
            version: "0.163.0".to_owned(),
            fit: ensemblr_protocol::VersionFit::Tested,
        },
        program: Some("/bin/codex".into()),
    };
    let codex = HarnessBackend::Codex(CodexBackend::new(Codex::at("/bin/codex")));
    harnesses.put(HarnessId::Codex, ready, Some(codex));
    let signed_out = Found {
        readiness: Readiness::NotSignedIn,
        program: Some("/bin/claude".into()),
    };
    harnesses.put(HarnessId::ClaudeCode, signed_out, None);
    let mut models = super::lock(&harnesses.models);
    models.insert(
        HarnessId::Codex,
        vec![entry(
            "gpt-6",
            HarnessId::Codex,
            &[ThinkingLevel::Low, ThinkingLevel::High],
        )],
    );
    models.insert(
        HarnessId::ClaudeCode,
        vec![entry("opus", HarnessId::ClaudeCode, &[])],
    );
    drop(models);
    harnesses
}

#[test]
fn the_model_picks_the_harness_and_an_unknown_one_is_refused() {
    let harnesses = with_codex();
    let none = UserConfig::default();

    let codex = harnesses.choose(Some("gpt-6"), None, &none);
    let prefixed = harnesses.choose(Some("codex/gpt-6"), None, &none);
    let unknown = harnesses.choose(Some("gpt-unknown"), None, &none);
    let claude = harnesses.choose(Some("claude-code/opus"), None, &none);

    assert_eq!(
        codex,
        Ok(Choice {
            harness: HarnessId::Codex,
            model: Some("gpt-6".to_owned()),
            harness_model: Some("gpt-6".to_owned()),
            thinking: None,
        })
    );
    assert_eq!(
        prefixed.map(|choice| choice.harness_model),
        Ok(Some("gpt-6".to_owned()))
    );
    assert_eq!(
        unknown,
        Err(Failure::UnknownModel {
            model: "gpt-unknown".to_owned()
        })
    );
    assert_eq!(
        claude,
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::ClaudeCode
        })
    );
}

#[test]
fn with_no_model_named_the_config_default_or_the_first_ready_harness_runs() {
    let harnesses = with_codex();
    let defaults = UserConfig {
        default_model: Some("gpt-6".to_owned()),
        default_thinking: Some(ThinkingLevel::Max),
        ..UserConfig::default()
    };

    let configured = harnesses.choose(None, None, &defaults).unwrap();
    let first = harnesses
        .choose(None, None, &UserConfig::default())
        .unwrap();

    assert_eq!(configured.harness, HarnessId::Codex);
    assert_eq!(configured.model.as_deref(), Some("gpt-6"));
    assert_eq!(
        configured.thinking,
        Some(ThinkingLevel::High),
        "the closest gpt-6 offers"
    );
    assert_eq!(
        first,
        Choice {
            harness: HarnessId::Codex,
            model: None,
            harness_model: None,
            thinking: None,
        }
    );
    let nothing = Harnesses::new(&config(false)).choose(None, None, &UserConfig::default());
    assert_eq!(
        nothing,
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::ClaudeCode
        })
    );
}

#[test]
fn a_default_model_on_a_signed_out_harness_falls_back_to_a_usable_one() {
    let harnesses = with_codex();
    let defaults = UserConfig {
        default_model: Some("claude-code/opus".to_owned()),
        ..UserConfig::default()
    };

    let fallback = harnesses.choose(None, None, &defaults);
    let named = harnesses.choose(Some("claude-code/opus"), None, &defaults);

    assert_eq!(fallback.map(|choice| choice.harness), Ok(HarnessId::Codex));
    assert_eq!(
        named,
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::ClaudeCode
        }),
        "a model the user names still says why it can't run"
    );
}

#[test]
fn a_plain_default_model_whose_harness_doesnt_run_falls_back_to_a_usable_one() {
    let harnesses = with_codex();
    let defaults = UserConfig {
        default_model: Some("opus".to_owned()),
        ..UserConfig::default()
    };

    let fallback = harnesses.choose(None, None, &defaults);
    let named = harnesses.choose(Some("opus"), None, &defaults);

    assert_eq!(fallback.map(|choice| choice.harness), Ok(HarnessId::Codex));
    assert!(
        named.is_err(),
        "a model the user names still says why it can't run"
    );
}

#[test]
fn the_catalogue_leaves_out_a_harness_that_doesnt_run() {
    let harnesses = with_codex();

    let catalogue = harnesses.catalogue();

    let ids: Vec<&str> = catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(ids, ["gpt-6"]);
    let infos = harnesses.infos();
    let seen: Vec<(HarnessId, bool, bool)> = infos
        .iter()
        .map(|info| (info.harness, info.readiness.is_ready(), info.can_branch))
        .collect();
    assert_eq!(
        seen,
        [
            (HarnessId::ClaudeCode, false, false),
            (HarnessId::Codex, true, true),
            (HarnessId::Pi, false, false),
            (HarnessId::Muse, false, false),
        ]
    );
    assert_eq!(infos[2].readiness, Readiness::Unprobed);
}

#[test]
fn a_daemon_that_runs_the_fake_offers_only_the_fake_on_its_first_script() {
    let harnesses = Harnesses::new(&config(true));

    let infos = harnesses.infos();
    let chosen = harnesses
        .choose(None, None, &UserConfig::default())
        .unwrap();
    let catalogue = harnesses.catalogue();

    assert_eq!(infos.len(), 1);
    assert_eq!(infos[0].harness, HarnessId::Fake);
    assert!(infos[0].readiness.is_ready());
    assert_eq!(chosen.model.as_deref(), Some("fake/a"));
    assert_eq!(chosen.harness_model.as_deref(), Some("a"));
    assert_eq!(catalogue.groups.len(), 1);
    assert_eq!(catalogue.groups[0].provider, "fake");
    assert_eq!(catalogue.groups[0].models.len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_request_waits_for_the_probe_to_find_its_harness_but_not_past_its_patience() {
    let harnesses = Arc::new(Harnesses::new(&config(false)));
    let probing = Arc::clone(&harnesses);
    let started = tokio::time::Instant::now();
    let found = Duration::from_secs(2);
    tokio::spawn(async move {
        tokio::time::sleep(found).await;
        let missing = Found {
            readiness: Readiness::NotInstalled,
            program: None,
        };
        probing.put(HarnessId::ClaudeCode, missing, None);
    });

    harnesses.probed(Some(HarnessId::ClaudeCode)).await;
    let claude = started.elapsed();
    harnesses.probed(Some(HarnessId::Codex)).await;
    let codex = started.elapsed();
    harnesses.probed(Some(HarnessId::ClaudeCode)).await;
    let again = started.elapsed();
    let fake = Harnesses::new(&config(true));
    fake.probed(None).await;

    assert_eq!(claude, found);
    assert_eq!(codex, found + PROBE_PATIENCE);
    assert_eq!(again, codex);
    assert_eq!(started.elapsed(), codex);
}

#[test]
fn a_harnesss_own_default_opens_on_that_harness_with_no_model_named() {
    let harnesses = with_codex();

    let own = harnesses.own_default(HarnessId::Codex, None);

    assert_eq!(
        own.map(|choice| (choice.harness, choice.model)),
        Ok((HarnessId::Codex, None))
    );
    assert_eq!(
        harnesses.own_default(HarnessId::Pi, None),
        Err(Failure::HarnessUnavailable {
            harness: HarnessId::Pi
        })
    );
}

impl Harnesses {
    /// Marks no model of `harness` as its default.
    pub(crate) fn unmark(&self, harness: HarnessId) {
        let mut listed = super::lock(&self.models);
        for model in listed.get_mut(&harness).into_iter().flatten() {
            model.is_default = false;
        }
    }

    /// Has the two real Harnesses `ready` run here, each offering the models
    /// with it, an id and a name, the first its default; no other does.
    pub(crate) fn pretend(&self, ready: &[(HarnessId, &[(&str, &str)])]) {
        for harness in HarnessId::ALL {
            let models = ready.iter().find(|(named, _)| *named == harness);
            let readiness = if models.is_some() {
                Readiness::Ready {
                    version: "1.0.0".to_owned(),
                    fit: ensemblr_protocol::VersionFit::Tested,
                }
            } else {
                Readiness::NotInstalled
            };
            let found = Found {
                readiness,
                program: None,
            };
            let backend = models.map(|_| match harness {
                HarnessId::Codex => HarnessBackend::Codex(CodexBackend::new(Codex::at("/bin/no"))),
                _ => HarnessBackend::ClaudeCode(CliBackend::new(Cli::at("/bin/no"))),
            });
            self.put(harness, found, backend);
            let entries = models.into_iter().flat_map(|(_, models)| *models);
            let entries = entries.enumerate().map(|(at, (id, name))| ModelEntry {
                display_name: (*name).to_owned(),
                is_default: at == 0,
                ..entry(id, harness, &[])
            });
            super::lock(&self.models).insert(harness, entries.collect());
        }
    }
}

/// What a start that names no model picks with `default` configured, while
/// Claude Code runs and Codex offers `codex`, or doesn't run without any.
fn implicit(
    default: &str,
    codex: &[(&str, &str)],
) -> Result<(HarnessId, Option<String>), Unpicked> {
    let harnesses = Harnesses::new(&config(false));
    let mut ready = vec![(HarnessId::ClaudeCode, &[("sonnet", "Sonnet 5.6")][..])];
    if !codex.is_empty() {
        ready.push((HarnessId::Codex, codex));
    }
    harnesses.pretend(&ready);
    let config = UserConfig {
        default_model: Some(default.to_owned()),
        ..UserConfig::default()
    };
    harnesses
        .implicit(&config)
        .map(|choice| (choice.harness, choice.model))
}

#[test]
fn a_frontier_default_stays_on_its_harness_with_a_standard_model() {
    let (pro, plain) = (("gpt-6-pro", "GPT-6 Pro"), ("gpt-6", "GPT-6"));
    let on_codex = |model: Option<&str>| Ok((HarnessId::Codex, model.map(str::to_owned)));

    assert_eq!(
        implicit("gpt-6-pro", &[pro, plain]),
        on_codex(Some("gpt-6"))
    );
    assert_eq!(implicit("gpt-6-pro", &[plain, pro]), on_codex(None));
    assert_eq!(implicit("gpt-6", &[pro, plain]), on_codex(Some("gpt-6")));
    assert_eq!(
        implicit("gpt-6-pro", &[pro]),
        Err(Unpicked::FrontierOnly(HarnessId::Codex))
    );
    assert_eq!(
        implicit("codex/gpt-6-pro", &[]),
        Ok((HarnessId::ClaudeCode, None)),
        "a default whose Harness doesn't run"
    );
}

#[test]
fn a_harness_that_cant_list_its_models_still_offers_the_ones_kept() {
    let harnesses = with_codex();
    let unreadable = Found {
        readiness: Readiness::ModelsUnreadable,
        program: Some("/bin/codex".into()),
    };
    let codex = HarnessBackend::Codex(CodexBackend::new(Codex::at("/bin/codex")));
    harnesses.put(HarnessId::Codex, unreadable, Some(codex));

    let chosen = harnesses.choose(Some("gpt-6"), None, &UserConfig::default());

    assert_eq!(chosen.map(|choice| choice.harness), Ok(HarnessId::Codex));
}

#[test]
fn the_configured_thinking_level_moves_to_one_the_own_default_model_offers() {
    let harnesses = with_codex();
    let mut models = super::lock(&harnesses.models);
    for model in models.entry(HarnessId::Codex).or_default() {
        model.is_default = true;
    }
    drop(models);
    let defaults = UserConfig {
        default_thinking: Some(ThinkingLevel::Max),
        ..UserConfig::default()
    };

    let chosen = harnesses.choose(None, None, &defaults);

    assert_eq!(
        chosen.map(|choice| choice.thinking),
        Ok(Some(ThinkingLevel::High))
    );
}

#[test]
fn a_default_never_picks_a_frontier_model() {
    let harnesses = with_codex();
    let mut models = super::lock(&harnesses.models);
    let pro = ModelEntry {
        is_default: true,
        display_name: "GPT-6 Pro".to_owned(),
        ..entry("gpt-6-pro", HarnessId::Codex, &[])
    };
    let codex = models.entry(HarnessId::Codex).or_default();
    codex.insert(0, pro);
    drop(models);

    let first = harnesses
        .choose(None, None, &UserConfig::default())
        .unwrap();

    assert_eq!(
        first.model.as_deref(),
        Some("gpt-6"),
        "the first standard one"
    );
    assert_eq!(first.harness_model.as_deref(), Some("gpt-6"));
    let named = harnesses.choose(Some("gpt-6-pro"), None, &UserConfig::default());
    assert_eq!(
        named.map(|choice| choice.model),
        Ok(Some("gpt-6-pro".to_owned())),
        "a caller that names the tier gets it"
    );
}

#[test]
fn a_workspace_with_no_session_offers_the_probes_commands_until_a_session_there_lists_its_own() {
    let harnesses = Harnesses::new(&config(false));
    let command = |name: &str| SlashCommandInfo {
        name: name.to_owned(),
        description: String::new(),
    };
    let (here, elsewhere) = (
        WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
        WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
    );
    assert_eq!(harnesses.commands(here, HarnessId::ClaudeCode), Vec::new());
    super::lock(&harnesses.commands)
        .insert((None, HarnessId::ClaudeCode), vec![command("ponytail")]);

    let before = harnesses.commands(here, HarnessId::ClaudeCode);
    harnesses.listed(
        here,
        HarnessId::ClaudeCode,
        &[command("ponytail"), command("deploy")],
    );
    harnesses.listed(elsewhere, HarnessId::ClaudeCode, &[]);

    assert_eq!(before, [command("ponytail")]);
    assert_eq!(
        harnesses.commands(here, HarnessId::ClaudeCode),
        [command("ponytail"), command("deploy")]
    );
    assert_eq!(
        harnesses.commands(elsewhere, HarnessId::ClaudeCode),
        [command("ponytail")]
    );
    assert_eq!(harnesses.commands(here, HarnessId::Codex), Vec::new());

    // Archived, it falls back to the probe's, and keeps nothing of its own.
    harnesses.forget(here);
    assert_eq!(
        harnesses.commands(here, HarnessId::ClaudeCode),
        [command("ponytail")]
    );
    assert_eq!(super::lock(&harnesses.commands).len(), 1);
}

#[test]
fn a_process_older_than_the_last_listing_leaves_the_models_as_they_are() {
    let harnesses = with_codex();
    let before = std::time::Instant::now();
    let listed = before + Duration::from_secs(1);
    crate::state::lock(&harnesses.listed).insert(HarnessId::Codex, listed);
    let reported = |model: &str| SessionOptions {
        models: vec![serde_json::from_value(serde_json::json!({"value": model})).unwrap()],
        commands: Vec::new(),
    };

    let outdated = harnesses.offered(HarnessId::Codex, &reported("gpt-old"), before);
    let kept = harnesses.models(HarnessId::Codex);
    let newer = harnesses.offered(
        HarnessId::Codex,
        &reported("gpt-new"),
        listed + Duration::from_secs(1),
    );

    assert!(!outdated);
    assert_eq!(kept[0].id, "gpt-6");
    assert!(newer);
    assert_eq!(harnesses.models(HarnessId::Codex)[0].id, "gpt-new");
}
