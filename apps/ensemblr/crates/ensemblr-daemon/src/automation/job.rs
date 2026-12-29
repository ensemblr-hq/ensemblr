//! An automation's run as a job of the compute queue (ADR 0250, 0251, 0268):
//! it waits in its Project's lane beside the Workspaces' and holds a slot like
//! any heavy command, but its environment is built as it starts: the
//! Project's Secrets, the control URL and a token that reaches only the
//! Project, the Project's and the automation's ids and the agent mark. Its
//! log is a file outside every worktree, written through the Project-level
//! redactor. Its token goes when the queue releases the job. A run that was
//! turned off or whose command changed while it waited never starts, and one
//! whose control credentials can't be had fails with the reason recorded.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::automation::AutomationName;
use ensemblr_core::automation::declaration::command_fingerprint;
use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::state::Fingerprint;
use ensemblr_core::queue::JobOwner;
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::terminal::Redactor;
use ensemblr_core::{AutomationRunId, ProjectId};
use ensemblr_protocol::{Failure, JobView};
use tokio::sync::watch;

use super::permit::permit;
use super::run::Refused;
use crate::compute_queue::{self, Deferred, Prepared, Progress, Unstarted};
use crate::control::{launch, server};
use crate::fleet::runner;
use crate::shared::Shared;
use crate::terminals::{self, ProjectEnvironment};
use crate::{agent_mark, integrations};

/// The variable naming the Project an automation run belongs to.
const PROJECT_ID: &str = "ENSEMBLR_PROJECT_ID";

/// The variable naming the automation a run is of.
const AUTOMATION: &str = "ENSEMBLR_AUTOMATION";

/// An automation's run to queue.
#[derive(Debug, Clone)]
pub(crate) struct AutomationSubmit {
    /// The Project that declares the automation.
    pub(crate) project: ProjectId,
    /// The automation's name.
    pub(crate) automation: AutomationName,
    /// The run, whose token is minted as the job starts.
    pub(crate) run: AutomationRunId,
    /// The command line.
    pub(crate) command: String,
    /// The settings at the revision the checkout was verified at, which the
    /// run's environment is built from, never the checkout's working tree.
    pub(crate) settings: Arc<RepoSettings>,
    /// The job's working directory: the automation checkout.
    pub(crate) checkout: PathBuf,
    /// How long the job may run before it is cancelled as timed out.
    pub(crate) timeout: Span,
    /// The absolute path of the run's log, outside any worktree. Its folder
    /// exists; the queue makes or truncates the file.
    pub(crate) log: PathBuf,
}

/// What a queued run keeps until it has a slot.
struct Pending {
    project: ProjectId,
    automation: AutomationName,
    run: AutomationRunId,
    /// The fingerprint of the command the job was queued with.
    command: Fingerprint,
    checkout: PathBuf,
    settings: Arc<RepoSettings>,
}

/// Queues `submit` in `shared`, started at once if a slot is free. It is
/// `automation <project id>/<name>`, owned by the automation, with no Session
/// and no delegation tree: the Origin's guardrails are not the run's.
///
/// # Returns
///
/// The job as it stands and its progress.
///
/// # Errors
///
/// `unknown_project` when the Project is gone, `update_in_progress` while an
/// update installs.
pub(crate) fn submit(
    shared: &Arc<Shared>,
    submit: AutomationSubmit,
) -> Result<(JobView, watch::Receiver<Progress>), Failure> {
    let AutomationSubmit {
        project,
        automation,
        run,
        command,
        settings,
        checkout,
        timeout,
        log,
    } = submit;
    if !shared.state.records().projects.contains_key(&project) {
        return Err(Failure::UnknownProject { project });
    }
    let pending = Pending {
        project,
        automation,
        run,
        command: command_fingerprint(&command),
        checkout: checkout.clone(),
        settings,
    };
    let job = Deferred {
        run,
        owner: JobOwner::Automation {
            project,
            automation,
        },
        label: format!("automation {project}/{automation}"),
        command,
        directory: checkout,
        log,
        timeout: Duration::from_secs(timeout.as_secs()),
        release: Box::new(move |shared: &Shared| {
            server::registry(shared).release_automation(run);
        }),
    };
    let daemon = Arc::downgrade(shared);
    compute_queue::defer(shared, job, |cancelling| {
        Box::pin(prepare(daemon, pending, cancelling))
    })
}

