//! The Harnesses this daemon offers (phase 6, Builder A): each one found
//! on the login shell's `PATH` or at config.json's override, probed for
//! its version and sign-in (a [`Readiness`] code each, ADR 0115), and its
//! models kept in the catalogue, the `harness_catalogue` table between
//! runs (Concierge ADR 0091, 0094). The fake is offered as soon as
//! `Config::fake` turns it on, and is never probed.
//!
//! The rest of `sessions` asks only this: which backend runs a Harness,
//! which Harness and model a Session opens on, what the Harnesses and
//! their models are.

use std::sync::{Arc, Mutex};

use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::config::UserConfig;
use ensemblr_core::session::resolve;
use ensemblr_core::{HarnessId, ThinkingLevel};
use ensemblr_fake_harness::FakeBackend;
use ensemblr_harness::SessionOptions;
use ensemblr_protocol::{Failure, HarnessInfo};

use super::harness::HarnessBackend;
use crate::config::Config;
use crate::shared::Shared;
use crate::state::lock;

/// The Harnesses and their models.
#[derive(Debug)]
pub(crate) struct Harnesses {
    /// The backends of the Harnesses that run, in [`HarnessId::ALL`]'s
    /// order.
    backends: Mutex<Vec<HarnessBackend>>,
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
    /// The fake if `config` turns it on; the others once [`Harnesses::probe`]
    /// finds them.
    pub(crate) fn new(config: &Config) -> Self {
        let fake = config
            .fake
            .clone()
            .map(|fake| HarnessBackend::Fake(FakeBackend::new(fake)));
        Self {
            backends: Mutex::new(fake.into_iter().collect()),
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
    /// config.json's `app.models.defaultModel`'s, else the first Ready
    /// Harness's default in the order Claude Code, Codex, Pi (ADR 0110).
    /// `thinking` likewise falls back to `app.models.defaultThinkingLevel`.
    ///
    /// Phase 6 step 0 resolves `<harness>/<model>` ids only, as phase 5
    /// did; Builder A adds the catalogue and the defaults.
    ///
    /// # Errors
    ///
    /// `unknown_model` for an id no Harness runs; `harness_unavailable`
    /// for one whose Harness doesn't run here.
    pub(crate) fn choose(
        &self,
        model: Option<&str>,
        thinking: Option<ThinkingLevel>,
        config: &UserConfig,
    ) -> Result<Choice, Failure> {
        let _ = config;
        let model = model.unwrap_or_default();
        let (harness, harness_model) = resolve(model).ok_or_else(|| Failure::UnknownModel {
            model: model.to_owned(),
        })?;
        if self.backend(harness).is_none() {
            return Err(Failure::HarnessUnavailable { harness });
        }
        Ok(Choice {
            harness,
            model: Some(model.to_owned()),
            harness_model: Some(harness_model.to_owned()),
            thinking,
        })
    }

    /// Every Harness and whether it runs, in [`HarnessId::ALL`]'s order.
    #[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder A implements")]
    pub(crate) fn infos(&self) -> Vec<HarnessInfo> {
        unimplemented!("phase 6, Builder A")
    }

    /// Every model the Ready Harnesses offer.
    #[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder A implements")]
    pub(crate) fn catalogue(&self) -> Catalogue {
        unimplemented!("phase 6, Builder A")
    }

    /// The models `harness` offers, for a Session's detail.
    #[expect(dead_code, reason = "phase 6 step 0: Builder B calls it")]
    #[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder A implements")]
    pub(crate) fn models(&self, harness: HarnessId) -> Vec<ModelEntry> {
        let _ = harness;
        unimplemented!("phase 6, Builder A")
    }

    /// A live session of `harness` reported `options`: they replace its
    /// catalogue entry, keeping the defaults an earlier report named
    /// (Concierge ADR 0094).
    #[expect(dead_code, reason = "phase 6 step 0: Builder B calls it")]
    #[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder A implements")]
    pub(crate) fn offered(&self, harness: HarnessId, options: &SessionOptions) {
        let _ = (harness, options);
        unimplemented!("phase 6, Builder A")
    }

    /// Finds and probes every Harness, keeps the catalogue, and tells the
    /// hub (`Hub::put_harnesses`). The daemon runs it in the background as
    /// it starts, and `ProbeHarnesses` runs it again.
    #[expect(clippy::unused_async, reason = "phase 6 step 0: Builder A implements")]
    pub(crate) async fn probe(&self, shared: &Arc<Shared>) {
        let _ = shared;
    }
}
