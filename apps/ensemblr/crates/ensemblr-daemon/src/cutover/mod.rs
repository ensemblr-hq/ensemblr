//! The read-first Release cutover from Ensemblr 0.2 (ADR 0127).

mod apply;
mod evidence;
mod running;
mod scan;
mod settings;

use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::cutover::{CutoverPath, CutoverPathProblem, CutoverPlan};
use ensemblr_core::root::RootSource;
use ensemblr_core::setup::CheckId;
use ensemblr_protocol::settings::SettingsFailure;
use ensemblr_protocol::{CutoverClaim, CutoverOffer};
use ensemblr_protocol::{CutoverFailure, CutoverRequest, CutoverResponse, Failure, Response};

use crate::outbox::ConnectionId;
use crate::root::ConfirmedRoot;
use crate::shared::Shared;

pub(crate) use evidence::{is_applied_root, preserve_config};
pub(crate) use scan::{discover_project, validate_managed};

/// The latest automatic offer claim, including its token after disconnect.
#[derive(Debug, Default)]
pub(crate) enum Claim {
    #[default]
    Available,
    Held {
        owner: Option<ConnectionId>,
        root: ClaimRoot,
        token: String,
    },
    Opened {
        root: ClaimRoot,
        token: String,
    },
}

/// The offered root's location and directory entry at claim time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClaimRoot {
    path: PathBuf,
    entry: Option<(u64, u64)>,
}

impl ClaimRoot {
    /// Identifies the selected `path`, including a missing default root.
    fn at(path: &Path) -> Self {
        let path: PathBuf = path.components().collect();
        Self {
            path: evidence::identity(&path),
            entry: path
                .symlink_metadata()
                .ok()
                .map(|entry| (entry.dev(), entry.ino())),
        }
    }

    /// Recognizes the same path and remembers the first directory created there.
    fn accepts(&mut self, current: &Self) -> bool {
        if self.path != current.path {
            return false;
        }
        if self.entry.is_none() {
            self.entry = current.entry;
        }
        self.entry == current.entry
    }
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
        let mut root = match &*state {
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
        if !root.accepts(&ClaimRoot::at(&crate::root::current(shared))) {
            return Err(Failure::Cutover(CutoverFailure::ClaimRefused));
        }
        *state = Claim::Opened { root, token };
        return Ok(Response::Done);
    }
    let claim = offer(shared).and_then(|offer| {
        let current = ClaimRoot::at(&offer.suggested_root);
        match &mut *state {
            Claim::Held {
                owner: Some(_),
                root,
                ..
            }
            | Claim::Opened { root, .. } => {
                if root.accepts(&current) {
                    return None;
                }
            }
            Claim::Available | Claim::Held { owner: None, .. } => {}
        }
        let token = uuid::Uuid::now_v7().to_string();
        *state = Claim::Held {
            owner: Some(connection),
            root: current,
            token: token.clone(),
        };
        Some(CutoverClaim { offer, token })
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
    if request == CutoverRequest::Decline {
        let recording = Arc::clone(shared);
        blocking(move || finish_claims(&recording, || evidence::decline(&recording.config)))
            .await?;
        return Ok(Response::Done);
    }
    let applying = matches!(&request, CutoverRequest::ApplyReview { .. });
    let (_cutover, _writing) = if applying {
        (
            Some(shared.cutover.lock().await),
            Some(shared.settings.config.writing.lock().await),
        )
    } else {
        (None, None)
    };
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
        CutoverRequest::Decline | CutoverRequest::Claim | CutoverRequest::Acknowledge { .. } => {
            return Err(Failure::Unsupported);
        }
    };
    inspect_root(shared, &root)?;
    let root: PathBuf = root.components().collect();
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
    let (plan, transfer, confirmed) = blocking(move || {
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
    apply_reviewed(shared, plan, transfer, confirmed, selected.source).await
}

/// Applies the verified plan under the Settings write lock, publishing the receipt last.
async fn apply_reviewed(
    shared: &Arc<Shared>,
    plan: CutoverPlan,
    transfer: settings::Transfer,
    confirmed: ConfirmedRoot,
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
    let confirmed = Arc::new(confirmed);
    confirmed.verify(&path)?;
    validate_managed(&path)?;
    if source == RootSource::Default
        || (source == RootSource::Stored && crate::root::current(shared) != path)
    {
        crate::root::set_confirmed(shared, path.clone(), Arc::clone(&confirmed)).await?;
    }
    let copying = Arc::clone(shared);
    let checking = Arc::clone(&confirmed);
    let destination_root = path.clone();
    blocking(move || {
        checking.verify(&destination_root)?;
        transfer.install(&destination)?;
        crate::user_config::reload(&copying);
        Ok(())
    })
    .await?;
    let fingerprint = plan.fingerprint;
    let applied = apply::plan(shared, plan).await?;
    let recording = Arc::clone(shared);
    blocking(move || {
        finish_claims(&recording, || {
            confirmed.verify(&path)?;
            validate_managed(&path)?;
            evidence::record_apply(&recording.config, root, fingerprint, confirmed.identity())
        })
    })
    .await?;
    if let Err(failure) = crate::setup::recheck(shared, Some(vec![CheckId::Root])) {
        tracing::debug!(%failure, "couldn't check the migrated root");
    }
    Ok(Response::Cutover(applied))
}

/// Publishes a cutover decision atomically with respect to claim and acknowledgement.
fn finish_claims(
    shared: &Shared,
    record: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    let mut state = crate::state::lock(&shared.cutover_claim);
    record()?;
    *state = Claim::Available;
    Ok(())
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use ensemblr_core::paths::Places;

    use super::{CutoverFailure, Failure, RootSource, Shared, apply_reviewed, scan};

    /// A replacement root is refused after a successful rescan, even with no records.
    #[tokio::test]
    async fn empty_apply_refuses_root_swaps_after_rescan() {
        for replace_with_link in [false, true] {
            let fixture = tempfile::tempdir().unwrap();
            let mut config =
                crate::Config::new(Places::under(fixture.path())).without_file_watching();
            config.harnesses = false;
            config.harness_homes.home = fixture.path().join("home");
            config.harness_homes.codex = fixture.path().join("codex");
            config.harness_homes.pi = fixture.path().join("pi");
            let root = fixture.path().join("legacy");
            fs::create_dir(&root).unwrap();
            let data = config.places.data_dir.clone();
            let shared = Shared::open(config).unwrap();
            let _writing = shared.settings.config.writing.lock().await;
            let (plan, transfer, confirmed) = scan::plan(&shared, &root).unwrap();
            assert_eq!(plan.facts.projects.as_slice(), &[]);
            assert_eq!(plan.facts.workspaces.as_slice(), &[]);

            let moved = fixture.path().join("moved");
            fs::rename(&root, &moved).unwrap();
            if replace_with_link {
                symlink(&moved, &root).unwrap();
            } else {
                fs::create_dir(&root).unwrap();
            }
            assert_eq!(
                apply_reviewed(&shared, plan, transfer, confirmed, RootSource::Default).await,
                Err(Failure::Cutover(CutoverFailure::RootChanged))
            );
            assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
            assert_eq!(crate::root::current(&shared), shared.config.places.root);
            assert!(!data.join("cutover-applied").exists());
            shared.close();
        }
    }
}
