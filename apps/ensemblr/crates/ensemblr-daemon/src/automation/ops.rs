//! The socket's requests about Project automations (ADR 0250): list,
//! refresh, enable, disable, run now and logs. Only the socket reaches them,
//! which ADR 0237 closes to a marked process, and the Control layer has no op
//! for any of them, so an agent can't turn an automation on or run one
//! (security rules 1 and 6).

use std::future::Future;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::pin::Pin;
use std::sync::Arc;

use ensemblr_core::automation::declaration::{Automation, Shown};
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::{
    AutomationFailure, AutomationRequest, AutomationResponse, AutomationRunView, AutomationView,
    Failure, LOG_MAX, PickupRepository, Response,
};

use super::permit::permit;
use super::run::{self, Mode, Refused};
use super::{checkout, fetch, pickup, places, store, view};
use crate::fleet::runner;
use crate::integrations::links;
use crate::shared::Shared;
use crate::store::StoreError;

/// What a handler answers.
type Answer = Result<Response, Failure>;

/// Maximum fresh Fleet asks for Run now before returning its remaining admission hold.
const RUN_NOW_ATTEMPTS: usize = 3;

/// Answers `request` about a Project's automations.
///
/// The future is boxed on purpose: [`route`]'s holds every handler's, down to
/// the fetch and the compute queue, so a caller that held it inline would
/// carry that whole chain in its layout (see `crate::ops::handle`).
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `request` - the request.
///
/// # Errors
///
/// A [`Failure`]: an unknown Project, or an [`AutomationFailure`] saying why
/// the request was refused.
pub(crate) fn handle(
    shared: &Arc<Shared>,
    request: AutomationRequest,
) -> Pin<Box<dyn Future<Output = Answer> + Send + '_>> {
    Box::pin(route(shared, request))
}

/// Answers `request` with the handler of its kind.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `request` - the request.
///
/// # Errors
///
/// A [`Failure`]: an unknown Project, or an [`AutomationFailure`] saying why
/// the request was refused.
async fn route(shared: &Arc<Shared>, request: AutomationRequest) -> Answer {
    if let Some(project) = project_of(&request) {
        ensure_project(shared, project)?;
    }
    let answer = match request {
        AutomationRequest::List { project } => {
            view::name_repository(shared, project).await;
            list(shared, project).map_err(Denied::Refused)
        }
        AutomationRequest::Refresh { project } => refresh(shared, project).await,
        AutomationRequest::Enable {
            project,
            automation,
            shown,
        } => enable(shared, project, automation, &shown).await,
        AutomationRequest::Disable {
            project,
            automation,
        } => disable(shared, project, automation)
            .await
            .map_err(Denied::Refused),
        AutomationRequest::RunNow {
            project,
            automation,
        } => run_now(shared, project, automation).await,
        AutomationRequest::Logs {
            project,
            automation,
            run,
        } => logs(shared, project, automation, run).map_err(Denied::Refused),
        AutomationRequest::Runs {
            project,
            automation,
            before,
        } => runs(shared, project, automation, before).map_err(Denied::Refused),
        AutomationRequest::Overview => overview(shared).map_err(Denied::Refused),
        AutomationRequest::Host
        | AutomationRequest::SetLimit { .. }
        | AutomationRequest::SelectMachine { .. }
        | AutomationRequest::GiveUpMachine { .. } => runner::answer(shared, request)
            .await
            .map(AutomationResponse::Host)
            .map_err(Denied::Failed),
        AutomationRequest::ForgeLabels { .. } => {
            return Err(Failure::Unsupported);
        }
    };
    answer
        .map(Response::Automation)
        .map_err(|denied| match denied {
            Denied::Removed(project) => Failure::UnknownProject { project },
            Denied::Refused(failure) => Failure::Automation(failure),
            Denied::Failed(failure) => failure,
        })
}

