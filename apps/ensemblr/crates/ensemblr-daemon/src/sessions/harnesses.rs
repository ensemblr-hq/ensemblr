//! The Harnesses this daemon offers (phase 6, Builder A): each one found
//! on the login shell's `PATH` or at config.json's override, probed for
//! its version and sign-in (a [`Readiness`] code each, ADR 0115), and its
//! models kept in the catalogue, the `harness_catalogue` table between
//! runs (Concierge ADR 0091, 0094). The fake is offered as soon as
//! `Config::fake` turns it on, and is never probed.
//!
//! A daemon that runs the fake runs only the fake: it is for the benchmark
//! and the tests, which must never start the user's own agents.
//!
//! The rest of `sessions` asks only this: which backend runs a Harness,
//! which Harness and model a Session opens on, what the Harnesses and
//! their models are.

mod catalogue;
mod readiness;

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_claude::CliBackend;
use ensemblr_codex::CodexBackend;
use ensemblr_control::frontier::is_frontier;
use ensemblr_core::catalogue::{Catalogue, ModelEntry, harness_for_model};
use ensemblr_core::config::UserConfig;
use ensemblr_core::env::is_scrubbed;
use ensemblr_core::session::resolve;
use ensemblr_core::{HarnessId, ThinkingLevel, WorkspaceId};
use ensemblr_fake_harness::FakeBackend;
use ensemblr_harness::{SessionOptions, SpawnSettings, StartError};
use ensemblr_pi::PiBackend;
use ensemblr_protocol::{Failure, HarnessInfo, Readiness, SlashCommandInfo};
use tokio::sync::watch;
use tokio::time::timeout;

pub(super) use self::catalogue::commands;
use self::readiness::{Probed, Program};
use super::harness::HarnessBackend;
use crate::config::Config;
use crate::shared::Shared;
use crate::state::lock;

/// The Harnesses the daemon looks for, in the order it offers them.
const REAL: [HarnessId; 3] = [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi];

/// How long finding a Harness, reading its version and its sign-in take
/// at most: a slow login shell and three slow answers.
const READINESS_TIMEOUT: Duration = Duration::from_secs(90);

/// How long a Harness gets to list its models. Claude Code runs the user's
/// `SessionStart` hooks before it answers its handshake.
const CATALOGUE_TIMEOUT: Duration = Duration::from_secs(120);

/// How long a request waits for the first probe to find an available
/// backend. Claude Code and Codex can start after their program and sign-in
/// checks. Pi also needs its model list.
const PROBE_PATIENCE: Duration = Duration::from_secs(20);

/// The directory under the daemon's data directory that holds the Pi
/// extension every Pi session loads.
const PI_DIRECTORY: &str = "pi";

/// Whose slash commands: a Workspace's (`None`: the probe's) of a Harness.
type CommandsKey = (Option<WorkspaceId>, HarnessId);

/// The Harnesses and their models.
#[derive(Debug)]
pub(crate) struct Harnesses {
    /// The backends of the Harnesses that run, in [`HarnessId::ALL`]'s
    /// order.
    backends: Mutex<Vec<HarnessBackend>>,
    /// What the last probe found of each Harness the daemon looks for;
    /// empty when it runs the fake.
    found: Mutex<BTreeMap<HarnessId, Found>>,
    /// Each Harness's models, as last probed or reported.
    models: Mutex<BTreeMap<HarnessId, Vec<ModelEntry>>>,
    /// The slash commands each Harness last listed: in a Workspace, by a
    /// Session there; under `None`, by the probe in the home directory.
    commands: Mutex<HashMap<CommandsKey, Vec<SlashCommandInfo>>>,
    /// One probe at a time: a second waits, then probes again.
    probing: tokio::sync::Mutex<()>,
    /// Ticks whenever `found` changes, for [`Harnesses::probed`].
    changed: watch::Sender<()>,
}

