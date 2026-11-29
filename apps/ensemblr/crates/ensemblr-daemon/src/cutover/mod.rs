//! The read-first Release cutover from Ensemblr 0.2 (ADR 0127).

mod apply;
mod evidence;
mod running;
mod scan;
mod settings;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::cutover::{CutoverPath, CutoverPathProblem};
use ensemblr_protocol::CutoverOffer;
use ensemblr_protocol::{CutoverFailure, CutoverRequest, CutoverResponse, Failure, Response};

use crate::outbox::ConnectionId;
use crate::shared::Shared;

pub(crate) use evidence::preserve_config;

/// A single connection's unacknowledged offer, or the root whose review opened.
#[derive(Debug, Default)]
pub(crate) enum Claim {
    #[default]
    Available,
    Held(ConnectionId, PathBuf),
    Opened(PathBuf),
}

/// The offer for the selected root before any connection claims it.
pub(crate) fn offer(shared: &Shared) -> Option<CutoverOffer> {
    evidence::offer(&shared.config, &crate::root::current(shared))
}

/// Claims a pending offer on `connection`, or acknowledges its claim.
pub(crate) fn claim(shared: &Shared, connection: ConnectionId, acknowledge: bool) -> Response {
    let mut state = crate::state::lock(&shared.cutover_claim);
    if acknowledge {
        if let Claim::Held(owner, root) = &*state
            && *owner == connection
        {
            *state = Claim::Opened(root.clone());
        }
        return Response::Done;
    }
    let offer = offer(shared).filter(|offer| match &*state {
        Claim::Available => true,
        Claim::Held(..) => false,
        Claim::Opened(root) => *root != ensemblr_protocol::places::physical(&offer.suggested_root),
    });
    if let Some(offer) = &offer {
        *state = Claim::Held(
            connection,
            ensemblr_protocol::places::physical(&offer.suggested_root),
        );
    }
    Response::Cutover(CutoverResponse::Offer { offer })
}

/// Releases an unacknowledged claim when its `connection` goes away.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    let mut state = crate::state::lock(&shared.cutover_claim);
    if matches!(*state, Claim::Held(owner, _) if owner == connection) {
        *state = Claim::Available;
    }
}

/// Answers a client's reviewed cutover request, or returns a typed refusal.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: CutoverRequest,
) -> Result<Response, Failure> {
    if !shared.config.product.is_release_build() {
        return Err(Failure::Cutover(CutoverFailure::WrongChannel {
            channel: shared.config.product.channel,
        }));
    }
    let _cutover = shared.cutover.lock().await;
    let suggested = crate::root::current(shared);
    let (root, fingerprint) = match request {
        CutoverRequest::DryRun => (suggested.clone(), None),
        CutoverRequest::Apply { fingerprint } => (suggested.clone(), Some(fingerprint)),
        CutoverRequest::Review {
            confirmed_root: Some(root),
        } => (root, None),
        CutoverRequest::ApplyReview {
            confirmed_root,
            fingerprint,
        } => (confirmed_root, Some(fingerprint)),
        CutoverRequest::Review {
            confirmed_root: None,
        } => return Ok(choose(suggested)),
        CutoverRequest::Decline => {
            let recording = Arc::clone(shared);
            blocking(move || evidence::decline(&recording.config)).await?;
            return Ok(Response::Done);
        }
        CutoverRequest::Claim | CutoverRequest::Acknowledge => return Err(Failure::Unsupported),
    };
    inspect_root(shared, &root)?;
    if root
        .symlink_metadata()
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    {
        return Ok(choose(root));
    }
    let scanning = Arc::clone(shared);
    let (plan, transfer) = blocking(move || {
        if running::legacy(&evidence::config_dir(&scanning.config)) {
            return Err(Failure::Cutover(CutoverFailure::LegacyRunning));
        }
        scan::plan(&scanning, &root)
    })
    .await?;
    let Some(fingerprint) = fingerprint else {
        return Ok(Response::Cutover(CutoverResponse::Plan { plan }));
    };
    if plan.fingerprint != fingerprint {
        return Err(Failure::Cutover(CutoverFailure::StalePlan {
            expected: fingerprint,
            actual: plan.fingerprint,
        }));
    }
    let root = plan.facts.places.source_root.clone();
    let applied = apply::plan(shared, plan).await?;
    let copying = Arc::clone(shared);
    blocking(move || {
        let _writing = copying.settings.config.writing.blocking_lock();
        transfer.install(&copying.config.places.config_file())?;
        crate::user_config::reload(&copying);
        Ok(())
    })
    .await?;
    let recording = Arc::clone(shared);
    blocking(move || evidence::record_apply(&recording.config, root, fingerprint)).await?;
    Ok(Response::Cutover(applied))
}

/// Answers with the root the user needs to confirm or replace.
fn choose(suggested_root: PathBuf) -> Response {
    Response::Cutover(CutoverResponse::ChooseRoot { suggested_root })
}

/// Validates `root` and refuses paths in protected namespaces.
fn inspect_root(shared: &Shared, root: &Path) -> Result<(), Failure> {
    let problem = |path_problem| Failure::Cutover(CutoverFailure::UnsafeSource { path_problem });
    CutoverPath::from_path(root).map_err(problem)?;
    let only = ensemblr_core::paths::Places {
        root: root.to_owned(),
        ..shared.config.places.clone()
    };
    if let Some(home) = ensemblr_protocol::places::home()
        && crate::daemon::forbidden_places(&only, &home, &shared.config.isolation).is_some()
    {
        return Err(problem(CutoverPathProblem::EscapesRoot));
    }
    Ok(())
}

/// Runs filesystem work off the runtime and maps a failed join to an internal error.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(work).await.map_err(|error| {
        tracing::error!(%error, "the cutover task failed");
        Failure::Internal
    })?
}