/// Reads a history page of `project`'s `automation`, continuing before `before`, with pickup reports attached under one store guard.
/// Returns the page or `UnknownRun` for an expired, foreign or mismatched cursor.
///
/// # Errors
///
/// An [`AutomationFailure`] when the store cannot be read or the cursor is unknown.
fn runs(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    before: Option<AutomationRunId>,
) -> Result<AutomationResponse, AutomationFailure> {
    let guard = shared.state.store();
    let (mut runs, next) = store::runs_before(&guard, project, automation, before)
        .map_err(store_failed)?
        .ok_or(AutomationFailure::UnknownRun)?;
    for run in &mut runs {
        pickup::report::attach(&guard, run).map_err(store_failed)?;
    }
    Ok(AutomationResponse::Runs { runs, next })
}

/// Why a request was turned away.
enum Denied {
    /// The Project was removed while the request waited.
    Removed(ProjectId),
    /// An [`AutomationFailure`] says why.
    Refused(AutomationFailure),
    /// Another part of the daemon, such as the compute queue, refused it, with
    /// its own refusal.
    Failed(Failure),
}

impl From<AutomationFailure> for Denied {
    /// Wraps a refusal the request itself earned.
    fn from(failure: AutomationFailure) -> Self {
        Self::Refused(failure)
    }
}

/// The Project `request` is about, when it names one.
const fn project_of(request: &AutomationRequest) -> Option<ProjectId> {
    match request {
        AutomationRequest::List { project }
        | AutomationRequest::Refresh { project }
        | AutomationRequest::Enable { project, .. }
        | AutomationRequest::Disable { project, .. }
        | AutomationRequest::RunNow { project, .. }
        | AutomationRequest::Runs { project, .. }
        | AutomationRequest::Logs { project, .. }
        | AutomationRequest::ForgeLabels { project } => Some(*project),
        AutomationRequest::Overview
        | AutomationRequest::Host
        | AutomationRequest::SetLimit { .. }
        | AutomationRequest::SelectMachine { .. }
        | AutomationRequest::GiveUpMachine { .. } => None,
    }
}

/// Refuses a Project the daemon doesn't know.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project a request names.
///
/// # Errors
///
/// [`Failure::UnknownProject`] when no record holds it. Called again under
/// the Project's gate, which a removal holds until the Project is out of the
/// records, it sees a removal that finished meanwhile.
fn ensure_project(shared: &Shared, project: ProjectId) -> Result<(), Failure> {
    if shared.state.records().projects.contains_key(&project) {
        Ok(())
    } else {
        Err(Failure::UnknownProject { project })
    }
}

/// Logs a store error and answers the refusal the user sees. It takes the
/// error by value to serve as a `map_err` adapter.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a map_err adapter receives the error by value"
)]
/// Logs a store error and answers the refusal the user sees.
///
/// # Arguments
///
/// * `error` - the store's error.
///
/// # Returns
///
/// [`AutomationFailure::StoreFailed`].
fn store_failed(error: StoreError) -> AutomationFailure {
    tracing::warn!(%error, "the automation store failed");
    AutomationFailure::StoreFailed
}

/// `List`.
fn list(shared: &Shared, project: ProjectId) -> Result<AutomationResponse, AutomationFailure> {
    view::list(shared, project)
        .map(AutomationResponse::Listed)
        .map_err(store_failed)
}

/// Lists what every Project declares using only cached facts in `shared`. One
/// that was never read is left out: an empty list says that it declares nothing.
///
/// # Errors
/// Returns a store refusal when a Project's stored state cannot be read.
fn overview(shared: &Shared) -> Result<AutomationResponse, AutomationFailure> {
    let projects: Vec<ProjectId> = shared.state.records().projects.keys().copied().collect();
    let lists = projects
        .into_iter()
        .map(|project| view::list(shared, project))
        .collect::<Result<Vec<_>, _>>()
        .map_err(store_failed)?;
    Ok(AutomationResponse::Overview {
        projects: lists
            .into_iter()
            .filter(|list| !list.automations.is_empty() || list.fetch_error.is_none())
            .collect(),
    })
}

/// `Refresh`: fetches the checkout when no run holds the Project, then lists.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Errors
///
/// [`Denied`] when the Project was removed while the request waited for its
/// gate, or the store fails.
async fn refresh(shared: &Arc<Shared>, project: ProjectId) -> Result<AutomationResponse, Denied> {
    let fetched = {
        let gate = shared.automations.gate(project);
        let _held = gate.lock().await;
        ensure_exists(shared, project)?;
        store::active(&shared.state.store(), project)
            .map_err(store_failed)?
            .is_none()
            && fetch::refresh(shared, project).await.is_ok()
    };
    if fetched && let Err(error) = pickup::takes::refresh(shared, project).await {
        tracing::warn!(%project, %error, "couldn't refresh pickup source publication");
    }
    view::name_repository(shared, project).await;
    Ok(list(shared, project)?)
}