/// One Harness, as the last probe found it.
#[derive(Debug, Clone)]
struct Found {
    readiness: Readiness,
    program: Option<PathBuf>,
}

/// Why no model could be picked for a start that names none.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unpicked {
    /// No Harness can run.
    Unavailable(Failure),
    /// This Harness offers nothing outside the frontier tier.
    FrontierOnly(HarnessId),
}

/// Which Harness a Session opens on, and what it is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// The Harness.
    pub(crate) harness: HarnessId,
    /// The model id the Session records, as the app named it; `None` for
    /// the Harness's default.
    pub(crate) model: Option<String>,
    /// The model the Harness is started with (`SpawnSettings::model`): the
    /// id without a `<harness>/` prefix.
    pub(crate) harness_model: Option<String>,
    /// The thinking level it starts with.
    pub(crate) thinking: Option<ThinkingLevel>,
}

impl Harnesses {
    /// The fake if `config` turns it on; else, unless `config.harnesses` is
    /// off, the others once [`Harnesses::probe`] finds them.
    pub(crate) fn new(config: &Config) -> Self {
        let (backends, found, models) = match &config.fake {
            Some(fake) => (
                vec![HarnessBackend::Fake(FakeBackend::new(fake.clone()))],
                BTreeMap::new(),
                BTreeMap::from([(HarnessId::Fake, catalogue::fake_entries(fake))]),
            ),
            None if !config.harnesses => (Vec::new(), BTreeMap::new(), BTreeMap::new()),
            None => (
                Vec::new(),
                REAL.map(|harness| (harness, Found::unprobed())).into(),
                BTreeMap::new(),
            ),
        };
        Self {
            backends: Mutex::new(backends),
            found: Mutex::new(found),
            models: Mutex::new(models),
            commands: Mutex::new(HashMap::new()),
            probing: tokio::sync::Mutex::new(()),
            changed: watch::Sender::new(()),
        }
    }

    /// Waits, at most [`PROBE_PATIENCE`], until the probe has found whether
    /// `harness` runs, or every Harness with `None`. Without it a message
    /// sent in the daemon's first seconds, a resume after a restart
    /// included, would get `harness_unavailable` from a Harness that runs.
    pub(crate) async fn probed(&self, harness: Option<HarnessId>) {
        let pending = || {
            lock(&self.found).iter().any(|(id, found)| {
                harness.is_none_or(|harness| harness == *id)
                    && matches!(found.readiness, Readiness::Unprobed)
                    && self.backend(*id).is_none()
            })
        };
        // Subscribed before the first look, so no change is missed.
        let mut changed = self.changed.subscribe();
        let settled = async {
            while pending() {
                if changed.changed().await.is_err() {
                    return;
                }
            }
        };
        if timeout(PROBE_PATIENCE, settled).await.is_err() {
            tracing::warn!(
                harness = harness.map(HarnessId::word),
                "the Harnesses' probe is slow; answering without it"
            );
        }
    }

    /// The backend that runs `harness`, if it runs here.
    pub(crate) fn backend(&self, harness: HarnessId) -> Option<HarnessBackend> {
        lock(&self.backends)
            .iter()
            .find(|backend| backend.harness() == harness)
            .cloned()
    }

