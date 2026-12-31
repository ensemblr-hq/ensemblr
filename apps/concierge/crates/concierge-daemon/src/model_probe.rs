//! The model probe: a short-lived `codex`, `pi` and `muse` that only list their
//! models, so the composer offers them before a Task on either has sent
//! its first message.
//!
//! Claude Code's list comes early from the warm spare. Codex's and Pi's
//! come from a Task's own session otherwise, and the store keeps the
//! latest for the next start, so on a fresh install neither lists
//! anything until a Task runs. Once the daemon starts, it starts each it
//! has in the home directory at Full access, with no sandbox, reads its
//! models, the one a session that names none runs on and the thinking
//! level it runs each at, reports them as that Harness's offer and stops
//! it. It never sends a message, never starts a Codex thread and never
//! keeps a Pi session, so it costs no API usage. A probe that fails, or
//! finds no model, is logged and forgotten: what the store kept stands.

use std::sync::Arc;

use concierge_core::Harness;
use ensemblr_harness::{SessionOptions, SpawnSettings, StartError};

use crate::registry::Shared;
use ensemblr_base::describe;

/// Lists Codex's, Pi's and Muse Code's models in the background, each it has, when
/// `enabled`.
pub(crate) fn probe_after_start(shared: &Arc<Shared>, enabled: bool) {
    if !enabled {
        return;
    }
    for harness in [Harness::Codex, Harness::Pi, Harness::Muse] {
        if !shared.has_harness(harness) {
            continue;
        }
        let shared = Arc::clone(shared);
        shared
            .tasks
            .clone()
            .spawn(async move { run(&shared, harness).await });
    }
}

/// Probes `harness` and reports what it offers.
async fn run(shared: &Shared, harness: Harness) {
    let offered = match probe(shared, harness).await {
        Ok(Some(offered)) if !offered.models.is_empty() => offered,
        Ok(_) => {
            tracing::info!(harness = harness.word(), "the model probe found no models");
            return;
        }
        Err(error) => {
            tracing::info!(
                harness = harness.word(),
                error = %describe(&error),
                "couldn't list the Harness's models"
            );
            return;
        }
    };
    if shared.is_stopping() {
        return;
    }
    tracing::info!(
        harness = harness.word(),
        models = offered.models.len(),
        "listed the Harness's models"
    );
    shared.offered_by(harness).report(&offered);
}

/// What `harness` offers in the home directory; `None` when it isn't one
/// the probe starts or this Machine doesn't have it.
async fn probe(shared: &Shared, harness: Harness) -> Result<Option<SessionOptions>, StartError> {
    let home = shared.layout.home();
    match harness {
        Harness::Codex => match &shared.codex {
            Some(codex) => codex.offered(home).await.map(Some),
            None => Ok(None),
        },
        Harness::Pi => match &shared.pi {
            Some(pi) => pi.offered(home).await.map(Some),
            None => Ok(None),
        },
        Harness::Muse => match &shared.muse {
            Some(muse) => muse
                .offered_with(&SpawnSettings::new(home))
                .await
                .map(Some),
            None => Ok(None),
        },
        Harness::ClaudeCode => Ok(None),
    }
}