/// Refuses a Project whose removal finished while the caller waited for its
/// gate.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Errors
///
/// [`Denied::Removed`] when no record holds it.
fn ensure_exists(shared: &Shared, project: ProjectId) -> Result<(), Denied> {
    if shared.state.records().projects.contains_key(&project) {
        Ok(())
    } else {
        Err(Denied::Removed(project))
    }
}

/// What the checkout of `project` declares for `automation`, as `shared`'s
/// cache holds it; `None` when it declares none.
fn declared_of(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
) -> Option<Automation> {
    shared
        .automations
        .cached(shared, project)
        .declared
        .and_then(|declared| declared.get(&automation).cloned())
}

/// Reads the repository `project`'s pickups take issues from, publishes the
/// domains of the one being turned on with the others', and asks the Fleet. All
/// of it waits for a network, so the caller doesn't hold the Project's gate.
///
/// # Errors
///
/// [`AutomationFailure::StoreFailed`] when the domains can't be published.
async fn prepare(
    shared: &Arc<Shared>,
    project: ProjectId,
) -> Result<Option<PickupRepository>, AutomationFailure> {
    let repository = view::name_repository(shared, project).await;
    pickup::takes::refresh(shared, project)
        .await
        .map_err(store_failed)?;
    runner::ask(shared).await;
    Ok(repository)
}

/// `Enable`: turns `automation` on, recording the fingerprint of what the user
/// was shown. The checkout is fetched first when the Project is idle, and what is
/// declared, the Issue links in effect and, for a pickup, the repository its
/// issues come from are compared after the last wait, so one changed since the
/// user saw it is refused rather than approved unseen, and
/// the apps are told how it stands now. So is one that this Machine joined or
/// left a Fleet during: leaving turned everything off, and this mustn't turn it
/// on again. It works on a Machine that isn't the one that runs automations (ADR
/// 0276).
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to turn on.
/// * `shown` - what the user was shown.
///
/// # Errors
///
/// [`Denied`] when the Project was removed while the request waited for its
/// gate, or an [`AutomationFailure`] says why nothing was turned on.
async fn enable(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    shown: &Shown,
) -> Result<AutomationResponse, Denied> {
    let membership = runner::membership(shared);
    let gate = shared.automations.gate(project);
    let pickup = matches!(shown, Shown::Pickup { .. });
    {
        let _held = gate.lock().await;
        ensure_exists(shared, project)?;
        if pickup {
            runner::repository(shared, project).map_err(|held| runner::refusal(shared, held))?;
        }
        refresh_if_idle(shared, project).await?;
    }
    let _candidate = pickup.then(|| pickup::takes::Candidate::new(shared, project, automation));
    let repository = if pickup {
        prepare(shared, project).await?
    } else {
        None
    };
    {
        let _held = gate.lock().await;
        ensure_exists(shared, project)?;
        let origin = runner::repository(shared, project);
        let _turn = runner::still(shared, membership)
            .await
            .ok_or_else(|| runner::moved_on(shared))?;
        let declared = declared_of(shared, project, automation)
            .ok_or(AutomationFailure::Unknown { automation })?;
        let links = view::ProjectLinks::of(shared, project);
        let repository = match repository {
            Some(PickupRepository::Unknown { why }) => {
                view::push(shared, project);
                let why = Box::new(why);
                return Err(AutomationFailure::RepositoryUnknown { automation, why }.into());
            }
            Some(PickupRepository::Read { name }) => name,
            None => None,
        };
        if declared.action.shown(links.shown(), repository.as_deref()) != *shown {
            view::push(shared, project);
            return Err(AutomationFailure::CommandChanged { automation }.into());
        }
        if pickup {
            check_overlap(shared, origin)?;
        }
        let now = shared.automations.now();
        store::enable(
            &mut shared.state.store(),
            project,
            automation,
            declared.action.fingerprint(&links.picked),
            repository.as_deref(),
            now,
        )
        .map_err(store_failed)?;
        shared.automations.wake_engine();
    }
    view::push(shared, project);
    runner::changed(shared);
    Ok(
        one(shared, project, automation).map(|automation| AutomationResponse::Enabled {
            automation: Box::new(automation),
        })?,
    )
}