    /// The Harness and model a Session opens on: `model`'s, else
    /// config.json's `app.models.defaultModel`'s while its Harness runs,
    /// else the first Ready Harness's default in the order Claude Code, Codex, Pi (ADR 0110).
    /// `thinking` likewise falls back to `app.models.defaultThinkingLevel`,
    /// and moves to the closest level the model offers.
    ///
    /// # Errors
    ///
    /// `unknown_model` for an id no Harness runs; `harness_unavailable`
    /// for one whose Harness doesn't run here, or when none does.
    pub(crate) fn choose(
        &self,
        model: Option<&str>,
        thinking: Option<ThinkingLevel>,
        config: &UserConfig,
    ) -> Result<Choice, Failure> {
        let thinking = thinking.or(config.default_thinking);
        let named = model.is_some();
        let Some(model) = model.or(config.default_model.as_deref()) else {
            return self.default_choice(thinking);
        };
        let (harness, harness_model) = match self.harness_of(model) {
            Ok(found) => found,
            // A default the user didn't name whose Harness doesn't run:
            // its plain id (`opus`) isn't in the catalogue any more, so it
            // can't be resolved. Quietly use a Harness that does run.
            Err(_) if !named => return self.default_choice(thinking),
            Err(failure) => return Err(failure),
        };
        if self.backend(harness).is_none() {
            // The configured default's Harness doesn't run: quietly use one that does.
            if !named {
                return self.default_choice(thinking);
            }
            return Err(Failure::HarnessUnavailable { harness });
        }
        let thinking = self.closest(harness, &harness_model, thinking);
        Ok(Choice {
            harness,
            model: Some(model.to_owned()),
            harness_model: Some(harness_model),
            thinking,
        })
    }

    /// Which Harness runs `model`, and the id it takes.
    fn harness_of(&self, model: &str) -> Result<(HarnessId, String), Failure> {
        if let Some((harness, rest)) = resolve(model) {
            return Ok((harness, rest.to_owned()));
        }
        harness_for_model(model, &self.catalogue())
            .map(|harness| (harness, model.to_owned()))
            .ok_or_else(|| Failure::UnknownModel {
                model: model.to_owned(),
            })
    }

    /// The first Harness that runs, on its own default model
    /// ([`Self::own_default`]).
    fn default_choice(&self, thinking: Option<ThinkingLevel>) -> Result<Choice, Failure> {
        let harness = HarnessId::ALL
            .into_iter()
            .find(|harness| self.backend(*harness).is_some())
            .ok_or(Failure::HarnessUnavailable {
                harness: HarnessId::ClaudeCode,
            })?;
        self.own_default(harness, thinking)
    }

    /// What a start that names no model opens on: `config`'s default, unless
    /// that is of the frontier tier. Then the Harness that would have run it
    /// opens on its standard default ([`Self::own_default`]), so the user's
    /// choice of Harness, and with it the account, holds (ADR 0124).
    ///
    /// # Errors
    ///
    /// [`Unpicked`] when no Harness runs, or the one chosen is known to have
    /// no default outside the frontier tier.
    pub(crate) fn implicit(&self, config: &UserConfig) -> Result<Choice, Unpicked> {
        let chosen = self
            .choose(None, None, config)
            .map_err(Unpicked::Unavailable)?;
        let harness = chosen.harness;
        let models = self.models(harness);
        let frontier = chosen.model.as_deref().is_some_and(|model| {
            let entry = models.iter().find(|entry| {
                entry.id == model || Some(&entry.id) == chosen.harness_model.as_ref()
            });
            is_frontier(model, entry.map(|entry| entry.display_name.as_str()))
        });
        let choice = if frontier {
            self.own_default(harness, config.default_thinking)
                .map_err(Unpicked::Unavailable)?
        } else {
            chosen
        };
        let opens_on_frontier = models
            .iter()
            .any(|entry| entry.is_default && is_frontier(&entry.id, Some(&entry.display_name)));
        if choice.model.is_none() && opens_on_frontier {
            return Err(Unpicked::FrontierOnly(harness));
        }
        Ok(choice)
    }

