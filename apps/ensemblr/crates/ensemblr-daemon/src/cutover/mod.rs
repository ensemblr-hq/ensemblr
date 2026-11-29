//! The read-first Release cutover from Ensemblr 0.2 (ADR 0127).

mod apply;
mod evidence;
mod running;
mod scan;
mod settings;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::cutover::{CutoverFingerprint, CutoverPath, CutoverPathProblem, CutoverPlan};
use ensemblr_core::root::RootSource;
use ensemblr_protocol::settings::SettingsFailure;
use ensemblr_protocol::{CutoverClaim, CutoverOffer};
use ensemblr_protocol::{CutoverFailure, CutoverRequest, CutoverResponse, Failure, Response};

use crate::outbox::ConnectionId;
use crate::shared::Shared;

pub(crate) use evidence::preserve_config;

/// The latest automatic offer claim, including its token after disconnect.
#[derive(Debug, Default)]
pub(crate) enum Claim {
    #[default]
    Available,
    Held {
        owner: Option<ConnectionId>,
        root: PathBuf,
        token: String,
    },
    Opened {
        root: PathBuf,
        token: String,
    },
}

/// The offer for the selected root before any connection claims it.
pub(crate) fn offer(shared: &Shared) -> Option<CutoverOffer> {
    evidence::offer(&shared.config, &crate::root::current(shared))
}

/// Issues or acknowledges the automatic offer for a local `connection`.
pub(crate) fn claim(
    shared: &Shared,
    connection: ConnectionId,
    action: CutoverRequest,
) -> Result<Response, Failure> {
    let mut state = crate::state::lock(&shared.cutover_claim);
    if let CutoverRequest::Acknowledge { token } = action {
        let root = match &*state {
            Claim::Held {
                root,
                token: current,
                ..
            }
            | Claim::Opened {
                root,
                token: current,
            } if *current == token => root.clone(),
            _ => return Err(Failure::Cutover(CutoverFailure::ClaimRefused)),
        };
        *state = Claim::Opened { root, token };
        return Ok(Response::Done);
    }
    let offer = offer(shared).filter(|offer| match &*state {
        Claim::Available | Claim::Held { owner: None, .. } => true,
        Claim::Held { owner: Some(_), .. } => false,
        Claim::Opened { root, .. } => *root != evidence::identity(&offer.suggested_root),
    });
    let claim = offer.map(|offer| {
        let token = uuid::Uuid::now_v7().to_string();
        *state = Claim::Held {
            owner: Some(connection),
            root: evidence::identity(&offer.suggested_root),
            token: token.clone(),
        };
        CutoverClaim { offer, token }
    });
    Ok(Response::Cutover(CutoverResponse::Offer { claim }))
}

/// Releases ownership on disconnect while keeping the token usable until the next claim.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    let mut state = crate::state::lock(&shared.cutover_claim);
    if let Claim::Held { owner, .. } = &mut *state
        && *owner == Some(connection)
    {
        *owner = None;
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
    let _writing = shared.settings.config.writing.lock().await;
    let selected = shared.settings.config.root();
    let (root, fingerprint) = match request {
        CutoverRequest::Review {
            confirmed_root: Some(root),
        } => (root, None),
        CutoverRequest::ApplyReview {
            confirmed_root,
            fingerprint,
        } => (confirmed_root, Some(fingerprint)),
        CutoverRequest::Review {
            confirmed_root: None,
        } => return Ok(choose(selected.path.clone())),
        CutoverRequest::Decline => {
            let recording = Arc::clone(shared);
            blocking(move || evidence::decline(&recording.config)).await?;
            return Ok(Response::Done);
        }
        CutoverRequest::Claim | CutoverRequest::Acknowledge { .. } => {
            return Err(Failure::Unsupported);
        }
    };
    inspect_root(shared, &root)?;
    if selected.source == RootSource::Environment
        && evidence::identity(&selected.path) != evidence::identity(&root)
    {
        return Err(Failure::Settings(SettingsFailure::RootFromEnvironment));
    }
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
    apply_reviewed(shared, plan, transfer, fingerprint, selected.source).await
}

/// Applies the verified plan under the Settings write lock, publishing the receipt last.
async fn apply_reviewed(
    shared: &Arc<Shared>,
    plan: CutoverPlan,
    transfer: settings::Transfer,
    fingerprint: CutoverFingerprint,
    source: RootSource,
) -> Result<Response, Failure> {
    let destination = shared.config.places.config_file();
    let checking = destination.clone();
    let transfer = blocking(move || {
        transfer.verify(&checking)?;
        Ok(transfer)
    })
    .await?;
    let root = plan.facts.places.destination_root.clone();
    let path = PathBuf::from(root.as_str());
    if source == RootSource::Default
        || (source == RootSource::Stored && crate::root::current(shared) != path)
    {
        crate::root::set(shared, path).await?;
    }
    let copying = Arc::clone(shared);
    blocking(move || {
        transfer.install(&destination)?;
        crate::user_config::reload(&copying);
        Ok(())
    })
    .await?;
    let applied = apply::plan(shared, plan).await?;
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