/// Builds the run's environment outside the Project's gate, then takes the
/// gate and the Fleet's change lock and checks that this Machine still runs
/// automations and the user still has this one on with the queued command.
/// Both go to the queue with the environment and are held until the process
/// has its watcher, so a disable, a move to another Machine or a leave either
/// lands before the check, and nothing starts, or after the process exists.
///
/// # Arguments
///
/// * `daemon` - the daemon's state, which a queued run doesn't keep alive.
/// * `pending` - the run.
/// * `cancelling` - turns when the job is cancelled.
///
/// # Errors
///
/// How the run ends without a process.
async fn prepare(
    daemon: Weak<Shared>,
    pending: Pending,
    cancelling: watch::Receiver<bool>,
) -> Result<Prepared, Unstarted> {
    let shared = daemon
        .upgrade()
        .ok_or_else(|| Unstarted::Cancelled("the daemon stopped".to_owned()))?;
    let (env, redactor) = environment(&shared, &pending, &cancelling).await?;
    runner::ask(&shared).await;
    let gate = shared.automations.gate(pending.project).lock_owned().await;
    let refused = |refused| {
        Unstarted::Cancelled(match refused {
            Refused::Held(held) => runner::reason(&shared, &held),
            Refused::Off | Refused::Changed | Refused::Unknown => {
                "turned off, or its command changed, before it started".to_owned()
            }
            _ => "couldn't check whether it may still start".to_owned(),
        })
    };
    let turn = runner::turn(&shared, Some(pending.project))
        .await
        .map_err(|held| refused(Refused::Held(held)))?;
    permit(
        &shared,
        pending.project,
        pending.automation,
        Some(pending.command),
    )
    .map_err(refused)?;
    let repository = runner::repository(&shared, pending.project)
        .map_err(|held| refused(Refused::Held(held)))?;
    runner::allowed_for(&shared, repository.as_deref())
        .map_err(|held| refused(Refused::Held(held)))?;
    shared
        .state
        .store()
        .local(|sql| super::charge::charge(sql, pending.project, repository.as_deref()))
        .map_err(|error| {
            tracing::warn!(%error, "could not charge queued automation");
            refused(Refused::Store)
        })?;
    Ok(Prepared {
        env,
        redactor,
        held: vec![gate, turn],
    })
}

/// The run's environment, built as it starts: the Project's, from the
/// settings at the verified revision, the control URL and the run's token,
/// the ids and the agent mark. A run without the control URL and a token
/// can't do what the automation is for, so a daemon whose control server
/// isn't listening, or that has no randomness for a token, fails the run
/// with the reason. A cancelled job gets no token: the read of `cancelling`
/// is held through the mint, so the cancel's release finds the token.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `pending` - the run to build the environment for.
/// * `cancelling` - turns when the job is cancelled.
///
/// # Returns
///
/// The environment and what the run's log loses.
///
/// # Errors
///
/// Why the run has no environment.
async fn environment(
    shared: &Shared,
    pending: &Pending,
    cancelling: &watch::Receiver<bool>,
) -> Result<(Vec<(OsString, Option<OsString>)>, Redactor), Unstarted> {
    let failed = |reason: &str| Unstarted::Failed(reason.to_owned());
    shared.automations.preparation_point().await;
    let mark = agent_mark::for_automation(shared, pending.project, &pending.automation);
    let ProjectEnvironment { mut env, secrets } = terminals::project_environment(
        shared,
        pending.project,
        &pending.checkout,
        (*pending.settings).clone(),
        &mark,
    )
    .await
    .map_err(|failure| {
        Unstarted::Failed(format!(
            "the Project's environment couldn't be built: {failure:?}"
        ))
    })?;
    let endpoint = server::endpoint(shared)
        .ok_or_else(|| failed("the control server isn't listening: no control URL"))?;
    let token = {
        let cancelled = cancelling.borrow();
        if *cancelled {
            return Err(Unstarted::before_start());
        }
        server::registry(shared).mint_automation(pending.project, pending.automation, pending.run)
    }
    .ok_or_else(|| failed("a control token couldn't be minted"))?;
    #[cfg(test)]
    shared.automations.mint_point(&token.hex());
    let live = vec![(launch::TOKEN.to_owned(), token.hex().into_bytes())];
    env.push(set(launch::URL, endpoint.url));
    env.push(set(launch::TOKEN, token.hex()));
    env.push(set(PROJECT_ID, pending.project.to_string()));
    env.push(set(AUTOMATION, pending.automation.to_string()));
    env.push(mark);
    let redactor = integrations::secrets::project_redactor(shared, &secrets, &live);
    Ok((env, redactor))
}

/// The entry that sets `name` to `value`.
///
/// # Arguments
///
/// * `name` - the variable.
/// * `value` - what it is set to.
///
/// # Returns
///
/// The environment entry.
fn set(name: &str, value: String) -> (OsString, Option<OsString>) {
    (OsString::from(name), Some(OsString::from(value)))
}

#[cfg(test)]
mod tests;