    /// `harness` on its own default model, whatever the app's default is:
    /// what a Session opens on when no model is named, and Hand off's "same
    /// model" for a Session that recorded none. The fake, which has no
    /// default, takes its first script. A default is never of the frontier
    /// tier (phase 12's §3.8): when the Harness's own default is, its first
    /// standard model is named instead.
    ///
    /// # Errors
    ///
    /// `harness_unavailable` when `harness` doesn't run here.
    pub(crate) fn own_default(
        &self,
        harness: HarnessId,
        thinking: Option<ThinkingLevel>,
    ) -> Result<Choice, Failure> {
        if self.backend(harness).is_none() {
            return Err(Failure::HarnessUnavailable { harness });
        }
        let models = self.models(harness);
        let frontier = |entry: &ModelEntry| is_frontier(&entry.id, Some(&entry.display_name));
        let model = match models.iter().find(|entry| entry.is_default) {
            Some(entry) if frontier(entry) => models
                .iter()
                .find(|entry| !frontier(entry))
                .map(|entry| entry.id.clone()),
            Some(entry) if harness == HarnessId::Fake => Some(entry.id.clone()),
            _ => None,
        };
        let harness_model = model.as_deref().map(|model| {
            resolve(model).map_or_else(|| model.to_owned(), |(_, rest)| rest.to_owned())
        });
        Ok(Choice {
            harness,
            model,
            harness_model,
            thinking,
        })
    }

    /// `thinking`, moved to the closest level `harness`'s `model` offers
    /// when the catalogue lists its levels.
    fn closest(
        &self,
        harness: HarnessId,
        model: &str,
        thinking: Option<ThinkingLevel>,
    ) -> Option<ThinkingLevel> {
        let levels = self
            .models(harness)
            .into_iter()
            .find(|entry| entry.id == model)
            .map(|entry| entry.levels)
            .filter(|levels| !levels.is_empty());
        match (thinking, levels) {
            (Some(level), Some(levels)) => level.closest_supported(&levels),
            (thinking, _) => thinking,
        }
    }

    /// Every Harness and whether it runs, in [`HarnessId::ALL`]'s order.
    pub(crate) fn infos(&self) -> Vec<HarnessInfo> {
        let backends = lock(&self.backends);
        let found = lock(&self.found);
        let can_branch = |harness| {
            backends
                .iter()
                .find(|backend| backend.harness() == harness)
                .is_some_and(HarnessBackend::can_branch)
        };
        HarnessId::ALL
            .into_iter()
            .filter_map(|harness| {
                let (readiness, program) = match found.get(&harness) {
                    Some(found) => (found.readiness.clone(), found.program.clone()),
                    None if harness == HarnessId::Fake && fake_runs(&backends) => {
                        (fake_readiness(), None)
                    }
                    None => return None,
                };
                Some(HarnessInfo {
                    harness,
                    readiness,
                    program,
                    can_branch: can_branch(harness),
                })
            })
            .collect()
    }

    /// Every model the Ready Harnesses offer, and the kept ones of those
    /// not probed yet.
    pub(crate) fn catalogue(&self) -> Catalogue {
        let found = lock(&self.found);
        let offered = |harness: &HarnessId| {
            found.get(harness).is_none_or(|found| {
                matches!(
                    found.readiness,
                    Readiness::Ready { .. } | Readiness::Unprobed
                )
            })
        };
        let models = lock(&self.models);
        Catalogue::of(
            HarnessId::ALL
                .iter()
                .filter(|harness| offered(harness))
                .filter_map(|harness| models.get(harness))
                .flatten()
                .cloned(),
        )
    }

    /// The models `harness` offers, for a Session's detail.
    pub(crate) fn models(&self, harness: HarnessId) -> Vec<ModelEntry> {
        lock(&self.models)
            .get(&harness)
            .cloned()
            .unwrap_or_default()
    }

    /// A live session of `harness` reported `options`: they replace its
    /// catalogue entry, keeping the defaults an earlier report named
    /// (Concierge ADR 0094).
    pub(crate) fn offered(&self, harness: HarnessId, options: &SessionOptions) {
        if options.models.is_empty() {
            return;
        }
        let mut models = lock(&self.models);
        let earlier = models.remove(&harness).unwrap_or_default();
        let fresh = catalogue::entries(harness, options);
        models.insert(harness, catalogue::keeping_defaults(&earlier, fresh));
    }