/// Refreshes `project` in `shared` before approval when it has no active automation.
/// # Errors
/// Returns storage failures, or `NoCheckout` when an initial refresh failed.
async fn refresh_if_idle(
    shared: &Arc<Shared>,
    project: ProjectId,
) -> Result<(), AutomationFailure> {
    if store::active(&shared.state.store(), project)
        .map_err(store_failed)?
        .is_none()
        && let Err(error) = fetch::refresh(shared, project).await
        && !checkout::exists(shared, project)
    {
        return Err(AutomationFailure::NoCheckout { reason: error.0 });
    }
    Ok(())
}

/// `Disable`: turns `automation` off, under the Project's gate, which a run's
/// final approval check and spawn also hold: the disable lands before them,
/// so nothing spawns, or after, so the run had started and finishes. A job
/// that has no process yet is cancelled.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to turn off.
///
/// # Errors
///
/// An [`AutomationFailure`] when the store fails or the checkout doesn't declare it.
async fn disable(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
) -> Result<AutomationResponse, AutomationFailure> {
    {
        let gate = shared.automations.gate(project);
        let _held = gate.lock().await;
        store::disable(&mut shared.state.store(), project, automation).map_err(store_failed)?;
        cancel_unspawned(shared, project, automation);
    }
    view::push(shared, project);
    pickup::takes::schedule(shared, project);
    runner::changed(shared);
    one(shared, project, automation).map(|automation| AutomationResponse::Disabled {
        automation: Box::new(automation),
    })
}

/// Cancels the job of `automation`'s run if it has no process yet: it waits
/// for a slot, or it is preparing its environment or waiting for the gate,
/// where it would find the approval gone anyway. The caller holds the
/// Project's gate.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation turned off.
fn cancel_unspawned(shared: &Arc<Shared>, project: ProjectId, automation: AutomationName) {
    let active = store::active(&shared.state.store(), project).ok().flatten();
    let job = active
        .filter(|(running, _)| *running == automation)
        .and_then(|(_, run)| shared.automations.job_of(run));
    if let Some(job) = job {
        crate::compute_queue::cancel_unspawned(shared, job);
    }
}

/// `automation` as it stands, or [`AutomationFailure::Unknown`] when the
/// checkout doesn't declare it.
fn one(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
) -> Result<AutomationView, AutomationFailure> {
    view::one(shared, project, automation)
        .map_err(store_failed)?
        .ok_or(AutomationFailure::Unknown { automation })
}

/// `RunNow`: queues in `shared` a run of `project`'s `automation`, if it is
/// enabled and unchanged and no run holds the Project, on the Machine that runs
/// automations.
///
/// # Errors
///
/// [`Denied`] when the run can't be queued.
async fn run_now(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
) -> Result<AutomationResponse, Denied> {
    for _ in 0..RUN_NOW_ATTEMPTS {
        runner::ask(shared).await;
        match check_runnable(shared, project, automation) {
            Err(Denied::Refused(AutomationFailure::Held {
                held: ensemblr_core::fleet::automations::Held::Unasked,
                ..
            })) => continue,
            checked => checked?,
        }
        let now = shared.automations.now();
        match run::start(shared, project, automation, Mode::RunNow, now).await {
            Ok(started) => return Ok(AutomationResponse::Started { run: started }),
            Err(Refused::Held(ensemblr_core::fleet::automations::Held::Unasked)) => {}
            Err(refused) => return Err(refusal(shared, automation, refused)),
        }
    }
    Err(refusal(
        shared,
        automation,
        Refused::Held(ensemblr_core::fleet::automations::Held::Unasked),
    ))
}

