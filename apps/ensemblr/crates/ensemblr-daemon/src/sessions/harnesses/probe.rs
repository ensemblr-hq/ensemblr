//! Finding each Harness: its program, its version and sign-in, and the models
//! it offers.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use ensemblr_claude::CliBackend;
use ensemblr_codex::CodexBackend;
use ensemblr_core::HarnessId;
use ensemblr_core::config::UserConfig;
use ensemblr_harness::SpawnSettings;
use ensemblr_muse::MuseBackend;
use ensemblr_pi::{HomeWatch, PiBackend};
use ensemblr_protocol::Readiness;
use tokio::task::JoinSet;
use tokio::time::timeout;

use super::readiness::{self, Probed, Program};
use super::{
    CATALOGUE_TIMEOUT, Found, Harnesses, PI_DIRECTORY, Probe, READINESS_TIMEOUT, can_run,
    catalogue, commands, is_passing, model_list_failure, probe_again, without_inherited_ensemblr,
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
        tokio::join!(
            Box::pin(self.probe_one(shared, HarnessId::ClaudeCode, &config, Probe::Asked)),
            Box::pin(self.probe_one(shared, HarnessId::Codex, &config, Probe::Asked)),
            Box::pin(self.probe_one(shared, HarnessId::Pi, &config, Probe::Asked)),
            Box::pin(self.probe_one(shared, HarnessId::Muse, &config, Probe::Asked)),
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

    /// Probes `harness` as `config` names it: whether it runs, then which
    /// models it offers. One that runs already stays as it was until its list
    /// is back, and after a `why` of [`Probe::Relist`] also when it couldn't be
    /// asked.
    pub(super) async fn probe_one(
        &self,
        shared: &Arc<Shared>,
        harness: HarnessId,
        config: &UserConfig,
        why: Probe,
    ) {
        let runs = self.backend(harness).is_some();
        let at = readiness::program_override(config, harness);
        let probed = timeout(READINESS_TIMEOUT, readiness::probe(harness, at))
            .await
            .unwrap_or(Probed {
                readiness: Readiness::ProbeTimedOut,
                program: None,
            });
        let backend = match (&probed.readiness, &probed.program) {
            (Readiness::Ready { .. }, Some(program)) => self.backend_for(shared, program).await,
            _ => None,
        };
        let found = Found {
            readiness: probed.readiness,
            program: probed
                .program
                .as_ref()
                .map(|program| program.path().to_owned()),
        };
        let (found, backend) = if let Some(backend) = backend {
            if !runs {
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
            }
            let readiness = self
                .list_models(shared, harness, &backend, found.readiness)
                .await;
            let can_run = can_run(harness, &readiness);
            (Found { readiness, ..found }, can_run.then_some(backend))
        } else {
            let readiness = if found.readiness.is_ready() {
                Readiness::ModelsUnreadable
            } else {
                found.readiness
            };
            (Found { readiness, ..found }, None)
        };
        if runs && why == Probe::Relist && is_passing(&found.readiness) {
            tracing::warn!(
                harness = harness.word(),
                readiness = ?found.readiness,
                "couldn't list a Harness's models again; the last list stays"
            );
            return;
        }
        self.put(harness, found, backend);
        shared.live.hub.put_harnesses(self.infos());
    }

    /// Follows Pi's home at `pi_home`: each sign-in there lists Pi's models
    /// again (ADR 0327). The home followed before is let go of when Pi has
    /// moved to another. Call it before a listing, so that no sign-in falls
    /// between the two. Nothing is followed while `Config::watch_files` is off.
    /// It doesn't keep the daemon's state while it waits, which would hold up
    /// the daemon's stop.
    ///
    /// The listing runs in a task of its own, since it may be the one that
    /// finds Pi's home moved and ends this task.
    async fn follow_pi(&self, shared: &Arc<Shared>, pi_home: &Path) {
        let followed = lock(&self.pi_watch)
            .as_ref()
            .is_some_and(|(home, _)| home == pi_home);
        if followed || !shared.config.watch_files {
            return;
        }
        let home = pi_home.to_owned();
        let watch = match tokio::task::spawn_blocking(move || HomeWatch::start(&home)).await {
            Ok(Ok(watch)) => watch,
            Ok(Err(error)) => {
                tracing::warn!(%error, "couldn't watch for Pi's sign-ins");
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't watch for Pi's sign-ins");
                return;
            }
        };
        let daemon = Arc::downgrade(shared);
        let mut following = JoinSet::new();
        following.spawn(watch.follow(move || {
            let listing = daemon
                .upgrade()
                .map(|shared| probe_again(&shared, HarnessId::Pi, Probe::Relist));
            async move {
                if let Some(listing) = listing {
                    let _ended = listing.await;
                }
            }
        }));
        *lock(&self.pi_watch) = Some((pi_home.to_owned(), following));
    }

    /// The backend that runs `program`, its process groups on the ledger of the
    /// daemon in `shared` (ADR 0203). Claude Code's context meter reads against the
    /// window it compacts at (ADR 0176). Pi's own folder is followed from here on
    /// ([`Self::follow_pi`]).
    /// Returns `None` when Pi's extension or Muse Code's data folder can't be
    /// written.
    async fn backend_for(&self, shared: &Arc<Shared>, program: &Program) -> Option<HarnessBackend> {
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
                let home = &shared.config.harness_homes.home;
                self.follow_pi(shared, &pi.sign_in_directory(home)).await;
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

    /// Lists `backend`'s models in the home directory and keeps them for
    /// `harness`, telling the hub when they changed. Returns `ready` once they
    /// are listed, else why they aren't. Claude Code, Codex and Muse Code can
    /// still open a known model or resume a conversation when discovery fails.
    /// Pi needs an eligible model.
    async fn list_models(
        &self,
        shared: &Shared,
        harness: HarnessId,
        backend: &HarnessBackend,
        ready: Readiness,
    ) -> Readiness {
        let settings = SpawnSettings {
            contributor_mode: contributor_mode(shared, None),
            environment: without_inherited_ensemblr(),
            ..SpawnSettings::new(&shared.config.harness_homes.home)
        };
        let started = Instant::now();
        let listed = timeout(CATALOGUE_TIMEOUT, catalogue::offered(backend, &settings)).await;
        match listed {
            Ok(Ok(options)) if !options.models.is_empty() => {
                let models = catalogue::entries(harness, &options);
                catalogue::save(shared, harness, &models, &options);
                lock(&self.listed).insert(harness, started);
                lock(&self.commands).insert((None, harness), commands(&options));
                if self.keep_models(harness, models) {
                    shared.live.hub.models_changed();
                }
                ready
            }
            outcome => model_list_failure(harness, outcome),
        }
    }
}