    /// A live session of `harness` in `workspace` listed `commands`: a
    /// draft there offers them until a Session of its own lists some.
    pub(crate) fn listed(
        &self,
        workspace: WorkspaceId,
        harness: HarnessId,
        commands: &[SlashCommandInfo],
    ) {
        if !commands.is_empty() {
            lock(&self.commands).insert((Some(workspace), harness), commands.to_vec());
        }
    }

    /// `workspace` is archived or deleted, its Sessions stopped: what they
    /// listed goes with it, so the map holds only Workspaces that exist.
    pub(crate) fn forget(&self, workspace: WorkspaceId) {
        lock(&self.commands).retain(|(listed_in, _), _| *listed_in != Some(workspace));
    }

    /// The slash commands `harness` offers in `workspace` before a Session
    /// there says: its last Session's there, else the probe's.
    pub(crate) fn commands(
        &self,
        workspace: WorkspaceId,
        harness: HarnessId,
    ) -> Vec<SlashCommandInfo> {
        let commands = lock(&self.commands);
        commands
            .get(&(Some(workspace), harness))
            .or_else(|| commands.get(&(None, harness)))
            .cloned()
            .unwrap_or_default()
    }

    /// Finds and probes every Harness, keeps the catalogue, and tells the
    /// hub (`Hub::put_harnesses`). The daemon runs it in the background as
    /// it starts, and `ProbeHarnesses` runs it again.
    pub(crate) async fn probe(&self, shared: &Arc<Shared>) {
        let _probing = self.probing.lock().await;
        if lock(&self.found).is_empty() {
            shared.live.hub.put_harnesses(self.infos());
            return;
        }
        self.restore(shared);
        shared.live.hub.put_harnesses(self.infos());
        let config = shared.state.user_config();
        let home = home();
        // Boxed: a Harness's start is a large future, which every request's
        // would otherwise carry.
        tokio::join!(
            Box::pin(self.probe_one(shared, HarnessId::ClaudeCode, &config, &home)),
            Box::pin(self.probe_one(shared, HarnessId::Codex, &config, &home)),
            Box::pin(self.probe_one(shared, HarnessId::Pi, &config, &home)),
        );
    }

    /// Fills in the models and slash commands the last run kept for every
    /// Harness that has none yet.
    fn restore(&self, shared: &Shared) {
        let kept = catalogue::restore(shared);
        let mut models = lock(&self.models);
        let mut commands = lock(&self.commands);
        for (harness, entries, listed) in kept {
            models.entry(harness).or_insert(entries);
            commands.entry((None, harness)).or_insert(listed);
        }
    }

    /// Probes `harness`: whether it runs, then which models it offers.
    async fn probe_one(
        &self,
        shared: &Arc<Shared>,
        harness: HarnessId,
        config: &UserConfig,
        home: &Path,
    ) {
        let at = readiness::program_override(config, harness);
        let probed = timeout(READINESS_TIMEOUT, readiness::probe(harness, at))
            .await
            .unwrap_or(Probed {
                readiness: Readiness::ProbeTimedOut,
                program: None,
            });
        let backend = match (&probed.readiness, &probed.program) {
            (Readiness::Ready { .. }, Some(program)) => {
                self.backend_for(shared, program, home).await
            }
            _ => None,
        };
        let found = Found {
            readiness: probed.readiness,
            program: probed
                .program
                .as_ref()
                .map(|program| program.path().to_owned()),
        };
        if let Some(backend) = backend {
            let listing = Found {
                readiness: Readiness::Unprobed,
                ..found.clone()
            };
            self.put(
                harness,
                listing,
                (harness != HarnessId::Pi).then(|| backend.clone()),
            );
            shared.live.hub.put_harnesses(self.infos());
            self.list_models(shared, harness, &backend, found, home)
                .await;
        } else {
            let readiness = if found.readiness.is_ready() {
                Readiness::ModelsUnreadable
            } else {
                found.readiness
            };
            self.put(harness, Found { readiness, ..found }, None);
        }
        shared.live.hub.put_harnesses(self.infos());
    }