/// Refuses Run now before anything is fetched: an automation the checkout
/// doesn't declare, one that is off, one whose command changed, and a Project
/// a run holds, in that order.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to run.
///
/// # Errors
///
/// [`Denied`] with the [`AutomationFailure`] for the first check that fails, or
/// with [`AutomationFailure::StoreFailed`] when the store can't be read.
fn check_runnable(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
) -> Result<(), Denied> {
    let declared = declared_of(shared, project, automation)
        .ok_or(AutomationFailure::Unknown { automation })?;
    let fingerprint = declared.action.fingerprint(&links::picked(shared, project));
    permit(shared, project, automation, Some(fingerprint))
        .map_err(|refused| refusal(shared, automation, refused))?;
    match store::active(&shared.state.store(), project).map_err(store_failed)? {
        Some((running, _)) => Err(AutomationFailure::Busy { running }.into()),
        None => Ok(()),
    }
}

/// What the user is told in `shared` when [`run::start`] refused `automation`
/// with `refused`: the compute queue's own refusal as it is, anything else as
/// an [`AutomationFailure`].
fn refusal(shared: &Shared, automation: AutomationName, refused: Refused) -> Denied {
    let failure = match refused {
        Refused::Busy { running } => AutomationFailure::Busy { running },
        Refused::Unknown => AutomationFailure::Unknown { automation },
        Refused::Off => AutomationFailure::Off { automation },
        Refused::Changed | Refused::NotDue => AutomationFailure::Changed { automation },
        Refused::Fetch(reason) => AutomationFailure::NoCheckout { reason },
        Refused::Store => AutomationFailure::StoreFailed,
        Refused::Queue(failure) => return Denied::Failed(failure),
        Refused::Held(held) => runner::refusal(shared, held),
    };
    Denied::Refused(failure)
}

/// `Logs`: a run's record and the end of its log.
fn logs(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
    named: Option<AutomationRunId>,
) -> Result<AutomationResponse, AutomationFailure> {
    let found: Option<AutomationRunView> =
        store::run(&shared.state.store(), project, automation, named).map_err(store_failed)?;
    let mut run = found.ok_or(AutomationFailure::UnknownRun)?;
    pickup::report::attach(&shared.state.store(), &mut run).map_err(store_failed)?;
    let path = places::run_log(&shared.config.places, project, run.id);
    let (text, truncated) = read_tail(&path).map_err(|error| {
        tracing::warn!(%project, path = %path.display(), %error, "couldn't read an automation run's log");
        AutomationFailure::StoreFailed
    })?;
    Ok(AutomationResponse::Log {
        run,
        text,
        truncated,
    })
}

/// The last [`LOG_MAX`] bytes of the log at `path` as text, and whether the
/// log was longer. A log that doesn't exist, as a fetch failure's, is empty.
fn read_tail(path: &std::path::Path) -> std::io::Result<(String, bool)> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((String::new(), false));
        }
        Err(error) => return Err(error),
    };
    let length = file.metadata()?.len();
    let max = u64::try_from(LOG_MAX).unwrap_or(u64::MAX);
    let truncated = length > max;
    file.seek(SeekFrom::Start(length.saturating_sub(max)))?;
    let mut bytes = Vec::new();
    file.take(max).read_to_end(&mut bytes)?;
    Ok((String::from_utf8_lossy(&bytes).into_owned(), truncated))
}

/// Checks captured `repository` overlap on `shared` under the change lock.
/// Returns a refusal when this Machine is selected and prospective sources clash,
/// or when its repository cannot be read in a Fleet.
fn check_overlap(
    shared: &Shared,
    repository: Result<Option<String>, ensemblr_core::fleet::automations::Held>,
) -> Result<(), AutomationFailure> {
    use ensemblr_core::fleet::automations::{for_repository, select, selected, stopped};

    let Some(me) = shared.fleet.secret().map(|secret| secret.public()) else {
        return Ok(());
    };
    let list = shared.fleet.list();
    let repository = repository.map_err(|held| runner::refusal(shared, held))?;
    let scope = for_repository(&list, repository.as_deref());
    if selected(&scope) != Some(me) {
        return Ok(());
    }
    let Some(duty) = scope.automations.get(me) else {
        return Ok(());
    };
    let prospective = stopped(&list, repository.as_deref(), me, duty.picked);
    let repositories = repository.into_iter().collect::<Vec<_>>();
    select(&prospective, &repositories, Some(me), me)
        .map(|_| ())
        .map_err(|held| runner::refusal(shared, held))
}
