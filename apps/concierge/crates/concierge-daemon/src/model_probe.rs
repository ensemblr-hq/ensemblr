//! The model probe: a short-lived `codex`, `pi`, `muse` and, without a warm
//! spare, `claude` that only list their models, so the composer offers them
//! before a Task on any has sent its first message.
//!
//! Claude Code's list comes early from the warm spare, and again from each
//! spare that replaces it. Codex's and Pi's come from a Task's own session
//! otherwise, and the store keeps the latest for the next start, so on a fresh
//! install neither lists anything until a Task runs. Once the daemon starts, it starts each it
//! has in the home directory at Full access, with no sandbox, reads its
//! models, the one a session that names none runs on and the thinking
//! level it runs each at, reports them as that Harness's offer and stops
//! it. It never sends a message, never starts a Codex thread and never
//! keeps a Pi session, so it costs no API usage. A probe that fails, or
//! finds no model, is logged and forgotten: what the store kept stands.
//!
//! While the daemon runs, Pi's models are listed again after each change to
//! its sign-ins, and Codex's and Muse Code's every few hours (ADR 0327). So are
//! Claude Code's when no warm spare listed them in that time: none starts while
//! Ensemblr is installed, or with the spare turned off. That `claude` starts
//! with the Connectors of a new Chat, so a server that is off stays off
//! (ADR 0056).

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::Harness;
use ensemblr_harness::{SessionOptions, SpawnSettings, StartError};
use ensemblr_pi::HomeWatch;
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

use crate::connectors;
use crate::registry::Shared;
use ensemblr_base::describe;

/// Lists Codex's, Pi's and Muse Code's models in the background, each that
/// `shared` has, until the daemon is `stopping`: now, then Pi's after each
/// sign-in and the others' `every` so often, Claude Code's among them unless a
/// warm spare listed them in that time. Without `every` it lists none.
pub(crate) fn probe_after_start(
    shared: &Arc<Shared>,
    every: Option<Duration>,
    stopping: &watch::Receiver<bool>,
) {
    let Some(every) = every else {
        return;
    };
    for harness in [Harness::Codex, Harness::Muse] {
        if shared.has_harness(harness) {
            let probing = Arc::clone(shared);
            let listing = async move {
                loop {
                    run(&probing, harness).await;
                    sleep(every).await;
                }
            };
            shared.tasks.spawn(until_stop(stopping.clone(), listing));
        }
    }
    if shared.has_harness(Harness::ClaudeCode) {
        let listing = stand_in_for_the_spare(Arc::clone(shared), every);
        shared.tasks.spawn(until_stop(stopping.clone(), listing));
    }
    if let Some(pi) = &shared.pi {
        let pi_home = pi.pi().sign_in_directory(shared.layout.home());
        let listing = follow_pi(Arc::clone(shared), pi_home);
        shared.tasks.spawn(until_stop(stopping.clone(), listing));
    }
}

/// Lists Claude Code's models `every` so often, when nothing else has in that
/// time.
async fn stand_in_for_the_spare(shared: Arc<Shared>, every: Duration) {
    loop {
        sleep(every).await;
        if !shared.offered.listed_within(every) {
            run(&shared, Harness::ClaudeCode).await;
        }
    }
}

/// Runs `listing` until the daemon is `stopping`, then drops it: it holds the
/// daemon's state, which the store waits for before it closes.
async fn until_stop(mut stopping: watch::Receiver<bool>, listing: impl Future<Output = ()>) {
    tokio::select! {
        () = listing => {}
        _ = stopping.wait_for(|stopping| *stopping) => {}
    }
}

/// Lists Pi's models, and again after each sign-in in its home `pi_home`. The
/// watch starts first, so that no sign-in falls between the two. Returns only
/// when the home can't be watched.
async fn follow_pi(shared: Arc<Shared>, pi_home: PathBuf) {
    let watch = tokio::task::spawn_blocking(move || HomeWatch::start(&pi_home)).await;
    run(&shared, Harness::Pi).await;
    let error = match watch {
        Ok(Ok(watch)) => {
            let again = || {
                let shared = Arc::clone(&shared);
                async move { run(&shared, Harness::Pi).await }
            };
            return watch.follow(again).await;
        }
        Ok(Err(error)) => describe(&error),
        Err(error) => describe(&error),
    };
    tracing::warn!(%error, "couldn't watch for Pi's sign-ins; its models are listed again when Concierge starts");
}

/// Probes `harness` and reports what it offers.
async fn run(shared: &Shared, harness: Harness) {
    let started = Instant::now();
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
    if shared.offered_by(harness).list(&offered, started) {
        shared.publish_models();
    }
}

/// What `harness` offers in the home directory; `None` when this Machine
/// doesn't have it, or what Claude Code's new Chats may connect to can't be
/// read.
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
            Some(muse) => muse.offered_with(&SpawnSettings::new(home)).await.map(Some),
            None => Ok(None),
        },
        Harness::ClaudeCode => {
            let connectors = connectors::for_plain_chat(shared).await;
            let (Some(claude), Some(connectors)) = (&shared.backend, connectors) else {
                return Ok(None);
            };
            let settings = connectors::listing_settings(home, &connectors.denied);
            claude.offered_with(&settings).await.map(Some)
        }
    }
}