    /// The backend that runs `program`, its process groups on the daemon's
    /// ledger (ADR 0203); `None` when Pi's extension can't be written.
    async fn backend_for(
        &self,
        shared: &Arc<Shared>,
        program: &Program,
        home: &Path,
    ) -> Option<HarnessBackend> {
        let ledger = crate::leftovers::ledger(shared);
        match program {
            // The context meter reads against the window Claude Code
            // compacts at (ADR 0176).
            Program::Claude(cli) => Some(HarnessBackend::ClaudeCode(
                CliBackend::new(cli.clone())
                    .reading_compact_window()
                    .with_ledger(ledger),
            )),
            Program::Codex(codex) => Some(HarnessBackend::Codex(
                CodexBackend::new(codex.clone()).with_ledger(ledger),
            )),
            Program::Pi(pi) => {
                let directory = shared.config.places.data_dir.join(PI_DIRECTORY);
                match pi_extension(&directory).await {
                    Ok(extension) => Some(HarnessBackend::Pi(
                        PiBackend::new(pi.clone(), extension, pi.home_directory(home))
                            .with_ledger(ledger),
                    )),
                    Err(error) => {
                        tracing::warn!(harness = HarnessId::Pi.word(), %error, "couldn't write the Pi extension");
                        None
                    }
                }
            }
        }
    }

    /// Lists `backend`'s models in the home directory, and updates readiness
    /// for `harness`. Claude Code and Codex can still open a known model or
    /// resume a conversation when discovery fails. Pi needs an eligible model.
    async fn list_models(
        &self,
        shared: &Shared,
        harness: HarnessId,
        backend: &HarnessBackend,
        found: Found,
        home: &Path,
    ) {
        let settings = SpawnSettings {
            environment: without_inherited_ensemblr(),
            ..SpawnSettings::new(home)
        };
        let listed = timeout(CATALOGUE_TIMEOUT, catalogue::offered(backend, &settings)).await;
        let readiness = match listed {
            Ok(Ok(options)) if !options.models.is_empty() => {
                let models = catalogue::entries(harness, &options);
                catalogue::save(shared, harness, &models, &options);
                lock(&self.models).insert(harness, models);
                lock(&self.commands).insert((None, harness), commands(&options));
                found.readiness
            }
            outcome => model_list_failure(harness, outcome),
        };
        let runs = readiness.is_ready()
            || matches!(readiness, Readiness::ModelsUnreadable) && harness != HarnessId::Pi;
        self.put(
            harness,
            Found { readiness, ..found },
            runs.then(|| backend.clone()),
        );
    }

    /// Records what was found of `harness`, and the backend that runs it,
    /// if it runs.
    fn put(&self, harness: HarnessId, found: Found, backend: Option<HarnessBackend>) {
        {
            let mut backends = lock(&self.backends);
            backends.retain(|running| running.harness() != harness);
            if let Some(backend) = backend {
                backends.push(backend);
                backends.sort_by_key(HarnessBackend::harness);
            }
        }
        // `found` last: a waiter that sees the Harness probed finds its
        // backend already in place.
        lock(&self.found).insert(harness, found);
        self.changed.send_replace(());
    }
}

impl Found {
    const fn unprobed() -> Self {
        Self {
            readiness: Readiness::Unprobed,
            program: None,
        }
    }
}

impl super::Sessions {
    /// What the catalogue calls `model`, for the control layer's frontier
    /// tier (phase 12): `None` when no Harness offers it.
    pub(crate) fn model_display_name(&self, model: &str) -> Option<String> {
        let id = resolve(model).map_or(model, |(_, rest)| rest);
        lock(&self.harnesses.models)
            .values()
            .flatten()
            .find(|entry| entry.id == model || entry.id == id)
            .map(|entry| entry.display_name.clone())
    }
}

