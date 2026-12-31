//! Finding each Harness: its program, its version and sign-in, and the models
//! it offers.

use std::path::Path;
use std::sync::Arc;

use ensemblr_claude::CliBackend;
use ensemblr_codex::CodexBackend;
use ensemblr_core::HarnessId;
use ensemblr_core::config::UserConfig;
use ensemblr_harness::SpawnSettings;
use ensemblr_muse::MuseBackend;
use ensemblr_pi::PiBackend;
use ensemblr_protocol::Readiness;
use tokio::time::timeout;

use super::readiness::{self, Probed, Program};
use super::{
    CATALOGUE_TIMEOUT, Found, Harnesses, PI_DIRECTORY, READINESS_TIMEOUT, can_run, catalogue,
    commands, home, model_list_failure, without_inherited_ensemblr,
};
use crate::sessions::contributor_mode;
use crate::sessions::harness::HarnessBackend;
use crate::shared::Shared;
use crate::state::lock;

impl Harnesses {
    /// Finds and probes every Harness, keeps the catalogue, and tells the
    /// hub (`Hub::put_harnesses`). The daemon runs it in the background as
    /// it starts, and `ProbeHarnesses` runs it again.
    /// Starts are boxed so their large futures do not enlarge every request.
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
        tokio::join!(
            Box::pin(self.probe_one(shared, HarnessId::ClaudeCode, &config, &home)),
            Box::pin(self.probe_one(shared, HarnessId::Codex, &config, &home)),
            Box::pin(self.probe_one(shared, HarnessId::Pi, &config, &home)),
            Box::pin(self.probe_one(shared, HarnessId::Muse, &config, &home)),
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
    pub(super) async fn probe_one(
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

    /// The backend that runs `program`, its process groups on the ledger of the
    /// daemon in `shared` (ADR 0203). Claude Code's context meter reads against the
    /// window it compacts at (ADR 0176); `home` is where Pi looks for its own folder.
    /// Returns `None` when Pi's extension or Muse Code's data folder can't be
    /// written.
    async fn backend_for(
        &self,
        shared: &Arc<Shared>,
        program: &Program,
        home: &Path,
    ) -> Option<HarnessBackend> {
        let ledger = crate::leftovers::ledger(shared);
        match program {
            Program::Claude(cli) => Some(HarnessBackend::ClaudeCode(
                CliBackend::new(cli.clone())
                    .reading_compact_window()
                    .with_ledger(ledger),
            )),
            Program::Codex(codex) => Some(HarnessBackend::Codex(
                CodexBackend::new(codex.clone()).with_ledger(ledger),
            )),
            Program::Muse(muse) => {
                let data = shared.config.harness_homes.muse.clone();
                match ensemblr_host::files::private_directory(&data) {
                    Ok(()) => Some(HarnessBackend::Muse(
                        MuseBackend::new(muse.clone(), data).with_ledger(ledger),
                    )),
                    Err(error) => {
                        tracing::warn!(harness = HarnessId::Muse.word(), %error, "couldn't make Muse Code's data folder");
                        None
                    }
                }
            }
            Program::Pi(pi) => {
                let directory = shared.config.places.data_dir.join(PI_DIRECTORY);
                match ensemblr_pi::install_extension(&directory).await {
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
    /// for `harness`. Claude Code, Codex and Muse Code can still open a known model or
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
            contributor_mode: contributor_mode(shared, None),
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
        let runs = can_run(harness, &readiness);
        self.put(
            harness,
            Found { readiness, ..found },
            runs.then(|| backend.clone()),
        );
    }
}