/// Whether the fake is among `backends`.
fn fake_runs(backends: &[HarnessBackend]) -> bool {
    backends
        .iter()
        .any(|backend| backend.harness() == HarnessId::Fake)
}

/// Rechecks a real `harness` after a failure, updating Setup and the footer.
pub(super) fn reprobe(shared: &Arc<Shared>, harness: HarnessId) {
    if !lock(&shared.sessions.harnesses.found).contains_key(&harness) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let harnesses = &shared.sessions.harnesses;
        let _probing = harnesses.probing.lock().await;
        let config = shared.state.user_config();
        harnesses
            .probe_one(&shared, harness, &config, &home())
            .await;
    });
}

/// Classifies an unsuccessful model-list `outcome` for `harness`. Pi
/// reports an empty or ineligible catalogue as No models.
fn model_list_failure(
    harness: HarnessId,
    outcome: Result<Result<SessionOptions, StartError>, tokio::time::error::Elapsed>,
) -> Readiness {
    match outcome {
        Ok(Ok(_) | Err(StartError::NotLoggedIn)) if harness == HarnessId::Pi => Readiness::NoModels,
        Ok(Err(StartError::NotLoggedIn)) => Readiness::NotSignedIn,
        outcome => {
            tracing::warn!(
                harness = harness.word(),
                ?outcome,
                "a Harness didn't list its models"
            );
            Readiness::ModelsUnreadable
        }
    }
}

#[cfg(test)]
mod model_list_tests {
    use super::*;

    #[test]
    fn model_list_failure_distinguishes_unreadable_from_missing_sign_in() {
        let failed = Ok(Err(StartError::Exited {
            code: Some(2),
            stderr: "could not list models".to_owned(),
        }));
        assert_eq!(
            model_list_failure(HarnessId::Codex, failed),
            Readiness::ModelsUnreadable
        );
        assert_eq!(
            model_list_failure(HarnessId::ClaudeCode, Ok(Err(StartError::NotLoggedIn))),
            Readiness::NotSignedIn,
        );
        assert_eq!(
            model_list_failure(HarnessId::Pi, Ok(Ok(SessionOptions::default()))),
            Readiness::NoModels,
        );
    }
}

/// The fake's readiness: it always runs, at this daemon's version.
fn fake_readiness() -> Readiness {
    Readiness::Ready {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        fit: ensemblr_protocol::VersionFit::Tested,
    }
}

/// The user's home directory, where the catalogue's probes run.
fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// Removes every `ENSEMBLR_*` and AppImage runtime variable this process inherited from what a Harness
/// gets (ADR 0106).
pub(super) fn without_inherited_ensemblr() -> Vec<(OsString, Option<OsString>)> {
    std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| is_scrubbed(name))
        .map(|name| (name, None))
        .collect()
}

/// Writes the Pi extension into `directory` unless it holds exactly that
/// already, and returns its path. It is the approval gate of every Pi
/// session, so one that changed is replaced; the new content is renamed
/// into place, so a Pi starting meanwhile never reads half of it.
async fn pi_extension(directory: &Path) -> io::Result<PathBuf> {
    let path = directory.join(ensemblr_pi::EXTENSION_FILE);
    let wanted = ensemblr_pi::EXTENSION.as_bytes();
    let is_file = tokio::fs::symlink_metadata(&path)
        .await
        .is_ok_and(|metadata| metadata.is_file());
    if is_file
        && tokio::fs::read(&path)
            .await
            .is_ok_and(|held| held == wanted)
    {
        return Ok(path);
    }
    tokio::fs::create_dir_all(directory).await?;
    let temporary = directory.join(format!(
        ".{}.{}",
        ensemblr_pi::EXTENSION_FILE,
        uuid::Uuid::now_v7()
    ));
    tokio::fs::write(&temporary, wanted).await?;
    tokio::fs::rename(&temporary, &path).await?;
    Ok(path)
}

#[cfg(test)]
mod tests;
